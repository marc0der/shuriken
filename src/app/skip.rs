//! Skip hints in the application state: the segments of the played file
//! (`specs/019-skip-hints.md`).

use super::next_up::{self, NextUp};
use super::{App, Command};
use crate::segments::{self, File};

impl App {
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
        let at = self.playing_episode()?;
        let series = self.shows.as_ref()?.series.get(at.series)?;
        let after = NextUp {
            season: at.season,
            episode: at.episode,
        };
        let file = File {
            duration,
            movies: series.movies,
            has_next: next_up::episode_after(series, after).is_some(),
        };
        let found = segments::find(chapters, file);
        let summary = found.summary();
        self.playback.as_mut()?.segments = Some(found);
        Some(Command::SegmentsFound(summary))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use super::*;
    use crate::app::Action;
    use crate::app::tests::{browsing, playing_card, video};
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
}
