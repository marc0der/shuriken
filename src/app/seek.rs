//! The seeks of playback: the steps of Left and Right, and the chapter moves of Up and Down
//! (`specs/027-chapter-seeks.md`, FR-6 to FR-8), and the pill that shows a step or names where a
//! chapter move lands.

use std::time::Duration;

use super::pill::PillKind;
use super::{App, Command, osd};
use crate::segments::chapters::Chapters;

/// The step of Up and Down in a file without chapters.
const CHAPTERLESS_STEP_SECONDS: i32 = 60;

impl App {
    /// Seeks by `seconds` and shows the step pill, and leaves the OSD as it is.
    pub(super) fn seek(&mut self, seconds: i32) -> Vec<Command> {
        self.show_pill(PillKind::Step(seconds));
        vec![Command::Seek(seconds)]
    }

    /// The chapters that Up and Down move between, once the chapter list is read and the
    /// duration is above 0; `None` in a file without chapters.
    pub(super) fn chapters(&self) -> Option<Chapters> {
        let playback = self.playback.as_ref()?;
        let duration = playback
            .duration
            .filter(|duration| duration.is_finite() && *duration > 0.0)?;
        Chapters::of(playback.chapters.as_ref()?, duration)
    }

    /// Up: seeks to the next chapter's start and names it, or in the last chapter names that
    /// chapter and does not seek. Without chapters or a position, seeks
    /// `CHAPTERLESS_STEP_SECONDS` forward.
    pub(super) fn next_chapter(&mut self) -> Vec<Command> {
        let Some((chapters, position)) = self.chapters_and_position() else {
            return self.seek(CHAPTERLESS_STEP_SECONDS);
        };
        let next = chapters.next(position);
        self.show_landing(&chapters, next.or_else(|| chapters.at(position)), position);
        seek_to(next.and_then(|index| chapters.start(index)))
    }

    /// Down: seeks to the start of this chapter or the one before, or to 0:00 before the first,
    /// and names where it lands. Without chapters or a position, seeks
    /// `CHAPTERLESS_STEP_SECONDS` back.
    pub(super) fn previous_chapter(&mut self) -> Vec<Command> {
        let Some((chapters, position)) = self.chapters_and_position() else {
            return self.seek(-CHAPTERLESS_STEP_SECONDS);
        };
        let previous = chapters.previous(position);
        let start = previous
            .and_then(|index| chapters.start(index))
            .unwrap_or(0.0);
        self.show_landing(&chapters, previous.or_else(|| chapters.at(0.0)), start);
        seek_to(Some(start))
    }

    /// Shows the pill that names the chapter at `index`, or, with no chapter there, the time
    /// `seconds` in the scrubber's format.
    fn show_landing(&mut self, chapters: &Chapters, index: Option<usize>, seconds: f64) {
        let duration = self
            .playback
            .as_ref()
            .and_then(|playback| playback.duration);
        let name = index
            .and_then(|index| chapters.name(index))
            .unwrap_or_else(|| osd::scrubber(Some(seconds), duration).position);
        self.show_pill(PillKind::Name(name));
    }

    fn chapters_and_position(&self) -> Option<(Chapters, f64)> {
        let position = self.playback.as_ref()?.position?;
        Some((self.chapters()?, position))
    }
}

