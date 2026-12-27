//! Skip hints in the application state: the segments of the played file
//! (`specs/019-skip-hints.md`).

use std::time::Duration;

use super::next_up::{self, NextUp};
use super::seek::ReplayEnd;
use super::{App, Command, USUAL_SUBTITLE_POSITION, frame, osd};
use crate::segments::{self, File, SegmentKind};
use crate::shows::Series;

/// What a skip hint offers: the `kind` of its report line (FR-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintKind {
    Recap,
    Intro,
    Credits,
    /// The end hint of an episode that has a next one.
    Next,
    /// The end hint of a last episode and of a film.
    Leave,
}

impl HintKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recap => "recap",
            Self::Intro => "intro",
            Self::Credits => "credits",
            Self::Next => "next",
            Self::Leave => "leave",
        }
    }

    /// The label the hint shows (FR-9).
    fn label(self) -> &'static str {
        match self {
            Self::Recap => osd::SKIP_RECAP,
            Self::Intro => osd::SKIP_INTRO,
            Self::Credits | Self::Leave => osd::SKIP_CREDITS,
            Self::Next => osd::NEXT_EPISODE,
        }
    }
}

/// What happened to a skip hint: the `action` of its report line (FR-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintAction {
    Shown,
    Hidden,
    Pressed,
    Dismissed,
}

impl HintAction {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Shown => "shown",
            Self::Hidden => "hidden",
            Self::Pressed => "pressed",
            Self::Dismissed => "dismissed",
        }
    }
}

/// A `hint` line of the report (FR-21): a hint, what happened to it, its segment's start and end
/// and the position, each as a time from the start of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HintLine {
    pub kind: HintKind,
    pub action: HintAction,
    pub start: Duration,
    pub end: Duration,
    pub position: Duration,
}

