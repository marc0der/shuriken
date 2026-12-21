//! Skip hints in the application state: the segments of the played file
//! (`specs/019-skip-hints.md`).

use std::time::Duration;

use super::next_up::{self, NextUp};
use super::{App, Command, osd};
use crate::segments::{self, File, SegmentKind};
use crate::shows::Series;

impl App {
    /// The played episode's series and its place in it.
    fn played_series(&self) -> Option<(&Series, NextUp)> {
        let at = self.playing_episode()?;
        let series = self.shows.as_ref()?.series.get(at.series)?;
        let place = NextUp {
            season: at.season,
            episode: at.episode,
        };
        Some((series, place))
    }

    /// The episode after the played one, with its video.
    fn episode_after_played(&self) -> Option<(NextUp, usize)> {
        let (series, place) = self.played_series()?;
        next_up::episode_after(series, place)
    }

    /// Works out the played file's segments once its chapters have been read and its duration is
    /// above 0 (FR-7). Gives `Command::SegmentsFound` that one time, and `None` before and after.
    pub(super) fn work_out_segments(&mut self) -> Option<Command> {
        let playback = self
            .playback
            .as_ref()
            .filter(|playback| playback.segments.is_none())?;
        let chapters = playback.chapters.as_ref()?;
        let duration = playback
            .duration
            .filter(|duration| duration.is_finite() && *duration > 0.0)?;
        let (series, place) = self.played_series()?;
        let file = File {
            duration,
            movies: series.movies,
            has_next: next_up::episode_after(series, place).is_some(),
        };
        let found = segments::find(chapters, file);
        let summary = found.summary();
        self.playback.as_mut()?.segments = Some(found);
        Some(Command::SegmentsFound(summary))
    }

    /// The index into the segments of the hint that shows: the segment the position is in, from
    /// its start until 3 s before its end, while the video plays, unless B dismissed that hint or
    /// a press skipped it (FR-11).
    fn showing_hint(&self) -> Option<usize> {
        let playback = self.playback.as_ref().filter(|playback| !playback.paused)?;
        let index = playback.segments.as_ref()?.hint_at(playback.position?)?;
        let away = playback.dismissed.contains(&index) || playback.pressed == Some(index);
        (!away).then_some(index)
    }