/// An absolute seek to `seconds`, or none when there is no such time.
fn seek_to(seconds: Option<f64>) -> Vec<Command> {
    seconds
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
        .map(Command::SeekTo)
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::app::{Action, App, Command};
    use crate::segments::Chapter;
    use crate::test_support::{chapters_of, playing_card};

    /// The four chapters of the spec's acceptance criteria.
    fn four_chapters() -> Vec<Chapter> {
        chapters_of(&[
            ("Prologue", 0.0),
            ("Part A", 90.0),
            ("Part B", 674.0),
            ("Epilogue", 1265.0),
        ])
    }

    /// A file of 24 minutes playing at `position`, with `chapters` read.
    fn playing_at(chapters: Vec<Chapter>, position: f64) -> App {
        let mut app = playing_card(3, 0);
        app.set_chapters(chapters);
        app.set_duration(Some(1440.0));
        app.set_position(Some(position));
        app
    }

    fn seek_to(seconds: u64) -> Vec<Command> {
        vec![Command::SeekTo(Duration::from_secs(seconds))]
    }

    #[test]
    fn up_and_down_move_by_chapter_as_the_acceptance_list_says() {
        let cases = [
            (Action::Up, 30.0, seek_to(90)),
            (Action::Up, 89.5, seek_to(674)),
            (Action::Down, 700.0, seek_to(674)),
            (Action::Down, 676.0, seek_to(90)),
            (Action::Down, 1.0, seek_to(0)),
            (Action::Up, 1300.0, Vec::new()),
        ];

        for (action, position, expected) in cases {
            let mut app = playing_at(four_chapters(), position);

            assert_eq!(app.handle(action), expected, "{action:?} from {position}");
            assert!(!app.osd_visible(), "{action:?} from {position}");
        }
    }

    #[test]
    fn down_before_the_first_chapter_seeks_to_0() {
        let chapters = chapters_of(&[("Part A", 10.0), ("Part B", 700.0), ("Part C", 1300.0)]);
        let mut app = playing_at(chapters, 5.0);

        assert_eq!(app.handle(Action::Down), seek_to(0));
    }

    #[test]
    fn down_to_a_chapter_start_below_0_does_not_seek() {
        let chapters = chapters_of(&[("Part A", -5.0), ("Part B", 600.0), ("Part C", 1200.0)]);
        let mut app = playing_at(chapters, 300.0);

        assert_eq!(app.handle(Action::Down), Vec::new());
    }

    #[test]
    fn up_and_down_seek_60_s_with_one_chapter_or_none() {
        for chapters in [chapters_of(&[("Film", 0.0)]), Vec::new()] {
            let mut app = playing_at(chapters.clone(), 300.0);

            assert_eq!(app.handle(Action::Up), [Command::Seek(60)], "{chapters:?}");
            assert_eq!(
                app.handle(Action::Down),
                [Command::Seek(-60)],
                "{chapters:?}"
            );
        }
    }

    #[test]
    fn up_and_down_seek_60_s_until_the_chapter_list_is_read() {
        let mut app = playing_card(3, 0);
        app.set_duration(Some(1440.0));
        app.set_position(Some(300.0));

        assert_eq!(app.handle(Action::Up), [Command::Seek(60)]);
        assert_eq!(app.handle(Action::Down), [Command::Seek(-60)]);
    }

    #[test]
    fn up_and_down_seek_60_s_without_a_duration_above_0() {
        for duration in [None, Some(0.0), Some(f64::NAN), Some(f64::INFINITY)] {
            let mut app = playing_at(four_chapters(), 300.0);
            app.set_duration(duration);

            assert_eq!(app.handle(Action::Up), [Command::Seek(60)], "{duration:?}");
            assert_eq!(
                app.handle(Action::Down),
                [Command::Seek(-60)],
                "{duration:?}"
            );
        }
    }

    #[test]
    fn up_and_down_seek_60_s_without_a_position() {
        let mut app = playing_at(four_chapters(), 300.0);
        app.set_position(None);

        assert_eq!(app.handle(Action::Up), [Command::Seek(60)]);
        assert_eq!(app.handle(Action::Down), [Command::Seek(-60)]);
    }

    #[test]
    fn up_and_down_move_by_chapter_while_paused() {
        let mut app = playing_at(four_chapters(), 30.0);
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        assert!(app.paused());

        assert_eq!(app.handle(Action::Up), seek_to(90));
        assert_eq!(app.handle(Action::Down), seek_to(0));
    }

    fn pill_text(app: &App) -> Option<String> {
        app.seek_pill().map(|pill| pill.text)
    }

    #[test]
    fn the_name_pill_names_the_chapter_each_move_lands_on() {
        let cases = [
            (Action::Up, 30.0, "Part A"),
            (Action::Up, 89.5, "Part B"),
            (Action::Down, 700.0, "Part B"),
            (Action::Down, 676.0, "Part A"),
            (Action::Down, 1.0, "Prologue"),
        ];

        for (action, position, name) in cases {
            let mut app = playing_at(four_chapters(), position);
            let _ = app.handle(action);

            assert_eq!(
                pill_text(&app).as_deref(),
                Some(name),
                "{action:?} from {position}"
            );
        }
    }

    #[test]
    fn the_name_pill_counts_a_chapter_whose_title_has_no_letter() {
        let chapters = chapters_of(&[("Opening", 0.0), ("01", 300.0), ("", 600.0)]);
        let mut app = playing_at(chapters, 30.0);

        let _ = app.handle(Action::Up);
        assert_eq!(pill_text(&app).as_deref(), Some("Chapter 2"));

        app.set_position(Some(300.0));
        let _ = app.handle(Action::Up);
        assert_eq!(pill_text(&app).as_deref(), Some("Chapter 3"));
    }

    #[test]
    fn the_name_pill_reads_the_time_0_for_down_before_the_first_chapter() {
        let chapters = chapters_of(&[("Part A", 10.0), ("Part B", 700.0), ("Part C", 1300.0)]);
        let mut app = playing_at(chapters, 5.0);

        assert_eq!(app.handle(Action::Down), seek_to(0));
        assert_eq!(pill_text(&app).as_deref(), Some("0:00"));
    }

    #[test]
    fn the_name_pill_reads_the_time_0_with_hours_in_a_file_of_an_hour() {
        let chapters = chapters_of(&[
            ("Part A", 10.0),
            ("Part B", 900.0),
            ("Part C", 1800.0),
            ("Part D", 2700.0),
        ]);
        let mut app = playing_at(chapters, 5.0);
        app.set_duration(Some(3600.0));

        assert_eq!(app.handle(Action::Down), seek_to(0));
        assert_eq!(pill_text(&app).as_deref(), Some("0:00:00"));
    }

    #[test]
    fn the_name_pill_names_the_last_chapter_when_up_does_not_seek() {
        let mut app = playing_at(four_chapters(), 1300.0);

        assert_eq!(app.handle(Action::Up), Vec::new());
        assert_eq!(pill_text(&app).as_deref(), Some("Epilogue"));
    }

    #[test]
    fn the_name_pill_keeps_its_name_while_the_seek_lands_and_shows_no_position() {
        let mut app = playing_at(four_chapters(), 30.0);
        let _ = app.handle(Action::Up);

        for position in [31.0, 90.0, 95.0] {
            app.set_position(Some(position));
            let pill = app.seek_pill().expect("a name pill");
            assert_eq!(pill.text, "Part A", "at {position}");
            assert_eq!(pill.room, "", "at {position}");
        }
        assert!(!app.shows_position());
    }

    #[test]
    fn a_volume_press_replaces_the_name_pill_and_it_goes_after_its_time() {
        let mut app = playing_at(four_chapters(), 30.0);
        let _ = app.handle(Action::Up);
        let _ = app.handle(Action::VolumeUp);
        assert_eq!(app.seek_pill(), None);

        let _ = app.tick(Duration::from_secs(1));
        let _ = app.handle(Action::Down);
        assert_eq!(pill_text(&app).as_deref(), Some("Prologue"));
        assert_eq!(app.volume_pill(), None);
        let _ = app.tick(Duration::from_millis(2_500));
        assert_eq!(app.seek_pill(), None);
    }
}