impl HintLine {
    fn is_same_hint(self, other: Self) -> bool {
        self.kind == other.kind && self.start == other.start && self.end == other.end
    }
}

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
            movies: series.film,
            has_next: next_up::episode_after(series, place).is_some(),
        };
        let found = segments::find(chapters, file);
        let summary = found.summary();
        self.playback.as_mut()?.segments = Some(found);
        Some(Command::SegmentsFound(summary))
    }

    /// The index into the segments of the hint that shows: the segment the position is in, from
    /// its start until 3 s before its end, while the video plays from its first frame on, unless
    /// B dismissed that hint or a press skipped it (FR-11).
    fn showing_hint(&self) -> Option<usize> {
        let playback = self
            .playback
            .as_ref()
            .filter(|playback| playback.started && !playback.paused)?;
        let index = playback.segments.as_ref()?.hint_at(playback.position?)?;
        let away = playback.dismissed.contains(&index) || playback.pressed == Some(index);
        (!away).then_some(index)
    }

    /// What the hint of a segment of `kind` offers. The end offers the next episode when the
    /// played episode has one, and else to leave.
    fn hint_kind(&self, kind: SegmentKind) -> HintKind {
        match kind {
            SegmentKind::Recap => HintKind::Recap,
            SegmentKind::Intro => HintKind::Intro,
            SegmentKind::Credits => HintKind::Credits,
            SegmentKind::End if self.episode_after_played().is_some() => HintKind::Next,
            SegmentKind::End => HintKind::Leave,
        }
    }

    /// The report line of the hint of segment `index` at the position. `None` when the playback
    /// has no such segment or position, or a time is not a point in the file.
    fn hint_line(&self, index: usize, action: HintAction) -> Option<HintLine> {
        let playback = self.playback.as_ref()?;
        let segment = playback.segments.as_ref()?.list.get(index)?;
        Some(HintLine {
            kind: self.hint_kind(segment.kind),
            action,
            start: Duration::try_from_secs_f64(segment.start).ok()?,
            end: Duration::try_from_secs_f64(segment.end).ok()?,
            position: Duration::try_from_secs_f64(playback.position?).ok()?,
        })
    }

    /// The `Hidden` line of the hint that `shown` reported, at the played position, or at the
    /// last position seen while it showed when the playback has none.
    pub(super) fn hidden_line(&self, shown: HintLine) -> HintLine {
        let position = self
            .playback
            .as_ref()
            .and_then(|playback| playback.position)
            .and_then(|position| Duration::try_from_secs_f64(position).ok())
            .unwrap_or(shown.position);
        HintLine {
            action: HintAction::Hidden,
            position,
            ..shown
        }
    }

    /// The lines for what happened to the shown hint since the last call (FR-21): a `Hidden` line
    /// for a hint that went, then a `Shown` line for one that came. A hint that goes for a
    /// press or a dismissal has its `Pressed` or `Dismissed` line before this one.
    pub(super) fn hint_moves(&mut self) -> Vec<Command> {
        let showing = self
            .showing_hint()
            .and_then(|index| self.hint_line(index, HintAction::Shown));
        match (self.hint_shown, showing) {
            (Some(shown), Some(showing)) if shown.is_same_hint(showing) => {
                self.hint_shown = Some(showing);
                Vec::new()
            }
            (shown, showing) => {
                let hidden = shown.map(|shown| self.hidden_line(shown));
                self.hint_shown = showing;
                hidden
                    .into_iter()
                    .chain(showing)
                    .map(Command::Hint)
                    .collect()
            }
        }
    }

    /// The label of the skip hint that shows (FR-9), `None` while none shows, as before the
    /// file's first frame. The end reads `Next Episode` when the played episode has a next one,
    /// and `Skip Credits` when it has not.
    #[must_use]
    pub fn skip_hint(&self) -> Option<&'static str> {
        let index = self.showing_hint()?;
        let segment = self.playback.as_ref()?.segments.as_ref()?.list.get(index)?;
        Some(self.hint_kind(segment.kind).label())
    }

    /// The time left of the skip hint that shows, taken from the playback position, never from a
    /// timer (`specs/022-skip-countdown.md`, FR-5). `None` while no hint shows.
    #[must_use]
    pub fn hint_time_left(&self) -> Option<f32> {
        let index = self.showing_hint()?;
        let playback = self.playback.as_ref()?;
        let segment = playback.segments.as_ref()?.list.get(index)?;
        Some(osd::narrowed_share(
            segment.time_left_at(playback.position?),
        ))
    }

    /// Gives `Command::HintEdge` once the skip hint's time left is a physical pixel or more from
    /// the one last handed over (`specs/022-skip-countdown.md`, FR-6), and takes the new one. A
    /// hint that shows, goes or gives way to another (`hint_moved`) starts the count again, as
    /// the UI redraws for it anyway.
    pub(super) fn edge_move(&mut self, hint_moved: bool) -> Option<Command> {
        let left = self.hint_time_left();
        let shown = self.edge_shown.filter(|_| !hint_moved);
        let (Some(left), Some(shown)) = (left, shown) else {
            self.edge_shown = left;
            return None;
        };
        if (left - shown).abs() * self.hint_pixels < 1.0 {
            return None;
        }
        self.edge_shown = Some(left);
        Some(Command::HintEdge)
    }

    /// Where the skip hint sits (FR-10): above the bottom panel while that shows, else in the
    /// frame's bottom right corner. It depends on the picture, the window and the bottom panel,
    /// never on whether a hint shows.
    #[must_use]
    pub fn hint_place(&self) -> frame::HintPlace {
        frame::hint_place(self.picture(), &self.overlay_sizes, self.osd_visible())
    }

    /// The `sub-pos` that draws subtitles above the top edge of the hint that shows, as a whole
    /// percent of the window's height from its top, rounded down (FR-19). `None` while no hint
    /// shows and while the window has no height.
    pub(super) fn hint_lift(&self) -> Option<u32> {
        self.showing_hint()?;
        let window_height = self.overlay_sizes.window_height;
        let top = self.hint_place().bottom - self.overlay_sizes.back_height;
        (window_height > 0.0)
            .then(|| whole_percent(100.0 * top / window_height).min(USUAL_SUBTITLE_POSITION))
    }

    /// Presses the hint that shows (FR-12), and gives its `Pressed` line first. A recap, an intro
    /// or inner credits hint seeks to the end of its segment and stays away until the position lies
    /// outside the segment's hint window (FR-14); it ends a replay that is on before its seek,
    /// wherever the seek lands (`specs/027-chapter-seeks.md`, FR-23). The end hint plays the next episode, or leaves
    /// playback when there is none. `None` when no hint shows.
    pub(super) fn press_hint(&mut self) -> Option<Vec<Command>> {
        let index = self.showing_hint()?;
        let line = self.hint_line(index, HintAction::Pressed)?;
        let mut commands = vec![Command::Hint(line)];
        match line.kind {
            HintKind::Next | HintKind::Leave => commands.extend(self.press_end_hint()),
            HintKind::Recap | HintKind::Intro | HintKind::Credits => {
                self.playback.as_mut()?.pressed = Some(index);
                commands.extend(self.end_replay(ReplayEnd::Seek));
                self.ask_seek(line.end.as_secs_f64());
                commands.push(Command::SeekTo(line.end));
            }
        }
        Some(commands)
    }

    /// Counts the played episode as played to its end (FR-15, FR-16). Then plays the episode after
    /// it, focused on the browse screen, or else does what the end of the file does.
    fn press_end_hint(&mut self) -> Vec<Command> {
        let Some((place, video)) = self.episode_after_played() else {
            return self.end_playback();
        };
        let mut commands = self.record_stop(true);
        self.focus_episode(place);
        commands.extend(self.start_playback(video));
        commands
    }

    /// A tap on the skip hint at `at`: presses the hint that shows, and mutes taps on the video
    /// just after it (FR-12). Does nothing else when no hint shows.
    pub(super) fn tap_skip_hint(&mut self, at: Duration) -> Vec<Command> {
        self.hint_tap = Some(at);
        self.press_hint().unwrap_or_default()
    }

    /// Dismisses the hint that shows: it stays away for its segment until the file closes, whatever
    /// the position does (FR-13). Gives its `Dismissed` line, `None` when no hint shows.
    pub(super) fn dismiss_hint(&mut self) -> Option<Command> {
        let index = self.showing_hint()?;
        let line = self.hint_line(index, HintAction::Dismissed)?;
        self.playback.as_mut()?.dismissed.push(index);
        Some(Command::Hint(line))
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

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounds down; NaN and negative percents give 0, saturates at u32::MAX"
)]
fn whole_percent(percent: f32) -> u32 {
    percent as u32
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use super::*;
    use crate::app::browse::{Layout, Zone};
    use crate::app::{Action, Screen, USUAL_SUBTITLE_POSITION};
    use crate::progress::{Entry, Stopped, Store};
    use crate::segments::{Chapter, EndSource, Span, Summary};
    use crate::test_support::{browsing, playing_card, video};

    const EPISODE_SECONDS: f64 = 1_440.0;

    #[test]
    fn whole_percent_pins_every_input() {
        assert_eq!(whole_percent(99.9), 99);
        assert_eq!(whole_percent(f32::NAN), 0);
        assert_eq!(whole_percent(-5.0), 0);
        assert_eq!(whole_percent(f32::INFINITY), u32::MAX);
    }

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

    /// A cold open, an opening of 90 s and two parts, none over 900 s in an episode of 1440 s, so
    /// Up and Down move by chapter.
    fn opening_chapters_to_move_by() -> Vec<Chapter> {
        vec![
            chapter("Prologue", 0.0),
            chapter("Opening", 60.0),
            chapter("Part A", 150.0),
            chapter("Part B", 700.0),
        ]
    }

    /// An ending of 140 s at the end of an episode of 1440 s: its hint reads `Next Episode` for an
    /// episode with a next one.
    fn ending_chapters() -> Vec<Chapter> {
        vec![chapter("Part A", 0.0), chapter("Ending", 1_300.0)]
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

    /// The loose film of a films shelf, playing.
    fn playing_film() -> App {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(vec![video("Akira (1988).mkv")]);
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
        let mut app = playing_card(2, 1);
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
        let _ = app.handle(Action::Confirm);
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

    /// `app` with its segments worked out and the video started at `position`, which a tick has
    /// seen: the `Shown` line of a hint that shows there is behind it.
    fn at(mut app: App, position: f64) -> App {
        let _ = tick_at(&mut app, 1);
        app.set_position(Some(position));
        let _ = app.playback_started();
        let _ = app.hint_moves();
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
    fn shows_no_hint_before_the_first_frame() {
        let mut app = episode_with(ending_chapters());
        let _ = tick_at(&mut app, 1);
        app.set_position(Some(1_350.0));
        assert_eq!(app.skip_hint(), None, "before the first frame");

        let commands = app.handle(Action::Confirm);

        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, Command::Play(..))),
            "{commands:?}"
        );
        let _ = app.playback_started();
        assert_eq!(app.skip_hint(), Some(osd::NEXT_EPISODE), "after it");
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
        let before = at(episode_with(ending_chapters()), 1_299.9);
        let end = at(episode_with(ending_chapters()), 1_300.0);

        assert_eq!(before.skip_hint(), None, "before the ending");
        assert_eq!(end.skip_hint(), Some("Next Episode"));
    }

    #[test]
    fn shows_next_episode_at_the_watched_point_of_an_episode_without_chapters() {
        let app = at(episode_with(Vec::new()), 1_296.0);

        assert_eq!(app.skip_hint(), Some(osd::NEXT_EPISODE));
    }

    /// The only episode of the first season of a series of two, playing, with the ending of
    /// `ending_chapters` read and a duration known.
    fn season_one_ending() -> App {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(vec![
            video("Show/Season 1/Show - 01.mkv"),
            video("Show/Season 2/Show - 01.mkv"),
        ]);
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        assert_eq!(app.playing_episode().map(|at| at.season), Some(0));
        app.set_chapters(ending_chapters());
        app.set_duration(Some(EPISODE_SECONDS));
        app
    }

    #[test]
    fn shows_next_episode_across_a_season() {
        let app = season_one_ending();

        assert_eq!(at(app, 1_350.0).skip_hint(), Some(osd::NEXT_EPISODE));
    }

    #[test]
    fn shows_skip_credits_at_the_end_of_a_last_episode() {
        let mut app = playing_card(2, 1);
        app.set_chapters(ending_chapters());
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

    /// A name, the chapters, and the start and the end of the count of the hint at one segment of
    /// a recap, an intro, inner credits and the end of an episode with a next one.
    fn counted_hints() -> Vec<(&'static str, Vec<Chapter>, f64, f64)> {
        let inner_credits = vec![
            chapter("Part A", 0.0),
            chapter("Credits", 600.0),
            chapter("Part B", 660.0),
        ];
        vec![
            ("recap", recap_and_intro_chapters(), 0.0, 57.0),
            ("intro", recap_and_intro_chapters(), 100.0, 177.0),
            ("inner credits", inner_credits, 600.0, 657.0),
            ("end", ending_chapters(), 1_300.0, 1_437.0),
        ]
    }

    #[test]
    fn hint_time_left_is_1_at_the_start_of_each_segment() {
        for (name, chapters, start, _) in counted_hints() {
            let app = at(episode_with(chapters), start);

            assert_eq!(app.hint_time_left(), Some(1.0), "{name}");
        }
    }

    #[test]
    fn hint_time_left_is_a_half_halfway_through_the_count_of_each_segment() {
        for (name, chapters, start, count_end) in counted_hints() {
            let app = at(episode_with(chapters), (start + count_end) / 2.0);

            assert_eq!(app.hint_time_left(), Some(0.5), "{name}");
        }
    }

    #[test]
    fn hint_time_left_is_below_a_thousandth_just_before_the_count_ends() {
        for (name, chapters, _, count_end) in counted_hints() {
            let app = at(episode_with(chapters), count_end - 0.001);

            let left = app.hint_time_left();
            assert!(left.is_some_and(|left| left < 0.001), "{name}: {left:?}");
        }
    }

    #[test]
    fn hint_time_left_is_none_at_the_end_of_the_count_where_the_hint_goes() {
        for (name, chapters, _, count_end) in counted_hints() {
            let app = at(episode_with(chapters), count_end);

            assert_eq!(app.hint_time_left(), None, "{name}");
        }
    }

    #[test]
    fn hint_time_left_is_none_outside_a_segment() {
        let app = at(episode_with(recap_and_intro_chapters()), 80.0);

        assert_eq!(app.skip_hint(), None);
        assert_eq!(app.hint_time_left(), None);
    }

    #[test]
    fn hint_time_left_of_a_hint_that_a_seek_brings_is_the_time_left_at_the_new_position() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 80.0);

        let _ = moved_to(&mut app, 138.5, 2);

        assert_eq!(app.hint_time_left(), Some(0.5));
    }

    #[test]
    fn hint_time_left_follows_a_seek_within_a_segment_at_once() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 100.0);
        assert_eq!(app.hint_time_left(), Some(1.0), "at the start");

        let _ = moved_to(&mut app, 138.5, 2);
        assert_eq!(app.hint_time_left(), Some(0.5), "a seek forward");
        let _ = moved_to(&mut app, 119.25, 3);
        assert_eq!(app.hint_time_left(), Some(0.75), "a seek back");
    }

    #[test]
    fn hint_time_left_is_none_while_paused_and_the_time_left_of_the_position_on_resume() {
        let mut app = at(episode_with(opening_chapters()), 90.0);
        assert_eq!(app.hint_time_left(), Some(1.0), "playing");

        app.set_position(Some(0.0));
        pause(&mut app);
        app.set_position(Some(90.0));
        assert_eq!(app.hint_time_left(), None, "paused");
        app.set_position(Some(128.5));
        assert_eq!(app.hint_time_left(), None, "a seek while paused");
        let _ = app.handle(Action::Confirm);
        assert_eq!(app.hint_time_left(), Some(0.5), "resumed");
    }

    /// The intro of `recap_and_intro_chapters`, counted from 100 s to 177 s, at its start, with
    /// the tick that takes its time left behind it.
    fn counting_intro(drawn_width: f32, scale_factor: f32) -> App {
        let mut app = at(episode_with(recap_and_intro_chapters()), 100.0);
        app.set_hint_pixels(drawn_width, scale_factor);
        let _ = moved_to(&mut app, 100.0, 2);
        app
    }

    #[test]
    fn hint_edge_follows_each_physical_pixel() {
        let mut app = counting_intro(143.1, 32.0 / 12.0);
        let physical_width = 143.1 * 32.0 / 12.0;
        let seconds_per_pixel = 77.0 / physical_width;

        let edges: Vec<bool> = (1..=9_u32)
            .map(|step| {
                let position = 100.0 + f64::from(step) * 0.4 * seconds_per_pixel;
                moved_to(&mut app, position, 2 + u64::from(step)).contains(&Command::HintEdge)
            })
            .collect();

        assert_eq!(
            edges,
            [false, false, true, false, false, true, false, false, true]
        );
    }

    #[test]
    fn hint_edge_follows_a_seek_within_a_segment_at_once() {
        let mut app = counting_intro(240.0, 1.0);

        assert!(
            moved_to(&mut app, 138.5, 3).contains(&Command::HintEdge),
            "a seek forward"
        );
        assert!(
            moved_to(&mut app, 119.25, 4).contains(&Command::HintEdge),
            "a seek back"
        );
    }

    #[test]
    fn hint_edge_is_not_given_before_the_pixels_of_the_hint_are_known() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 100.0);
        let _ = moved_to(&mut app, 100.0, 2);

        assert!(!moved_to(&mut app, 170.0, 3).contains(&Command::HintEdge));
    }

    #[test]
    fn hint_edge_is_not_given_for_a_hint_that_shows_or_goes() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 80.0);
        app.set_hint_pixels(240.0, 1.0);
        let _ = moved_to(&mut app, 80.0, 2);

        assert!(
            !moved_to(&mut app, 138.5, 3).contains(&Command::HintEdge),
            "the hint shows"
        );
        assert!(
            !moved_to(&mut app, 80.0, 4).contains(&Command::HintEdge),
            "the hint goes"
        );
        assert!(
            !moved_to(&mut app, 119.25, 5).contains(&Command::HintEdge),
            "the hint shows again"
        );
    }

    #[test]
    fn hint_edge_restarts_when_another_hint_shows() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 0.0);
        app.set_hint_pixels(240.0, 1.0);
        let recap_seconds_per_pixel = 57.0 / 240.0;
        let intro_seconds_per_pixel = 77.0 / 240.0;

        assert!(
            !moved_to(&mut app, 0.5 * recap_seconds_per_pixel, 2).contains(&Command::HintEdge),
            "half a pixel into the recap"
        );
        assert!(
            !moved_to(&mut app, 100.0, 3).contains(&Command::HintEdge),
            "the start of the intro"
        );
        assert!(
            !moved_to(&mut app, 100.0 + 0.7 * intro_seconds_per_pixel, 4)
                .contains(&Command::HintEdge),
            "0.7 pixel into the intro"
        );
        assert!(
            moved_to(&mut app, 100.0 + 1.1 * intro_seconds_per_pixel, 5)
                .contains(&Command::HintEdge),
            "1.1 pixels into the intro"
        );
    }

    #[test]
    fn shows_no_hint_of_a_pressed_segment() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO), "before the press");
        app.playback.as_mut().unwrap().pressed = Some(0);

        assert_eq!(app.skip_hint(), None);
    }

    /// `app` with the playing OSD opened by an A, which presses no hint while none shows.
    fn with_the_playing_osd(mut app: App) -> App {
        assert_eq!(app.skip_hint(), None);
        let _ = app.handle(Action::Confirm);
        assert!(app.osd_visible());
        assert!(!app.paused());
        app
    }

    fn a_label_of(app: &App) -> &'static str {
        app.osd_hints()[0].label
    }

    fn glyphs_and_labels(app: &App) -> Vec<(&'static str, &'static str)> {
        app.osd_hints()
            .iter()
            .map(|hint| (hint.glyph, hint.label))
            .collect()
    }

    #[test]
    fn a_hint_reads_skip_recap_while_the_recap_hint_shows() {
        let app = at(
            with_the_playing_osd(episode_with(recap_and_intro_chapters())),
            10.0,
        );

        assert_eq!(a_label_of(&app), "Skip Recap");
    }

    #[test]
    fn a_hint_reads_skip_intro_while_the_intro_hint_shows() {
        let app = at(
            with_the_playing_osd(episode_with(opening_chapters())),
            100.0,
        );

        assert_eq!(a_label_of(&app), "Skip Intro");
    }

    #[test]
    fn a_hint_reads_skip_credits_while_the_inner_credits_hint_shows() {
        let chapters = vec![
            chapter("Part A", 0.0),
            chapter("Credits", 600.0),
            chapter("Part B", 660.0),
        ];
        let app = at(with_the_playing_osd(episode_with(chapters)), 600.0);

        assert_eq!(a_label_of(&app), "Skip Credits");
    }

    #[test]
    fn a_hint_reads_next_episode_while_the_end_hint_shows() {
        let app = at(
            with_the_playing_osd(episode_with(ending_chapters())),
            1_350.0,
        );

        assert_eq!(a_label_of(&app), "Next Episode");
    }

    #[test]
    fn a_hint_keeps_the_other_hints_of_the_row_and_the_info_label() {
        let mut app = at(
            with_the_playing_osd(episode_with(opening_chapters())),
            100.0,
        );
        assert_eq!(
            glyphs_and_labels(&app),
            [
                ("A", "Skip Intro"),
                ("◀ ▶", "10 s"),
                ("▲ ▼", "60 s"),
                ("Y", "Info"),
                ("B", "Hide"),
            ]
        );

        let _ = app.handle(Action::ToggleInfo);
        assert_eq!(
            glyphs_and_labels(&app),
            [
                ("A", "Skip Intro"),
                ("◀ ▶", "10 s"),
                ("▲ ▼", "60 s"),
                ("Y", "Hide"),
                ("B", "Hide"),
            ]
        );
    }

    #[test]
    fn the_up_down_hint_reads_chapter_beside_a_skip_label() {
        let app = at(
            with_the_playing_osd(episode_with(opening_chapters_to_move_by())),
            100.0,
        );

        assert_eq!(
            glyphs_and_labels(&app),
            [
                ("A", "Skip Intro"),
                ("◀ ▶", "10 s"),
                ("▲ ▼", "Chapter"),
                ("Y", "Info"),
                ("B", "Hide"),
            ]
        );
    }

    #[test]
    fn up_after_a_press_counts_from_the_end_of_the_skipped_segment() {
        let mut app = at(episode_with(opening_chapters_to_move_by()), 100.0);
        let _ = app.handle(Action::Confirm);

        let seeks: Vec<Command> = app
            .handle(Action::Up)
            .into_iter()
            .filter(|command| matches!(command, Command::SeekTo(_)))
            .collect();

        assert_eq!(seeks, [seek_to_seconds(700)]);
    }

    #[test]
    fn a_hint_reads_pause_while_no_hint_shows() {
        let app = at(with_the_playing_osd(episode_with(opening_chapters())), 50.0);

        assert_eq!(app.osd_hints(), osd::PLAYING_HINTS);
    }

    #[test]
    fn a_hint_reads_resume_while_paused_in_a_segment() {
        let mut app = at(episode_with(opening_chapters()), 50.0);
        pause(&mut app);
        app.set_position(Some(100.0));
        assert_eq!(app.skip_hint(), None);

        assert_eq!(app.osd_hints(), osd::PAUSED_HINTS);
    }

    #[test]
    fn a_hint_reads_pause_again_when_the_position_leaves_the_segment() {
        let mut app = at(
            with_the_playing_osd(episode_with(opening_chapters())),
            100.0,
        );
        assert_eq!(a_label_of(&app), osd::SKIP_INTRO);

        app.set_position(Some(170.0));

        assert_eq!(app.osd_hints(), osd::PLAYING_HINTS);
    }

    #[test]
    fn a_hint_reads_pause_again_after_a_press_while_the_osd_stays() {
        let mut app = at(
            with_the_playing_osd(episode_with(opening_chapters())),
            100.0,
        );

        let _ = app.handle(Action::Confirm);

        assert!(app.osd_visible());
        assert_eq!(app.osd_hints(), osd::PLAYING_HINTS);
    }

    #[test]
    fn a_hint_reads_pause_again_after_a_dismissal_while_the_osd_stays() {
        let mut app = at(
            with_the_playing_osd(episode_with(opening_chapters())),
            100.0,
        );

        let _ = app.handle(Action::Back);

        assert!(app.osd_visible());
        assert_eq!(app.osd_hints(), osd::PLAYING_HINTS);
    }

    #[test]
    fn a_hint_gives_no_bottom_panel_hints_without_the_playing_osd() {
        let app = at(episode_with(opening_chapters()), 100.0);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO));
        assert!(!app.osd_visible());

        assert_eq!(app.osd_hints(), Vec::new());
    }

    fn seek_to_seconds(seconds: u64) -> Command {
        Command::SeekTo(Duration::from_secs(seconds))
    }

    /// The `hint` line of a hint whose segment runs from `start` to `end` seconds, at `position`.
    fn hint_line(
        kind: HintKind,
        action: HintAction,
        (start, end): (u64, u64),
        position: f64,
    ) -> Command {
        Command::Hint(HintLine {
            kind,
            action,
            start: Duration::from_secs(start),
            end: Duration::from_secs(end),
            position: Duration::from_secs_f64(position),
        })
    }

    /// The `Pressed` line of the opening of `opening_chapters`, at `position`.
    fn pressed_opening(position: f64) -> Command {
        hint_line(HintKind::Intro, HintAction::Pressed, (90, 170), position)
    }

    /// The commands of a press of the opening's hint of `opening_chapters` at `position`: its
    /// `Pressed` line, the seek to its end and its `Hidden` line.
    fn skipping_the_opening(position: f64) -> Vec<Command> {
        vec![
            pressed_opening(position),
            seek_to_seconds(170),
            hint_line(HintKind::Intro, HintAction::Hidden, (90, 170), position),
        ]
    }

    /// The commands of a dismissal of the opening's hint of `opening_chapters` at `position`: its
    /// `Dismissed` line and its `Hidden` line.
    fn dismissing_the_opening(position: f64) -> Vec<Command> {
        vec![
            hint_line(HintKind::Intro, HintAction::Dismissed, (90, 170), position),
            hint_line(HintKind::Intro, HintAction::Hidden, (90, 170), position),
        ]
    }

    /// The `Pressed` line of the ending of `ending_chapters`, at 1350 s, of the given kind.
    fn pressed_ending(kind: HintKind) -> Command {
        hint_line(kind, HintAction::Pressed, (1_300, 1_440), 1_350.0)
    }

    /// The `Hidden` line of the ending of `ending_chapters`, at 1350 s, of the given kind.
    fn hidden_ending(kind: HintKind) -> Command {
        hint_line(kind, HintAction::Hidden, (1_300, 1_440), 1_350.0)
    }

    #[test]
    fn press_seeks_to_the_end_of_a_recap() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 10.0);

        assert_eq!(
            app.handle(Action::Confirm),
            vec![
                hint_line(HintKind::Recap, HintAction::Pressed, (0, 60), 10.0),
                seek_to_seconds(60),
                hint_line(HintKind::Recap, HintAction::Hidden, (0, 60), 10.0)
            ]
        );
    }

    #[test]
    fn press_seeks_to_the_end_of_an_intro() {
        let mut app = at(episode_with(opening_chapters()), 100.0);

        assert_eq!(app.handle(Action::Confirm), skipping_the_opening(100.0));
    }

    #[test]
    fn press_seeks_to_the_end_of_inner_credits() {
        let chapters = vec![
            chapter("Part A", 0.0),
            chapter("Credits", 600.0),
            chapter("Part B", 660.0),
        ];
        let mut app = at(episode_with(chapters), 620.0);

        assert_eq!(
            app.handle(Action::Confirm),
            vec![
                hint_line(HintKind::Credits, HintAction::Pressed, (600, 660), 620.0),
                seek_to_seconds(660),
                hint_line(HintKind::Credits, HintAction::Hidden, (600, 660), 620.0)
            ]
        );
    }

    #[test]
    fn press_without_the_playing_osd_shows_no_osd_and_does_not_pause() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert!(!app.osd_visible());

        let commands = app.handle(Action::Confirm);

        assert_eq!(commands, skipping_the_opening(100.0));
        assert!(!app.osd_visible());
        assert!(!app.paused());
    }

    #[test]
    fn press_with_the_playing_osd_keeps_it_and_does_not_pause() {
        let mut app = at(
            with_the_playing_osd(episode_with(opening_chapters())),
            100.0,
        );

        let commands = app.handle(Action::Confirm);

        assert_eq!(commands, skipping_the_opening(100.0));
        assert!(app.osd_visible());
        assert!(!app.paused());
    }

    #[test]
    fn press_starts_the_playing_osds_five_seconds_again() {
        let mut app = at(
            with_the_playing_osd(episode_with(opening_chapters())),
            100.0,
        );
        let _ = tick_at(&mut app, 4);
        let _ = app.handle(Action::Confirm);

        let _ = tick_at(&mut app, 6);
        assert!(app.osd_visible(), "6 s after the A, 2 s after the press");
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
        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::Pause(true), Command::SaveProgress]
        );
        assert!(app.paused());
    }

    #[test]
    fn press_does_not_seek_from_the_end_hint() {
        let mut app = at(episode_with(ending_chapters()), 1_350.0);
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
        assert_eq!(
            app.handle(Action::Back),
            vec![
                hint_line(HintKind::Recap, HintAction::Dismissed, (0, 60), 10.0),
                hint_line(HintKind::Recap, HintAction::Hidden, (0, 60), 10.0)
            ]
        );
        app
    }

    #[test]
    fn dismiss_takes_three_back_presses_with_the_playing_osd() {
        let mut app = at(
            with_the_playing_osd(episode_with(opening_chapters())),
            100.0,
        );
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO));

        assert_eq!(
            app.handle(Action::Back),
            dismissing_the_opening(100.0),
            "the hint"
        );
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

        assert_eq!(
            app.handle(Action::Back),
            dismissing_the_opening(100.0),
            "the hint"
        );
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
        assert_eq!(
            app.handle(Action::Back),
            vec![
                hint_line(HintKind::Intro, HintAction::Shown, (100, 180), 120.0),
                hint_line(HintKind::Intro, HintAction::Dismissed, (100, 180), 120.0),
                hint_line(HintKind::Intro, HintAction::Hidden, (100, 180), 120.0)
            ]
        );
        assert_eq!(app.skip_hint(), None, "the dismissed opening");

        app.set_position(Some(10.0));
        assert_eq!(app.skip_hint(), None, "the recap stays dismissed");
    }

    #[test]
    fn dismiss_takes_the_next_episode_hint_away_too() {
        let mut app = at(episode_with(ending_chapters()), 1_350.0);
        assert_eq!(app.skip_hint(), Some(osd::NEXT_EPISODE));

        assert_eq!(
            app.handle(Action::Back),
            vec![
                hint_line(
                    HintKind::Next,
                    HintAction::Dismissed,
                    (1_300, 1_440),
                    1_350.0
                ),
                hidden_ending(HintKind::Next)
            ]
        );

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

        assert_eq!(hint_tap_at(&mut app, 1_000), skipping_the_opening(100.0));
        assert_eq!(app.skip_hint(), None);
    }

    #[test]
    fn tap_leaves_the_playing_osd_as_it_was_and_does_not_pause() {
        for with_osd in [false, true] {
            let mut app = episode_with(opening_chapters());
            if with_osd {
                app = with_the_playing_osd(app);
            }
            let mut app = at(app, 100.0);

            let commands = hint_tap_at(&mut app, 1_000);

            assert_eq!(commands, skipping_the_opening(100.0), "osd {with_osd}");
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
        assert_eq!(hint_tap_at(&mut app, 1_000), skipping_the_opening(100.0));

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

    const FIRST_EPISODE: &str = "Show/Show - 01.mkv";
    const SECOND_EPISODE: &str = "Show/Show - 02.mkv";

    fn entry_of(app: &App, key: &str) -> Entry {
        app.progress_snapshot()
            .get(key)
            .cloned()
            .unwrap_or_default()
    }

    fn play_of(name: &str, start: Option<u32>) -> Command {
        Command::Play(Path::new("/media").join(name), start)
    }

    /// The `progress` line of a stop that left an episode of 1440 s watched at `position`.
    fn watched_at(position: u32) -> Command {
        Command::ProgressStopped(Stopped {
            watched: true,
            unfinished: false,
            position: Some(position),
            duration: Some(1_440),
        })
    }

    /// The `progress` line of a stop that left an episode of 1440 s unwatched at `position`.
    fn unwatched_at(position: u32, unfinished: bool) -> Command {
        Command::ProgressStopped(Stopped {
            watched: false,
            unfinished,
            position: Some(position),
            duration: Some(1_440),
        })
    }

    #[test]
    fn next_counts_the_episode_as_played_and_plays_the_next_one() {
        let mut app = at(episode_with(ending_chapters()), 1_350.0);
        assert_eq!(app.skip_hint(), Some(osd::NEXT_EPISODE));

        let commands = app.handle(Action::Confirm);

        assert_eq!(
            commands,
            vec![
                pressed_ending(HintKind::Next),
                Command::SaveProgress,
                watched_at(1_350),
                play_of(SECOND_EPISODE, None),
                hidden_ending(HintKind::Next)
            ]
        );
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(
            app.playing().map(|video| video.name.as_str()),
            Some("Show - 02.mkv")
        );
        let pressed = entry_of(&app, FIRST_EPISODE);
        assert!(pressed.watched);
        assert!(pressed.played);
        assert_eq!(pressed.position, None);
        assert!(pressed.last_played.is_some());
    }

    #[test]
    fn next_marks_an_episode_watched_before_its_watched_point() {
        let chapters = vec![chapter("Part A", 0.0), chapter("Ending", 1_000.0)];
        let mut app = at(episode_with(chapters), 1_100.0);
        assert_eq!(app.skip_hint(), Some(osd::NEXT_EPISODE));

        let commands = app.handle(Action::Confirm);

        assert!(commands.contains(&watched_at(1_100)), "{commands:?}");
        let pressed = entry_of(&app, FIRST_EPISODE);
        assert!(pressed.watched);
        assert_eq!(pressed.position, None);
    }

    #[test]
    fn next_plays_the_next_episode_from_its_saved_position() {
        let mut app = episode_with(ending_chapters());
        let mut store = Store::default();
        *store.entry_mut(SECOND_EPISODE) = Entry {
            position: Some(300),
            duration: Some(1_440),
            ..Entry::default()
        };
        app.set_progress(store);
        let mut app = at(app, 1_350.0);

        let commands = app.handle(Action::Confirm);

        assert!(
            commands.contains(&play_of(SECOND_EPISODE, Some(295))),
            "{commands:?}"
        );
    }

    #[test]
    fn next_by_a_tap_on_the_hint_plays_the_next_episode() {
        let mut app = at(episode_with(ending_chapters()), 1_350.0);

        let commands = hint_tap_at(&mut app, 1_000);

        assert_eq!(
            commands,
            vec![
                pressed_ending(HintKind::Next),
                Command::SaveProgress,
                watched_at(1_350),
                play_of(SECOND_EPISODE, None),
                hidden_ending(HintKind::Next)
            ]
        );
    }

    #[test]
    fn tap_on_the_video_just_after_a_tap_on_next_episode_is_ignored() {
        let mut app = at(episode_with(ending_chapters()), 1_350.0);
        let _ = hint_tap_at(&mut app, 1_000);

        assert_eq!(video_tap_at(&mut app, 1_200), Vec::new());
        assert_eq!(
            app.playing().map(|video| video.name.as_str()),
            Some("Show - 02.mkv")
        );
        assert!(!app.info_visible());
    }

    #[test]
    fn next_crosses_a_season() {
        let mut app = at(season_one_ending(), 1_350.0);

        let commands = app.handle(Action::Confirm);

        assert!(
            commands.contains(&play_of("Show/Season 2/Show - 01.mkv", None)),
            "{commands:?}"
        );
        assert_eq!(app.playing_episode().map(|at| at.season), Some(1));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn next_focuses_the_next_episode_and_scrolls_the_grid_to_it() {
        let mut app = playing_card(6, 1);
        app.set_layout(Layout {
            tiles: 1,
            columns: 2,
            rows: 1,
        });
        app.set_chapters(ending_chapters());
        app.set_duration(Some(EPISODE_SECONDS));
        let mut app = at(app, 1_350.0);
        assert_eq!((app.card(), app.first_row()), (Some(1), 0));

        let _ = app.handle(Action::Confirm);

        assert_eq!((app.card(), app.first_row()), (Some(2), 1));
    }

    #[test]
    fn next_starts_with_the_info_panel_and_the_osd_hidden() {
        let mut app = at(
            with_the_playing_osd(episode_with(ending_chapters())),
            1_350.0,
        );
        let _ = app.handle(Action::ToggleInfo);
        assert!(app.info_visible() && app.osd_visible());

        let commands = app.handle(Action::Confirm);

        assert!(!app.info_visible());
        assert!(!app.osd_visible());
        assert!(
            commands.contains(&Command::SubtitlePosition(USUAL_SUBTITLE_POSITION)),
            "{commands:?}"
        );
    }

    #[test]
    fn next_then_back_returns_to_the_browse_screen_with_the_next_episode_focused() {
        let mut app = at(episode_with(ending_chapters()), 1_350.0);
        let _ = app.handle(Action::Confirm);
        let _ = app.playback_started();

        let commands = app.handle(Action::Back);

        assert_eq!(commands.first(), Some(&Command::Stop));
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.card(), Some(1));
        assert!(entry_of(&app, FIRST_EPISODE).watched, "the pressed one");
    }

    #[test]
    fn leave_marks_the_last_episode_watched_and_returns_to_the_browse_screen() {
        let mut app = playing_card(2, 1);
        app.set_chapters(ending_chapters());
        app.set_duration(Some(EPISODE_SECONDS));
        let mut app = at(app, 1_350.0);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_CREDITS));

        let commands = app.handle(Action::Confirm);

        assert_eq!(
            commands,
            vec![
                pressed_ending(HintKind::Leave),
                Command::Stop,
                Command::SaveProgress,
                watched_at(1_350),
                hidden_ending(HintKind::Leave)
            ]
        );
        assert_eq!(app.screen(), Screen::Browse);
        assert!(entry_of(&app, SECOND_EPISODE).watched);
    }

    /// The third of three episodes, playing its ending.
    fn last_of_three() -> App {
        let mut app = playing_card(3, 2);
        app.set_chapters(ending_chapters());
        app.set_duration(Some(EPISODE_SECONDS));
        at(app, 1_350.0)
    }

    #[test]
    fn leave_does_what_the_end_of_the_file_does() {
        let mut pressed = last_of_three();
        let mut ended = last_of_three();
        assert_eq!(pressed.skip_hint(), Some(osd::SKIP_CREDITS));

        let commands = pressed.handle(Action::Confirm);

        assert_eq!(commands.first(), Some(&pressed_ending(HintKind::Leave)));
        assert_eq!(commands[1..], ended.playback_ended());
        assert_eq!(commands.get(1), Some(&Command::Stop));
        assert_eq!(pressed.screen(), Screen::Browse);
        assert_eq!(
            (pressed.selected_season(), pressed.card()),
            (ended.selected_season(), ended.card())
        );
        assert_eq!(pressed.card(), Some(0), "the series starts over");
        assert_eq!(
            entry_of(&pressed, "Show/Show - 03.mkv"),
            entry_of(&ended, "Show/Show - 03.mkv")
        );
    }

    #[test]
    fn leave_keeps_the_film_tile_focused() {
        let mut app = playing_film();
        app.set_chapters(vec![chapter("Film", 0.0), chapter("End Credits", 6_600.0)]);
        app.set_duration(Some(7_200.0));
        let mut app = at(app, 6_700.0);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_CREDITS));

        let commands = app.handle(Action::Confirm);

        assert_eq!(
            commands,
            vec![
                hint_line(
                    HintKind::Leave,
                    HintAction::Pressed,
                    (6_600, 7_200),
                    6_700.0
                ),
                Command::Stop,
                Command::SaveProgress,
                Command::ProgressStopped(Stopped {
                    watched: true,
                    unfinished: false,
                    position: Some(6_700),
                    duration: Some(7_200),
                }),
                hint_line(HintKind::Leave, HintAction::Hidden, (6_600, 7_200), 6_700.0)
            ]
        );
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!((app.zone(), app.card()), (Some(Zone::Series), None));
        assert!(entry_of(&app, "Akira (1988).mkv").watched);
    }

    #[test]
    fn line_of_a_pressed_recap_holds_its_segment_and_the_position() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 10.5);

        let commands = app.handle(Action::Confirm);

        assert_eq!(
            commands.first(),
            Some(&hint_line(
                HintKind::Recap,
                HintAction::Pressed,
                (0, 60),
                10.5
            ))
        );
    }

    #[test]
    fn line_of_a_pressed_intro_holds_a_position_to_the_hundredth() {
        let mut app = at(episode_with(opening_chapters()), 100.25);

        let commands = app.handle(Action::Confirm);

        assert_eq!(commands.first(), Some(&pressed_opening(100.25)));
    }

    #[test]
    fn line_of_pressed_inner_credits_is_of_kind_credits() {
        let chapters = vec![
            chapter("Part A", 0.0),
            chapter("Credits", 600.0),
            chapter("Part B", 660.0),
        ];
        let mut app = at(episode_with(chapters), 620.0);

        let commands = app.handle(Action::Confirm);

        assert_eq!(
            commands.first(),
            Some(&hint_line(
                HintKind::Credits,
                HintAction::Pressed,
                (600, 660),
                620.0
            ))
        );
    }

    #[test]
    fn line_of_a_pressed_end_with_a_next_episode_is_of_kind_next() {
        let mut app = at(episode_with(ending_chapters()), 1_350.0);

        let commands = app.handle(Action::Confirm);

        assert_eq!(commands.first(), Some(&pressed_ending(HintKind::Next)));
    }

    #[test]
    fn line_of_a_pressed_end_of_a_last_episode_is_of_kind_leave() {
        let mut app = last_of_three();

        let commands = app.handle(Action::Confirm);

        assert_eq!(commands.first(), Some(&pressed_ending(HintKind::Leave)));
    }

    #[test]
    fn line_of_a_pressed_end_of_a_film_is_of_kind_leave() {
        let mut app = playing_film();
        app.set_chapters(vec![chapter("Film", 0.0), chapter("End Credits", 6_600.0)]);
        app.set_duration(Some(7_200.0));
        let mut app = at(app, 6_700.0);

        let commands = app.handle(Action::Confirm);

        assert_eq!(
            commands.first(),
            Some(&hint_line(
                HintKind::Leave,
                HintAction::Pressed,
                (6_600, 7_200),
                6_700.0
            ))
        );
    }

    #[test]
    fn line_of_a_tap_on_the_hint_is_a_pressed_line() {
        let mut app = at(episode_with(opening_chapters()), 100.0);

        let commands = hint_tap_at(&mut app, 1_000);

        assert_eq!(commands.first(), Some(&pressed_opening(100.0)));
    }

    #[test]
    fn line_of_a_dismissed_hint_holds_its_segment_and_the_position() {
        let mut app = at(episode_with(opening_chapters()), 120.5);

        let commands = app.handle(Action::Back);

        assert_eq!(commands, dismissing_the_opening(120.5));
    }

    #[test]
    fn line_is_not_given_for_a_dismissal_of_a_pressed_hint() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = app.handle(Action::Confirm);

        let commands = app.handle(Action::Back);

        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, Command::Hint(_))),
            "{commands:?}"
        );
    }

    #[test]
    fn line_is_not_given_without_a_showing_hint() {
        let mut app = at(episode_with(opening_chapters()), 50.0);

        let mut commands = hint_tap_at(&mut app, 1_000);
        commands.extend(app.handle(Action::Confirm));
        commands.extend(app.handle(Action::Back));
        commands.extend(app.handle(Action::Back));

        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, Command::Hint(_))),
            "{commands:?}"
        );
    }

    /// A line of the opening's hint of `opening_chapters`, at `position`.
    fn opening_line(action: HintAction, position: f64) -> Command {
        hint_line(HintKind::Intro, action, (90, 170), position)
    }

    fn hint_lines(commands: &[Command]) -> Vec<Command> {
        commands
            .iter()
            .filter(|command| matches!(command, Command::Hint(_)))
            .cloned()
            .collect()
    }

    /// Sets the position, then ticks at `seconds`, as the shell does.
    fn moved_to(app: &mut App, position: f64, seconds: u64) -> Vec<Command> {
        app.set_position(Some(position));
        tick_at(app, seconds)
    }

    #[test]
    fn moves_give_a_shown_line_at_the_tick_that_reaches_the_start_of_a_segment() {
        let mut app = episode_with(opening_chapters());
        let _ = tick_at(&mut app, 1);
        let _ = app.playback_started();

        assert_eq!(
            moved_to(&mut app, 89.9, 2),
            vec![Command::SaveProgress],
            "just before"
        );
        assert_eq!(
            moved_to(&mut app, 90.0, 3),
            vec![opening_line(HintAction::Shown, 90.0)],
            "at the start"
        );
    }

    #[test]
    fn moves_give_no_line_while_the_hint_goes_on_showing() {
        let mut app = at(episode_with(opening_chapters()), 100.0);

        assert_eq!(moved_to(&mut app, 110.0, 2), Vec::new());
        assert_eq!(moved_to(&mut app, 166.9, 3), Vec::new());
    }

    #[test]
    fn moves_give_a_hidden_line_at_the_tick_that_reaches_three_seconds_before_the_end() {
        let mut app = at(episode_with(opening_chapters()), 166.9);

        assert_eq!(
            moved_to(&mut app, 167.0, 2),
            vec![opening_line(HintAction::Hidden, 167.0)]
        );
        assert_eq!(moved_to(&mut app, 168.0, 3), Vec::new(), "once");
    }

    #[test]
    fn moves_give_a_hidden_line_at_the_position_a_seek_out_went_to() {
        let mut app = at(episode_with(opening_chapters()), 100.0);

        assert_eq!(
            moved_to(&mut app, 10.0, 2),
            vec![opening_line(HintAction::Hidden, 10.0)]
        );
    }

    #[test]
    fn moves_give_a_shown_line_again_after_a_seek_back() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = moved_to(&mut app, 10.0, 2);

        assert_eq!(
            moved_to(&mut app, 95.0, 3),
            vec![opening_line(HintAction::Shown, 95.0)]
        );
    }

    #[test]
    fn moves_give_a_hidden_line_then_a_shown_line_when_a_seek_goes_from_one_hint_to_another() {
        let mut app = at(episode_with(recap_and_intro_chapters()), 10.0);

        assert_eq!(
            moved_to(&mut app, 120.0, 2),
            vec![
                Command::SaveProgress,
                hint_line(HintKind::Recap, HintAction::Hidden, (0, 60), 120.0),
                hint_line(HintKind::Intro, HintAction::Shown, (100, 180), 120.0)
            ]
        );
    }

    #[test]
    fn moves_give_a_hidden_line_then_a_shown_line_when_a_seek_goes_between_hints_of_one_kind() {
        let chapters = vec![
            chapter("Part A", 0.0),
            chapter("Credits", 100.0),
            chapter("Part B", 160.0),
            chapter("Credits", 600.0),
            chapter("Part C", 660.0),
        ];
        let mut app = at(episode_with(chapters), 110.0);

        assert_eq!(
            moved_to(&mut app, 620.0, 2),
            vec![
                hint_line(HintKind::Credits, HintAction::Hidden, (100, 160), 620.0),
                hint_line(HintKind::Credits, HintAction::Shown, (600, 660), 620.0)
            ]
        );
    }

    #[test]
    fn moves_follow_the_segments_line_in_the_tick_that_works_the_segments_out() {
        let mut app = episode_with(opening_chapters());
        app.set_position(Some(100.0));
        let _ = app.playback_started();

        assert_eq!(
            tick_at(&mut app, 1),
            vec![
                Command::SegmentsFound(opening_summary()),
                opening_line(HintAction::Shown, 100.0)
            ]
        );
    }

    #[test]
    fn moves_give_a_hidden_line_at_a_pause_and_a_shown_line_at_the_resume() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        let _ = video_tap_at(&mut app, 1_000);

        let paused = video_tap_at(&mut app, 1_100);

        assert!(app.paused());
        assert_eq!(
            hint_lines(&paused),
            vec![opening_line(HintAction::Hidden, 100.0)]
        );
        assert_eq!(moved_to(&mut app, 100.0, 2), Vec::new(), "while paused");
        let resumed = app.handle(Action::Confirm);
        assert!(!app.paused());
        assert_eq!(
            hint_lines(&resumed),
            vec![opening_line(HintAction::Shown, 100.0)]
        );
    }

    #[test]
    fn moves_give_a_hidden_line_after_the_pressed_line_and_a_shown_line_after_a_seek_back() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert_eq!(app.handle(Action::Confirm), skipping_the_opening(100.0));

        assert_eq!(moved_to(&mut app, 170.0, 2), Vec::new(), "after the seek");
        assert_eq!(
            moved_to(&mut app, 100.0, 3),
            vec![opening_line(HintAction::Shown, 100.0)],
            "after a seek back"
        );
    }

    #[test]
    fn moves_give_one_hidden_line_for_a_dismissal() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert_eq!(app.handle(Action::Back), dismissing_the_opening(100.0));

        assert_eq!(moved_to(&mut app, 10.0, 2), Vec::new());
        assert_eq!(moved_to(&mut app, 100.0, 3), Vec::new());
    }

    #[test]
    fn moves_give_a_shown_line_before_the_press_of_a_hint_that_no_tick_has_seen() {
        let mut app = episode_with(opening_chapters());
        let _ = tick_at(&mut app, 1);
        app.set_position(Some(100.0));
        let _ = app.playback_started();

        assert_eq!(
            app.handle(Action::Confirm),
            [
                vec![opening_line(HintAction::Shown, 100.0)],
                skipping_the_opening(100.0)
            ]
            .concat()
        );
    }

    #[test]
    fn moves_give_a_hidden_line_at_the_end_of_the_file_at_the_last_position_seen() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert_eq!(moved_to(&mut app, 110.0, 2), Vec::new());

        assert_eq!(
            app.playback_ended(),
            vec![
                Command::Stop,
                Command::SaveProgress,
                watched_at(110),
                opening_line(HintAction::Hidden, 110.0)
            ]
        );
        assert_eq!(tick_at(&mut app, 3), Vec::new(), "once");
    }

    #[test]
    fn moves_give_a_hidden_line_when_the_playback_fails() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert_eq!(moved_to(&mut app, 110.0, 2), Vec::new());

        assert_eq!(
            app.playback_failed("unsupported"),
            vec![
                Command::Stop,
                Command::SaveProgress,
                unwatched_at(110, true),
                opening_line(HintAction::Hidden, 110.0)
            ]
        );
    }

    #[test]
    fn moves_give_a_hidden_line_when_the_file_restarts_after_resuming_past_its_end() {
        let mut app = episode_with(opening_chapters());
        app.playback.as_mut().unwrap().resumed_from = Some(1_440);
        let mut app = at(app, 100.0);

        let commands = app.playback_ended();

        assert_eq!(
            hint_lines(&commands),
            vec![opening_line(HintAction::Hidden, 100.0)]
        );
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(app.skip_hint(), None);
    }

    #[test]
    fn moves_give_a_hidden_line_for_a_hint_that_shows_when_the_session_ends() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        assert_eq!(moved_to(&mut app, 110.0, 2), Vec::new());
        assert_eq!(
            app.handle(Action::Quit),
            vec![
                Command::SaveProgress,
                unwatched_at(110, true),
                Command::Quit
            ]
        );

        assert_eq!(
            app.end_session(),
            vec![opening_line(HintAction::Hidden, 110.0)]
        );
        assert_eq!(app.end_session(), Vec::new(), "once");
    }

    #[test]
    fn moves_give_the_hidden_line_of_a_session_end_at_the_position_the_playback_has() {
        let mut app = at(episode_with(opening_chapters()), 100.0);
        app.set_position(Some(120.0));

        assert_eq!(
            app.end_session(),
            vec![
                Command::SaveProgress,
                unwatched_at(120, true),
                opening_line(HintAction::Hidden, 120.0)
            ]
        );
    }

    #[test]
    fn moves_give_no_hidden_line_when_the_session_ends_with_no_hint_showing() {
        let mut app = at(episode_with(opening_chapters()), 50.0);

        assert_eq!(
            app.end_session(),
            vec![Command::SaveProgress, unwatched_at(50, false)]
        );
    }

    /// A 2:1 picture in a 1280×800 window: 80 px bars above and below.
    fn two_to_one_picture() -> frame::Margins {
        frame::Margins {
            width: 1280,
            height: 800,
            top: 80,
            bottom: 80,
            left: 0,
            right: 0,
        }
    }

    /// An episode in a 1280×800 window, its picture 2:1, so the hint is moved clear of the
    /// picture's bottom edge.
    fn episode_with_a_two_to_one_picture() -> App {
        let mut app = episode_with(opening_chapters());
        app.set_overlay_sizes(frame::tests::sizes_1280_by_800());
        app.set_picture(Some(two_to_one_picture()));
        app
    }

    #[test]
    fn hint_place_is_the_frames_corner_while_no_bottom_panel_shows() {
        let app = episode_with_a_two_to_one_picture();

        assert!(!app.osd_visible());
        assert_eq!(
            app.hint_place(),
            frame::HintPlace {
                right: 1240.0,
                bottom: 788.0
            }
        );
    }

    #[test]
    fn hint_place_lies_above_the_playing_osds_bottom_panel() {
        let app = with_the_playing_osd(episode_with_a_two_to_one_picture());

        assert_eq!(
            app.hint_place(),
            frame::HintPlace {
                right: 1240.0,
                bottom: 541.0
            }
        );
    }

    #[test]
    fn hint_place_lies_above_the_paused_osds_bottom_panel() {
        let mut app = episode_with_a_two_to_one_picture();
        pause(&mut app);

        assert!(app.paused_osd_visible());
        assert_eq!(
            app.hint_place(),
            frame::HintPlace {
                right: 1240.0,
                bottom: 541.0
            }
        );
    }

    #[test]
    fn hint_place_returns_to_the_corner_when_the_playing_osd_hides() {
        let mut app = with_the_playing_osd(episode_with_a_two_to_one_picture());
        let _ = app.handle(Action::Back);

        assert!(!app.osd_visible());
        assert_eq!(app.hint_place().bottom, 788.0);
    }

    #[test]
    fn hint_place_follows_a_new_picture() {
        let mut app = episode_with_a_two_to_one_picture();
        app.set_picture(None);

        assert_eq!(
            app.hint_place(),
            frame::HintPlace {
                right: 1240.0,
                bottom: 760.0
            }
        );
    }

    #[test]
    fn lift_draws_subtitles_above_the_hint_when_the_playing_osd_shows() {
        let mut app = before_the_opening_in_a_window();
        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::SubtitlePosition(69)]
        );

        assert_eq!(
            moved_to(&mut app, 100.0, 2),
            vec![
                Command::SaveProgress,
                Command::SubtitlePosition(61),
                opening_line(HintAction::Shown, 100.0)
            ]
        );
    }

    #[test]
    fn lift_draws_subtitles_above_the_hint_alone_when_the_playing_osd_hides() {
        let mut app = showing_the_opening_under_the_playing_osd();

        assert_eq!(tick_at(&mut app, 6), vec![Command::SubtitlePosition(89)]);
        assert!(!app.osd_visible());
    }

    #[test]
    fn lift_draws_subtitles_above_the_higher_of_the_panel_and_the_hint() {
        let mut app = before_the_opening_in_a_window();
        let _ = app.set_subtitle_lift(50);
        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::SubtitlePosition(50)]
        );

        assert_eq!(
            moved_to(&mut app, 100.0, 2),
            vec![
                Command::SaveProgress,
                opening_line(HintAction::Shown, 100.0)
            ]
        );
    }

    #[test]
    fn lift_follows_the_bottom_panel_alone_while_no_hint_shows() {
        let mut app = before_the_opening_in_a_window();

        assert_eq!(app.skip_hint(), None);
        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::SubtitlePosition(69)]
        );
        assert_eq!(
            tick_at(&mut app, 6),
            vec![Command::SubtitlePosition(USUAL_SUBTITLE_POSITION)]
        );
    }

    #[test]
    fn lift_ignores_the_hint_while_the_window_has_no_height() {
        let mut app = at(episode_with(opening_chapters()), 50.0);
        let _ = app.set_subtitle_lift(69);
        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::SubtitlePosition(69)]
        );

        assert_eq!(
            moved_to(&mut app, 100.0, 2),
            vec![
                Command::SaveProgress,
                opening_line(HintAction::Shown, 100.0)
            ]
        );
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO));
    }

    #[test]
    fn lift_never_exceeds_the_usual_position() {
        let mut app = at(episode_with(opening_chapters()), 50.0);
        app.set_overlay_sizes(frame::Sizes {
            overlay_inset: -100.0,
            picture_inset: -100.0,
            ..frame::tests::sizes_1280_by_800()
        });
        let _ = app.set_subtitle_lift(69);
        let _ = app.handle(Action::Confirm);
        let _ = moved_to(&mut app, 100.0, 2);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO));

        assert_eq!(
            tick_at(&mut app, 6),
            vec![Command::SubtitlePosition(USUAL_SUBTITLE_POSITION)]
        );
    }

    /// An episode in a 1280×800 window, 50 s in and so before its opening, with the bottom
    /// panel's lift at 69.
    fn before_the_opening_in_a_window() -> App {
        let mut app = at(episode_with(opening_chapters()), 50.0);
        app.set_overlay_sizes(frame::tests::sizes_1280_by_800());
        let _ = app.set_subtitle_lift(69);
        app
    }

    /// `before_the_opening_in_a_window`, with the opening's hint shown by the tick at 2 s.
    fn showing_the_opening_in_a_window() -> App {
        let mut app = before_the_opening_in_a_window();
        let _ = moved_to(&mut app, 100.0, 2);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO));
        app
    }

    /// `before_the_opening_in_a_window` with the playing OSD opened by an A at 1 s, and the
    /// opening's hint shown by the tick at 2 s.
    fn showing_the_opening_under_the_playing_osd() -> App {
        let mut app = with_the_playing_osd(before_the_opening_in_a_window());
        let _ = moved_to(&mut app, 100.0, 2);
        assert_eq!(app.skip_hint(), Some(osd::SKIP_INTRO));
        app
    }

    #[test]
    fn subtitles_rise_above_a_hint_at_the_tick_that_shows_it() {
        let mut app = before_the_opening_in_a_window();

        assert_eq!(
            moved_to(&mut app, 89.9, 2),
            vec![Command::SaveProgress],
            "just before"
        );
        assert_eq!(
            moved_to(&mut app, 90.0, 3),
            vec![
                Command::SubtitlePosition(89),
                opening_line(HintAction::Shown, 90.0)
            ],
            "at the start"
        );
    }

    #[test]
    fn subtitles_stay_in_place_while_the_hint_goes_on_showing() {
        let mut app = showing_the_opening_in_a_window();

        assert_eq!(moved_to(&mut app, 110.0, 3), Vec::new());
        assert_eq!(moved_to(&mut app, 166.9, 4), Vec::new());
    }

    #[test]
    fn subtitles_return_to_their_usual_place_at_the_tick_that_ends_the_hint() {
        let mut app = showing_the_opening_in_a_window();

        assert_eq!(
            moved_to(&mut app, 167.0, 3),
            vec![
                Command::SubtitlePosition(USUAL_SUBTITLE_POSITION),
                opening_line(HintAction::Hidden, 167.0)
            ]
        );
    }

    #[test]
    fn subtitles_fall_to_the_bottom_panel_when_the_hint_goes_under_the_playing_osd() {
        let mut app = showing_the_opening_under_the_playing_osd();

        assert_eq!(
            moved_to(&mut app, 167.0, 3),
            vec![
                Command::SubtitlePosition(69),
                opening_line(HintAction::Hidden, 167.0)
            ]
        );
        assert!(app.osd_visible());
    }

    #[test]
    fn subtitles_follow_a_new_picture_under_a_showing_hint() {
        let mut app = showing_the_opening_in_a_window();
        app.set_picture(Some(two_to_one_picture()));

        assert_eq!(tick_at(&mut app, 3), vec![Command::SubtitlePosition(92)]);
        assert_eq!(tick_at(&mut app, 4), Vec::new());
    }

    #[test]
    fn subtitles_return_when_a_press_takes_the_hint_away() {
        let mut app = showing_the_opening_in_a_window();

        assert_eq!(
            app.handle(Action::Confirm),
            vec![
                pressed_opening(100.0),
                seek_to_seconds(170),
                Command::SubtitlePosition(USUAL_SUBTITLE_POSITION),
                opening_line(HintAction::Hidden, 100.0),
            ]
        );
    }

    #[test]
    fn subtitles_return_when_a_dismissal_takes_the_hint_away() {
        let mut app = showing_the_opening_in_a_window();

        assert_eq!(
            app.handle(Action::Back),
            vec![
                opening_line(HintAction::Dismissed, 100.0),
                Command::SubtitlePosition(USUAL_SUBTITLE_POSITION),
                opening_line(HintAction::Hidden, 100.0),
            ]
        );
    }

    #[test]
    fn subtitles_ignore_a_new_panel_lift_while_the_hint_sits_higher() {
        let mut app = showing_the_opening_under_the_playing_osd();

        assert_eq!(app.set_subtitle_lift(70), Vec::new());
        assert_eq!(
            app.set_subtitle_lift(50),
            vec![Command::SubtitlePosition(50)]
        );
    }

    #[test]
    fn subtitles_start_a_playback_at_their_usual_place_after_a_press_of_next_episode() {
        let mut app = at(episode_with(ending_chapters()), 1_350.0);
        app.set_overlay_sizes(frame::tests::sizes_1280_by_800());
        assert!(
            tick_at(&mut app, 2).contains(&Command::SubtitlePosition(89)),
            "the end's hint lifts them"
        );

        let commands = app.handle(Action::Confirm);

        assert!(
            commands.contains(&play_of(SECOND_EPISODE, None)),
            "{commands:?}"
        );
        assert!(
            !commands
                .iter()
                .any(|command| matches!(command, Command::SubtitlePosition(_))),
            "{commands:?}"
        );
    }

    #[test]
    fn subtitles_are_at_their_usual_place_after_the_end_of_a_file_with_a_hint_showing() {
        let mut app = showing_the_opening_in_a_window();

        let _ = app.playback_ended();

        assert_eq!(tick_at(&mut app, 3), Vec::new());
    }

    #[test]
    fn subtitles_are_at_their_usual_place_after_a_failed_playback_with_a_hint_showing() {
        let mut app = showing_the_opening_in_a_window();

        let _ = app.playback_failed("no such codec");

        assert_eq!(tick_at(&mut app, 3), Vec::new());
    }

    #[test]
    fn line_names_are_the_values_of_the_report() {
        let kinds = [
            HintKind::Recap,
            HintKind::Intro,
            HintKind::Credits,
            HintKind::Next,
            HintKind::Leave,
        ];
        let actions = [
            HintAction::Shown,
            HintAction::Hidden,
            HintAction::Pressed,
            HintAction::Dismissed,
        ];

        assert_eq!(
            kinds.map(HintKind::as_str),
            ["recap", "intro", "credits", "next", "leave"]
        );
        assert_eq!(
            actions.map(HintAction::as_str),
            ["shown", "hidden", "pressed", "dismissed"]
        );
    }
}