    /// The label of the skip hint that shows (FR-9), `None` while none shows. The end reads
    /// `Next Episode` when the played episode has a next one, and `Skip Credits` when it has not.
    #[must_use]
    pub fn skip_hint(&self) -> Option<&'static str> {
        let index = self.showing_hint()?;
        let segment = self.playback.as_ref()?.segments.as_ref()?.list.get(index)?;
        Some(match segment.kind {
            SegmentKind::Recap => osd::SKIP_RECAP,
            SegmentKind::Intro => osd::SKIP_INTRO,
            SegmentKind::Credits => osd::SKIP_CREDITS,
            SegmentKind::End if self.episode_after_played().is_some() => osd::NEXT_EPISODE,
            SegmentKind::End => osd::SKIP_CREDITS,
        })
    }

    /// Presses the hint of a recap, an intro or inner credits that shows: seeks to the end of its
    /// segment and keeps the hint away until the position has left it (FR-12, FR-14). `None` when
    /// no such hint shows.
    pub(super) fn press_hint(&mut self) -> Option<Command> {
        let index = self.showing_hint()?;
        let playback = self.playback.as_mut()?;
        let segment = playback.segments.as_ref()?.list.get(index).copied()?;
        if segment.kind == SegmentKind::End {
            return None;
        }
        let end = Duration::try_from_secs_f64(segment.end).ok()?;
        playback.pressed = Some(index);
        Some(Command::SeekTo(end))
    }

    /// A tap on the skip hint at `at`: presses the hint that shows, and mutes taps on the video
    /// just after it (FR-12). Does nothing else when no hint shows.
    pub(super) fn tap_skip_hint(&mut self, at: Duration) -> Vec<Command> {
        self.hint_tap = Some(at);
        self.press_hint().into_iter().collect()
    }

    /// Dismisses the hint that shows: it stays away for its segment until the file closes, whatever
    /// the position does (FR-13). `false` when no hint shows.
    pub(super) fn dismiss_hint(&mut self) -> bool {
        let Some(index) = self.showing_hint() else {
            return false;
        };
        if let Some(playback) = self.playback.as_mut() {
            playback.dismissed.push(index);
        }
        true
    }

    /// Lets a pressed hint show again once a known position lies outside the hint window of its
    /// segment, so that a seek back into the segment brings it back.
    pub(super) fn release_pressed_hint(&mut self) {
        let Some(playback) = self.playback.as_mut() else {
            return;
        };
        let (Some(index), Some(position)) = (playback.pressed, playback.position) else {
            return;
        };
        let in_window = playback
            .segments
            .as_ref()
            .and_then(|segments| segments.list.get(index))
            .is_some_and(|segment| segment.shows_hint_at(position));
        if !in_window {
            playback.pressed = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use super::*;
    use crate::app::tests::{browsing, playing_card, video};
    use crate::app::{Action, Screen, USUAL_SUBTITLE_POSITION};
    use crate::segments::{Chapter, EndSource, Span, Summary};

    const EPISODE_SECONDS: f64 = 1_440.0;

    fn chapter(title: &str, start: f64) -> Chapter {
        Chapter {
            title: title.to_owned(),
            start,
        }
    }

    /// A cold open, an opening of 80 s and the rest of the episode.
    fn opening_chapters() -> Vec<Chapter> {
        vec![
            chapter("Prologue", 0.0),
            chapter("Opening", 90.0),
            chapter("Part A", 170.0),
        ]
    }

    /// What `opening_chapters` give an episode of 1440 s that has a next episode: the opening,
    /// and an end at the watched point, as no chapter names the credits.
    fn opening_summary() -> Summary {
        Summary {
            chapters: 3,
            recap: None,
            intro: Some(Span {
                start: 90,
                end: 170,
            }),
            credits: Vec::new(),
            end: Some(1_296),
            end_source: EndSource::WatchedPoint,
        }
    }

    fn tick_at(app: &mut App, seconds: u64) -> Vec<Command> {
        app.tick(Duration::from_secs(seconds))
    }

    /// The first episode of a series of three, with `chapters` read and a duration known.
    fn episode_with(chapters: Vec<Chapter>) -> App {
        let mut app = playing_card(3, 0);
        app.set_chapters(chapters);
        app.set_duration(Some(EPISODE_SECONDS));
        app
    }

    /// The only film of the series `Movies`, playing.
    fn playing_film() -> App {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(vec![video("Movies/Akira (1988).mkv")]);
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);
        app
    }

    #[test]
    fn segments_wait_for_the_chapters() {
        let mut app = playing_card(3, 0);
        app.set_duration(Some(EPISODE_SECONDS));

        assert_eq!(tick_at(&mut app, 1), Vec::new());
    }

    #[test]
    fn segments_wait_for_a_duration() {
        let mut app = playing_card(3, 0);
        app.set_chapters(opening_chapters());

        assert_eq!(tick_at(&mut app, 1), Vec::new());
    }

    #[test]
    fn segments_wait_for_a_duration_above_zero() {
        for duration in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let mut app = playing_card(3, 0);
            app.set_chapters(opening_chapters());
            app.set_duration(Some(duration));

            assert_eq!(tick_at(&mut app, 1), Vec::new(), "duration {duration}");
        }
    }

    #[test]
    fn segments_are_worked_out_at_the_tick_that_finds_the_chapters_and_a_duration() {
        let mut app = playing_card(3, 0);
        assert_eq!(tick_at(&mut app, 1), Vec::new(), "before both");
        app.set_chapters(opening_chapters());
        assert_eq!(tick_at(&mut app, 2), Vec::new(), "chapters only");
        app.set_duration(Some(EPISODE_SECONDS));

        assert_eq!(
            tick_at(&mut app, 3),
            vec![Command::SegmentsFound(opening_summary())]
        );
    }

    #[test]
    fn segments_are_worked_out_once_per_playback() {
        let mut app = episode_with(opening_chapters());
        assert_eq!(tick_at(&mut app, 1).len(), 1);

        assert_eq!(tick_at(&mut app, 2), Vec::new(), "the next tick");
        app.set_chapters(vec![chapter("Opening", 0.0), chapter("Part A", 80.0)]);
        app.set_duration(Some(2_880.0));
        assert_eq!(
            tick_at(&mut app, 3),
            Vec::new(),
            "a later list and duration"
        );
    }

    #[test]
    fn segments_keep_the_first_chapter_list() {
        let mut app = playing_card(3, 0);
        app.set_chapters(opening_chapters());
        app.set_chapters(vec![chapter("Previously On", 0.0), chapter("Part A", 60.0)]);
        app.set_duration(Some(EPISODE_SECONDS));

        assert_eq!(
            tick_at(&mut app, 1),
            vec![Command::SegmentsFound(opening_summary())]
        );
    }

    #[test]
    fn segments_of_an_empty_chapter_list_end_at_the_watched_point() {
        let mut app = episode_with(Vec::new());

        assert_eq!(
            tick_at(&mut app, 1),
            vec![Command::SegmentsFound(Summary {
                chapters: 0,
                recap: None,
                intro: None,
                credits: Vec::new(),
                end: Some(1_296),
                end_source: EndSource::WatchedPoint,
            })]
        );
    }

    #[test]
    fn segments_of_a_last_episode_have_no_end_without_chapters() {
        let mut app = playing_card(1, 0);
        app.set_chapters(Vec::new());
        app.set_duration(Some(EPISODE_SECONDS));

        assert_eq!(
            tick_at(&mut app, 1),
            vec![Command::SegmentsFound(Summary {
                chapters: 0,
                recap: None,
                intro: None,
                credits: Vec::new(),
                end: None,
                end_source: EndSource::None,
            })]
        );
    }

    #[test]
    fn segments_of_a_film_without_chapters_have_no_end() {
        let mut app = playing_film();
        app.set_chapters(Vec::new());
        app.set_duration(Some(7_200.0));

        assert_eq!(
            tick_at(&mut app, 1),
            vec![Command::SegmentsFound(Summary {
                chapters: 0,
                recap: None,
                intro: None,
                credits: Vec::new(),
                end: None,
                end_source: EndSource::None,
            })]
        );
    }

    #[test]
    fn segments_of_a_film_take_credits_of_up_to_900_seconds() {
        let mut app = playing_film();
        app.set_chapters(vec![chapter("Film", 0.0), chapter("End Credits", 6_600.0)]);
        app.set_duration(Some(7_200.0));

        assert_eq!(
            tick_at(&mut app, 1),
            vec![Command::SegmentsFound(Summary {
                chapters: 2,
                recap: None,
                intro: None,
                credits: Vec::new(),
                end: Some(6_600),
                end_source: EndSource::Chapters,
            })]
        );
    }

    #[test]
    fn segments_ignore_chapters_taken_outside_playback() {
        let mut app = browsing(3);
        app.set_chapters(opening_chapters());
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);
        app.set_duration(Some(EPISODE_SECONDS));

        assert_eq!(tick_at(&mut app, 1), Vec::new());
    }

    #[test]
    fn segments_are_worked_out_again_for_the_next_playback() {
        let mut app = episode_with(opening_chapters());
        assert_eq!(tick_at(&mut app, 1).len(), 1);
        let _ = app.playback_ended();
        let _ = app.handle(Action::Confirm);
        assert_eq!(tick_at(&mut app, 2), Vec::new(), "no chapters of the first");
        app.set_chapters(opening_chapters());
        app.set_duration(Some(EPISODE_SECONDS));

        assert_eq!(
            tick_at(&mut app, 3),
            vec![Command::SegmentsFound(opening_summary())]
        );
    }

    /// `app` with its segments worked out and the video at `position`.
    fn at(mut app: App, position: f64) -> App {
        let _ = tick_at(&mut app, 1);
        app.set_position(Some(position));
        app
    }

    /// A recap of 60 s and an opening of 80 s from 100 s, which are segments 0 and 1. The end at
    /// the watched point is segment 2.
    fn recap_and_intro_chapters() -> Vec<Chapter> {
        vec![
            chapter("Previously On", 0.0),
            chapter("Part A", 60.0),
            chapter("Opening", 100.0),
            chapter("Part B", 180.0),
        ]
    }

    fn pause(app: &mut App) {
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        assert!(app.paused());
    }

    #[test]
    fn shows_a_hint_from_the_start_of_its_segment() {
        let before = at(episode_with(opening_chapters()), 89.9);
        let start = at(episode_with(opening_chapters()), 90.0);

        assert_eq!(before.skip_hint(), None, "just before the opening");
        assert_eq!(start.skip_hint(), Some("Skip Intro"), "at its start");
    }

    #[test]
    fn shows_a_hint_until_three_seconds_before_the_end_of_its_segment() {
        let before = at(episode_with(opening_chapters()), 166.9);
        let lead_out = at(episode_with(opening_chapters()), 167.0);

        assert_eq!(before.skip_hint(), Some(osd::SKIP_INTRO), "3.1 s left");
        assert_eq!(lead_out.skip_hint(), None, "3 s left");
    }

    #[test]
    fn shows_no_hint_for_an_entry_with_less_than_three_seconds_left() {
        let late = at(episode_with(opening_chapters()), 168.5);

        assert_eq!(late.skip_hint(), None);
    }

    #[test]
    fn shows_a_hint_that_follows_the_position() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 10.0);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_RECAP), "in the recap");

        app.set_position(Some(80.0));
        assert_eq!(app.skip_hint(), None, "between the two");
        app.set_position(Some(120.0));
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO), "in the opening");
        app.set_position(Some(10.0));
        assert_eq!(app.skip_hint(), Some(osd::SKIP_RECAP), "after a seek back");
    }

    #[test]
    fn shows_no_hint_while_paused_and_the_hint_of_the_position_on_resume() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO), "playing");

        app.set_position(Some(0.0));
        pause(&mut app);
        app.set_position(Some(100.0));
        assert_eq!(app.skip_hint(), None, "paused");
        app.set_position(Some(120.0));
        assert_eq!(app.skip_hint(), None, "a seek while paused");
        let _ = app.handle(Action::Confirm);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO), "resumed");
    }

    #[test]
    fn shows_no_hint_before_the_segments_are_worked_out() {
        let mut app = episode_with(opening_chapters());
        app.set_position(Some(100.0));

        assert_eq!(app.skip_hint(), None);
    }

    #[test]
    fn shows_no_hint_before_a_position_is_known() {
        let mut app = episode_with(opening_chapters());
        let _ = tick_at(&mut app, 1);

        assert_eq!(app.skip_hint(), None);
    }

    #[test]
    fn shows_no_hint_outside_playback() {
        assert_eq!(browsing(3).skip_hint(), None);
    }

    #[test]
    fn shows_skip_recap_in_a_recap() {
        let app = at(episode_with(recap_and_intro_chapters()), 0.0);

        assert_eq!(app.skip_hint(), Some("Skip Recap"));
    }

    #[test]
    fn shows_skip_credits_in_inner_credits() {
        let chapters = vec![
            chapter("Part A", 0.0),
            chapter("Credits", 600.0),
            chapter("Part B", 660.0),
        ];
        let app = at(episode_with(chapters), 600.0);

        assert_eq!(app.skip_hint(), Some("Skip Credits"));
    }

    #[test]
    fn shows_next_episode_at_the_end_of_an_episode_with_a_next_one() {
        let chapters = vec![chapter("Part A", 0.0), chapter("Ending", 1_300.0)];
        let before = at(episode_with(chapters.clone()), 1_299.9);
        let end = at(episode_with(chapters), 1_300.0);

        assert_eq!(before.skip_hint(), None, "before the ending");
        assert_eq!(end.skip_hint(), Some("Next Episode"));
    }

    #[test]
    fn shows_next_episode_at_the_watched_point_of_an_episode_without_chapters() {
        let app = at(episode_with(Vec::new()), 1_296.0);

        assert_eq!(app.skip_hint(), Some(osd::NEXT_EPISODE));
    }

    #[test]
    fn shows_next_episode_across_a_season() {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(vec![
            video("Show/Season 1/Show - 01.mkv"),
            video("Show/Season 2/Show - 01.mkv"),
        ]);
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);
        assert_eq!(app.playing_episode().map(|at| at.season), Some(0));
        app.set_chapters(vec![chapter("Part A", 0.0), chapter("Ending", 1_300.0)]);
        app.set_duration(Some(EPISODE_SECONDS));

        assert_eq!(at(app, 1_350.0).skip_hint(), Some(osd::NEXT_EPISODE));
    }

    #[test]
    fn shows_skip_credits_at_the_end_of_a_last_episode() {
        let mut app = playing_card(1, 0);
        app.set_chapters(vec![chapter("Part A", 0.0), chapter("Ending", 1_300.0)]);
        app.set_duration(Some(EPISODE_SECONDS));

        assert_eq!(at(app, 1_350.0).skip_hint(), Some("Skip Credits"));
    }

    #[test]
    fn shows_skip_credits_at_the_end_of_a_film() {
        let mut app = playing_film();
        app.set_chapters(vec![chapter("Film", 0.0), chapter("End Credits", 6_600.0)]);
        app.set_duration(Some(7_200.0));

        assert_eq!(at(app, 6_700.0).skip_hint(), Some(osd::SKIP_CREDITS));
    }

    #[test]
    fn shows_no_hint_of_a_dismissed_segment_and_the_hint_of_another() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 10.0);
        app.playback.as_mut().unwrap().dismissed.push(0);
        assert_eq!(app.skip_hint(), None, "the dismissed recap");

        app.set_position(Some(120.0));
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO), "the opening");
        app.set_position(Some(10.0));
        assert_eq!(app.skip_hint(), None, "the recap after a seek out and back");
    }

    #[test]
    fn shows_no_hint_of_a_pressed_segment() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO), "before the press");
        app.playback.as_mut().unwrap().pressed = Some(0);

        assert_eq!(app.skip_hint(), None);
    }

    fn seek_to_seconds(seconds: u64) -> Command {
        Command::SeekTo(Duration::from_secs(seconds))
    }

    #[test]
    fn press_seeks_to_the_end_of_a_recap() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 10.0);

        assert_eq!(app.handle(Action::Confirm), vec![seek_to_seconds(60)]);
    }

    #[test]
    fn press_seeks_to_the_end_of_an_intro() {
        let mut app = at(episode_with(opening_chapters()), 100.0);

        assert_eq!(app.handle(Action::Confirm), vec![seek_to_seconds(170)]);
    }

    #[test]
    fn press_seeks_to_the_end_of_inner_credits() {
        let chapters = vec![
            chapter("Part A", 0.0),
            chapter("Credits", 600.0),
            chapter("Part B", 660.0),
        ];
        let mut app = at(episode_with(chapters), 620.0);

        assert_eq!(app.handle(Action::Confirm), vec![seek_to_seconds(660)]);
    }

    #[test]
    fn press_without_the_playing_osd_shows_no_osd_and_does_not_pause() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert!(!app.osd_visible());

        let commands = app.handle(Action::Confirm);

        assert_eq!(commands, vec![seek_to_seconds(170)]);
        assert!(!app.osd_visible());
        assert!(!app.paused());
    }

    #[test]
    fn press_with_the_playing_osd_keeps_it_and_does_not_pause() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = app.handle(Action::Right);
        assert!(app.osd_visible());

        let commands = app.handle(Action::Confirm);

        assert_eq!(commands, vec![seek_to_seconds(170)]);
        assert!(app.osd_visible());
        assert!(!app.paused());
    }

    #[test]
    fn press_starts_the_playing_osds_five_seconds_again() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = app.handle(Action::Right);
        let _ = tick_at(&mut app, 4);
        let _ = app.handle(Action::Confirm);

        let _ = tick_at(&mut app, 6);
        assert!(
            app.osd_visible(),
            "5 s after the Right, 2 s after the press"
        );
        let _ = tick_at(&mut app, 8);
        assert!(app.osd_visible(), "4 s after the press");
        let _ = tick_at(&mut app, 9);
        assert!(!app.osd_visible(), "5 s after the press");
    }

    #[test]
    fn press_without_a_showing_hint_shows_the_osd_and_then_pauses() {
        let mut app = at(episode_with(opening_chapters()), 50.0);

        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::SubtitlePosition(USUAL_SUBTITLE_POSITION)]
        );
        assert!(app.osd_visible());
        assert_eq!(app.handle(Action::Confirm), vec![Command::Pause(true)]);
        assert!(app.paused());
    }

    #[test]
    fn press_does_not_seek_from_the_end_hint() {
        let chapters = vec![chapter("Part A", 0.0), chapter("Ending", 1_300.0)];
        let mut app = at(episode_with(chapters), 1_350.0);
        assert_eq!(app.skip_hint(), Some(osd::NEXT_EPISODE));

        let commands = app.handle(Action::Confirm);

        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, Command::SeekTo(_))),
            "{commands:?}"
        );
    }

    #[test]
    fn press_keeps_the_hint_away_until_the_position_leaves_its_window() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = app.handle(Action::Confirm);
        assert_eq!(app.skip_hint(), None, "at the press");

        app.set_position(Some(110.0));
        let _ = tick_at(&mut app, 2);
        assert_eq!(app.skip_hint(), None, "mpv has not seeked yet");
        app.set_position(Some(166.9));
        let _ = tick_at(&mut app, 3);
        assert_eq!(app.skip_hint(), None, "just inside the window");
        app.set_position(Some(167.0));
        let _ = tick_at(&mut app, 4);
        app.set_position(Some(166.9));
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO), "3 s before the end");
    }

    #[test]
    fn press_keeps_the_hint_away_while_no_position_is_known() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = app.handle(Action::Confirm);

        app.set_position(None);
        let _ = tick_at(&mut app, 2);
        app.set_position(Some(100.0));

        assert_eq!(app.skip_hint(), None);
    }

    #[test]
    fn press_shows_the_hint_again_after_a_seek_back() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = app.handle(Action::Confirm);
        app.set_position(Some(170.0));
        let _ = tick_at(&mut app, 2);
        assert_eq!(app.skip_hint(), None, "after the skip");

        app.set_position(Some(95.0));
        let _ = tick_at(&mut app, 3);

        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO));
    }

    #[test]
    fn press_of_a_recap_leaves_the_hint_of_the_next_segment_showing() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 10.0);
        let _ = app.handle(Action::Confirm);
        app.set_position(Some(60.0));
        let _ = tick_at(&mut app, 2);
        assert_eq!(app.skip_hint(), None, "between the recap and the opening");

        app.set_position(Some(100.0));
        let _ = tick_at(&mut app, 3);

        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO));
    }

    /// The recap hint of `recap_and_intro_chapters`, dismissed, in the file's first seconds.
    fn dismissed_recap() -> App {
        let mut app = at(episode_with(recap_and_intro_chapters()), 10.0);
        assert_eq!(app.handle(Action::Back), Vec::new());
        app
    }

    #[test]
    fn dismiss_takes_three_back_presses_with_the_playing_osd() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = app.handle(Action::Right);
        assert!(app.osd_visible());
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO));

        assert_eq!(app.handle(Action::Back), Vec::new(), "the hint");
        assert_eq!(app.skip_hint(), None);
        assert!(app.osd_visible());
        assert_eq!(app.screen(), Screen::Playing);

        assert_eq!(
            app.handle(Action::Back),
            vec![Command::SubtitlePosition(USUAL_SUBTITLE_POSITION)],
            "the OSD"
        );
        assert!(!app.osd_visible());
        assert_eq!(app.screen(), Screen::Playing);

        let commands = app.handle(Action::Back);
        assert_eq!(commands.first(), Some(&Command::Stop), "playback");
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn dismiss_takes_two_back_presses_without_the_playing_osd() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert!(!app.osd_visible());

        assert_eq!(app.handle(Action::Back), Vec::new(), "the hint");
        assert_eq!(app.skip_hint(), None);
        assert_eq!(app.screen(), Screen::Playing);
        assert!(!app.paused());

        let commands = app.handle(Action::Back);
        assert_eq!(commands.first(), Some(&Command::Stop), "playback");
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn dismiss_without_a_showing_hint_leaves_playback() {
        let mut app = at(episode_with(opening_chapters()), 50.0);

        let commands = app.handle(Action::Back);

        assert_eq!(commands.first(), Some(&Command::Stop));
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn dismiss_is_not_taken_while_paused() {
        let mut app = at(episode_with(opening_chapters()), 50.0);
        pause(&mut app);
        app.set_position(Some(100.0));

        let commands = app.handle(Action::Back);

        assert_eq!(commands.first(), Some(&Command::Stop));
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn dismiss_holds_through_a_seek_out_and_back() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = app.handle(Action::Back);

        app.set_position(Some(10.0));
        let _ = tick_at(&mut app, 2);
        app.set_position(Some(95.0));
        let _ = tick_at(&mut app, 3);
        assert_eq!(app.skip_hint(), None, "back inside the opening");

        app.set_position(Some(170.0));
        let _ = tick_at(&mut app, 4);
        app.set_position(Some(100.0));
        let _ = tick_at(&mut app, 5);
        assert_eq!(app.skip_hint(), None, "after leaving it at its end");
    }

    #[test]
    fn dismiss_leaves_the_hint_of_another_segment_showing() {
        let mut app = dismissed_recap();
        assert_eq!(app.skip_hint(), None, "the dismissed recap");

        app.set_position(Some(120.0));
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO), "the opening");
        assert_eq!(app.handle(Action::Back), Vec::new());
        assert_eq!(app.skip_hint(), None, "the dismissed opening");

        app.set_position(Some(10.0));
        assert_eq!(app.skip_hint(), None, "the recap stays dismissed");
    }

    #[test]
    fn dismiss_takes_the_next_episode_hint_away_too() {
        let chapters = vec![chapter("Part A", 0.0), chapter("Ending", 1_300.0)];
        let mut app = at(episode_with(chapters), 1_350.0);
        assert_eq!(app.skip_hint(), Some(osd::NEXT_EPISODE));

        assert_eq!(app.handle(Action::Back), Vec::new());

        assert_eq!(app.skip_hint(), None);
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn dismiss_ends_with_the_file() {
        let mut app = dismissed_recap();
        let _ = app.playback_ended();
        let _ = app.handle(Action::Confirm);
        app.set_chapters(recap_and_intro_chapters());
        app.set_duration(Some(EPISODE_SECONDS));

        assert_eq!(at(app, 10.0).skip_hint(), Some(osd::SKIP_RECAP));
    }

    fn hint_tap_at(app: &mut App, millis: u64) -> Vec<Command> {
        app.handle(Action::TapSkipHint(Duration::from_millis(millis)))
    }

    fn video_tap_at(app: &mut App, millis: u64) -> Vec<Command> {
        app.handle(Action::TapVideo(Duration::from_millis(millis)))
    }

    #[test]
    fn tap_presses_the_hint() {
        let mut app = at(episode_with(opening_chapters()), 100.0);

        assert_eq!(hint_tap_at(&mut app, 1_000), vec![seek_to_seconds(170)]);
        assert_eq!(app.skip_hint(), None);
    }

    #[test]
    fn tap_leaves_the_playing_osd_as_it_was_and_does_not_pause() {
        for with_osd in [false, true] {
            let mut app = at(episode_with(opening_chapters()), 100.0);
            if with_osd {
                let _ = app.handle(Action::Right);
            }

            let commands = hint_tap_at(&mut app, 1_000);

            assert_eq!(commands, vec![seek_to_seconds(170)], "osd {with_osd}");
            assert_eq!(app.osd_visible(), with_osd);
            assert!(!app.paused());
            assert!(!app.info_visible());
        }
    }

    #[test]
    fn tap_without_a_hint_does_nothing() {
        let mut app = at(episode_with(opening_chapters()), 50.0);

        assert_eq!(hint_tap_at(&mut app, 1_000), Vec::new());
        assert!(!app.osd_visible());
        assert!(!app.paused());
        assert!(!app.info_visible());
    }

    #[test]
    fn tap_while_paused_does_nothing() {
        let mut app = at(episode_with(opening_chapters()), 50.0);
        pause(&mut app);
        app.set_position(Some(100.0));

        assert_eq!(hint_tap_at(&mut app, 1_000), Vec::new());
        assert!(app.paused());
    }

    #[test]
    fn tap_outside_playback_does_nothing() {
        let mut app = browsing(3);

        assert_eq!(hint_tap_at(&mut app, 1_000), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn tap_twice_presses_the_hint_once() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert_eq!(hint_tap_at(&mut app, 1_000), vec![seek_to_seconds(170)]);

        assert_eq!(hint_tap_at(&mut app, 1_100), Vec::new());
    }

    #[test]
    fn tap_on_the_video_within_300_ms_of_a_tap_on_the_hint_is_ignored() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = hint_tap_at(&mut app, 1_000);

        assert_eq!(video_tap_at(&mut app, 1_300), Vec::new());
        assert!(!app.info_visible());
    }

    #[test]
    fn tap_on_the_video_after_300_ms_of_a_tap_on_the_hint_acts_as_usual() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = hint_tap_at(&mut app, 1_000);

        assert_eq!(video_tap_at(&mut app, 1_301), Vec::new());
        assert!(app.info_visible());
    }

    #[test]
    fn tap_on_the_video_that_a_hint_tap_muted_starts_no_double_tap() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = hint_tap_at(&mut app, 1_000);
        let _ = video_tap_at(&mut app, 1_200);

        assert_eq!(video_tap_at(&mut app, 1_400), Vec::new());
        assert!(app.info_visible());
        assert!(!app.paused());
    }

    #[test]
    fn tap_without_a_hint_still_mutes_taps_on_the_video_just_after_it() {
        let mut app = at(episode_with(opening_chapters()), 50.0);
        let _ = hint_tap_at(&mut app, 1_000);

        assert_eq!(video_tap_at(&mut app, 1_200), Vec::new());
        assert!(!app.info_visible());
    }
}
