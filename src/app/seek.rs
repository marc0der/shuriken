//! The seeks of playback: the steps of Left and Right, and the chapter moves of Up and Down
//! (`specs/027-chapter-seeks.md`, FR-6 to FR-8), the pill that shows a step or names where a
//! chapter move lands, and the `chapter` report line of each chapter move (FR-18).

mod replay;
mod under_way;

use std::time::Duration;

use super::pill::PillKind;
use super::{App, Command, osd};
use crate::diag::yes_no;
use crate::segments::chapters::Chapters;
use crate::shows::ReportLine;

pub(super) use replay::{PlayedTracks, ReplayEnd};
pub(super) use under_way::SeeksUnderWay;

/// The step of Left and Right.
const SEEK_STEP_SECONDS: i32 = 10;
/// The step of Up and Down in a file without chapters.
const CHAPTERLESS_STEP_SECONDS: i32 = 60;
/// The `index` and `title` of a `chapter` line at 0:00 before the first chapter.
const NO_CHAPTER: &str = "none";
/// The keys of a `chapter` line that name a chapter, so always in double quotes
/// (`specs/027-chapter-seeks.md`, FR-18).
const QUOTED_TITLE: &[&str] = &["title"];

/// One Up or Down in a file with chapters.
#[derive(Debug)]
struct ChapterMove {
    /// `next` for Up, `previous` for Down.
    direction: &'static str,
    /// The chapter the pill names.
    landing: Option<usize>,
    from: f64,
    /// The time the move would seek to; `None` for an Up in the last chapter.
    target: Option<f64>,
}

impl App {
    /// Seeks by `seconds` and shows the step pill, and leaves the OSD as it is.
    fn seek(&mut self, seconds: i32) -> Vec<Command> {
        if let Some(from) = self.counted_position() {
            self.ask_seek(from + f64::from(seconds));
        }
        self.show_pill(PillKind::Step(seconds));
        vec![Command::Seek(seconds)]
    }

    /// The position a seek counts from: where the last seek under way lands, or else the latest
    /// position mpv reported (`specs/027-chapter-seeks.md`, FR-6, FR-20).
    pub(super) fn counted_position(&self) -> Option<f64> {
        let playback = self.playback.as_ref()?;
        playback.seeks.landing().or(playback.position)
    }

    /// Adds a seek under way from the counted position to `landing` seconds, at least 0:00.
    ///
    /// Adds none while the counted position is unknown.
    pub(super) fn ask_seek(&mut self, landing: f64) {
        let now = self.now;
        let Some(from) = self.counted_position() else {
            return;
        };
        if let Some(playback) = &mut self.playback {
            playback.seeks.ask(from, landing.max(0.0), now);
        }
    }

    /// Left: starts a replay when one may start, then seeks 10 s back.
    pub(super) fn seek_back(&mut self) -> Vec<Command> {
        let mut commands = self.start_replay();
        commands.extend(self.seek(-SEEK_STEP_SECONDS));
        commands
    }

    /// Right: ends a replay that is on, wherever the seek lands, then seeks 10 s forward
    /// (`specs/027-chapter-seeks.md`, FR-23).
    pub(super) fn seek_forward(&mut self) -> Vec<Command> {
        let mut commands = self.end_replay(ReplayEnd::Seek);
        commands.extend(self.seek(SEEK_STEP_SECONDS));
        commands
    }

    /// The chapters that Up and Down move between, once the chapter list is read and the
    /// duration is above 0; `None` in a file without chapters.
    fn chapters(&self) -> Option<Chapters> {
        let playback = self.playback.as_ref()?;
        let duration = playback
            .duration
            .filter(|duration| duration.is_finite() && *duration > 0.0)?;
        Chapters::of(playback.chapters.as_ref()?, duration)
    }

    /// Whether Up and Down move by chapter rather than by `CHAPTERLESS_STEP_SECONDS`.
    pub(super) fn has_chapters(&self) -> bool {
        self.chapters().is_some()
    }

    /// Up: ends a replay that is on, then seeks to the next chapter's start and names it, or in
    /// the last chapter names that chapter and does not seek.
    ///
    /// Without chapters or a position, seeks `CHAPTERLESS_STEP_SECONDS` forward.
    pub(super) fn next_chapter(&mut self) -> Vec<Command> {
        let mut commands = self.end_replay(ReplayEnd::Chapter);
        let Some((chapters, position)) = self.chapters_and_position() else {
            commands.extend(self.seek(CHAPTERLESS_STEP_SECONDS));
            return commands;
        };
        let next = chapters.next(position);
        let landing = next.or_else(|| chapters.at(position));
        self.show_landing(&chapters, landing, position);
        commands.extend(self.chapter_move(
            &chapters,
            &ChapterMove {
                direction: "next",
                landing,
                from: position,
                target: next.and_then(|index| chapters.start(index)),
            },
        ));
        commands
    }

    /// Down: ends a replay that is on, then seeks to the start of this chapter or the one before,
    /// or to 0:00 before the first, and names where it lands.
    ///
    /// Without chapters or a position, seeks `CHAPTERLESS_STEP_SECONDS` back.
    pub(super) fn previous_chapter(&mut self) -> Vec<Command> {
        let mut commands = self.end_replay(ReplayEnd::Chapter);
        let Some((chapters, position)) = self.chapters_and_position() else {
            commands.extend(self.seek(-CHAPTERLESS_STEP_SECONDS));
            return commands;
        };
        let previous = chapters.previous(position);
        let start = previous
            .and_then(|index| chapters.start(index))
            .unwrap_or(0.0);
        let landing = previous.or_else(|| chapters.at(0.0));
        self.show_landing(&chapters, landing, start);
        commands.extend(self.chapter_move(
            &chapters,
            &ChapterMove {
                direction: "previous",
                landing,
                from: position,
                target: Some(start),
            },
        ));
        commands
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
        let position = self.counted_position()?;
        Some((self.chapters()?, position))
    }

    /// The seek of `chapter_move`, if any, which becomes a seek under way, then its `chapter`
    /// line.
    fn chapter_move(&mut self, chapters: &Chapters, chapter_move: &ChapterMove) -> Vec<Command> {
        let mut commands = seek_to(chapter_move.target);
        for command in &commands {
            if let Command::SeekTo(target) = command {
                self.ask_seek(target.as_secs_f64());
            }
        }
        let moved = !commands.is_empty();
        commands.push(Command::Report(chapter_line(chapters, chapter_move, moved)));
        commands
    }
}

/// The `chapter` line of `chapter_move` (`specs/027-chapter-seeks.md`, FR-18): `to` equals
/// `from` when the move does not seek.
fn chapter_line(chapters: &Chapters, chapter_move: &ChapterMove, moved: bool) -> ReportLine {
    let to = chapter_move
        .target
        .filter(|_| moved)
        .unwrap_or(chapter_move.from);
    let (index, title, quoted) = chapter_move
        .landing
        .and_then(|index| Some(((index + 1).to_string(), chapters.name(index)?, QUOTED_TITLE)))
        .unwrap_or_else(|| (NO_CHAPTER.to_owned(), NO_CHAPTER.to_owned(), &[]));
    ReportLine {
        label: "chapter",
        fields: vec![
            ("direction", chapter_move.direction.to_owned()),
            ("moved", yes_no(moved).to_owned()),
            ("index", index),
            ("title", title),
            ("from", format!("{:.2}", chapter_move.from)),
            ("to", format!("{to:.2}")),
        ],
        quoted,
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

    use crate::app::browse::Hint;
    use crate::app::{Action, App, Command, osd};
    use crate::segments::Chapter;
    use crate::shows::ReportLine;
    use crate::test_support::{chapters_of, playing_card, report_lines};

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

    /// The commands of pressing `action`, without its report lines.
    fn seeks_of(app: &mut App, action: Action) -> Vec<Command> {
        app.handle(action)
            .into_iter()
            .filter(|command| !matches!(command, Command::Report(_)))
            .collect()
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

            assert_eq!(
                seeks_of(&mut app, action),
                expected,
                "{action:?} from {position}"
            );
            assert!(!app.osd_visible(), "{action:?} from {position}");
        }
    }

    #[test]
    fn a_second_down_counts_from_the_landing_of_the_first() {
        let mut app = playing_at(four_chapters(), 700.0);

        assert_eq!(seeks_of(&mut app, Action::Down), seek_to(674));
        assert_eq!(seeks_of(&mut app, Action::Down), seek_to(90));
    }

    #[test]
    fn up_counts_from_the_landing_of_a_right() {
        let mut app = playing_at(four_chapters(), 80.0);

        assert_eq!(app.handle(Action::Right), [Command::Seek(10)]);
        assert_eq!(seeks_of(&mut app, Action::Up), seek_to(674));
    }

    #[test]
    fn a_position_near_the_landing_lands_the_seek_and_counts_from_there() {
        let mut app = playing_at(four_chapters(), 30.0);
        assert_eq!(seeks_of(&mut app, Action::Up), seek_to(90));

        app.set_position(Some(95.0));

        assert_eq!(seeks_of(&mut app, Action::Down), seek_to(90));
    }

    #[test]
    fn a_seek_counts_as_landed_2_s_after_its_press() {
        let mut app = playing_at(four_chapters(), 700.0);
        let _ = app.tick(Duration::from_secs(1));
        assert_eq!(seeks_of(&mut app, Action::Down), seek_to(674));

        let _ = app.tick(Duration::from_secs(3));

        assert_eq!(seeks_of(&mut app, Action::Down), seek_to(674));
    }

    #[test]
    fn a_left_past_0_counts_from_0() {
        let mut app = playing_at(four_chapters(), 5.0);
        let mut commands = app.handle(Action::Left);

        commands.extend(app.handle(Action::Up));

        assert_eq!(
            report_lines("chapter", commands),
            ["chapter: direction=next moved=yes index=2 title=\"Part A\" from=0.00 to=90.00"]
        );
    }

    #[test]
    fn down_before_the_first_chapter_seeks_to_0() {
        let chapters = chapters_of(&[("Part A", 10.0), ("Part B", 700.0), ("Part C", 1300.0)]);
        let mut app = playing_at(chapters, 5.0);

        assert_eq!(seeks_of(&mut app, Action::Down), seek_to(0));
    }

    #[test]
    fn down_to_a_chapter_start_below_0_does_not_seek() {
        let chapters = chapters_of(&[("Part A", -5.0), ("Part B", 600.0), ("Part C", 1200.0)]);
        let mut app = playing_at(chapters, 300.0);

        assert_eq!(seeks_of(&mut app, Action::Down), Vec::new());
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

        assert_eq!(seeks_of(&mut app, Action::Up), seek_to(90));
        assert_eq!(seeks_of(&mut app, Action::Down), seek_to(0));
    }

    /// `row` with its `▲ ▼` hint reading `Chapter`.
    fn labelled_chapter(row: &[Hint]) -> Vec<Hint> {
        row.iter()
            .map(|&hint| {
                if hint.glyph == "▲ ▼" {
                    Hint {
                        label: "Chapter",
                        ..hint
                    }
                } else {
                    hint
                }
            })
            .collect()
    }

    fn up_down_label(app: &App) -> Option<&'static str> {
        app.osd_hints()
            .into_iter()
            .find(|hint| hint.glyph == "▲ ▼")
            .map(|hint| hint.label)
    }

    #[test]
    fn has_chapters_labels_the_up_down_hint_chapter_playing_and_paused() {
        let mut app = playing_at(four_chapters(), 300.0);
        assert!(app.has_chapters());

        let _ = app.handle(Action::Confirm);
        assert!(app.osd_visible() && !app.paused());
        assert_eq!(app.osd_hints(), labelled_chapter(osd::PLAYING_HINTS));
        let _ = app.handle(Action::ToggleInfo);
        assert_eq!(
            app.osd_hints(),
            labelled_chapter(osd::PLAYING_HINTS_WITH_INFO)
        );

        let _ = app.handle(Action::Confirm);
        assert!(app.paused());
        assert_eq!(
            app.osd_hints(),
            labelled_chapter(osd::PAUSED_HINTS_WITH_INFO)
        );
        let _ = app.handle(Action::ToggleInfo);
        assert_eq!(app.osd_hints(), labelled_chapter(osd::PAUSED_HINTS));
    }

    #[test]
    fn has_chapters_is_false_without_chapters_and_the_hint_reads_60_s() {
        for chapters in [chapters_of(&[("Film", 0.0)]), Vec::new()] {
            let mut app = playing_at(chapters.clone(), 300.0);
            assert!(!app.has_chapters(), "{chapters:?}");

            let _ = app.handle(Action::Confirm);
            assert_eq!(app.osd_hints(), osd::PLAYING_HINTS, "{chapters:?}");
            let _ = app.handle(Action::Confirm);
            assert!(app.paused());
            assert_eq!(app.osd_hints(), osd::PAUSED_HINTS, "{chapters:?}");
        }
    }

    #[test]
    fn has_chapters_turns_the_hint_to_chapter_once_the_list_is_read() {
        let mut app = playing_card(3, 0);
        app.set_duration(Some(1440.0));
        app.set_position(Some(300.0));
        let _ = app.handle(Action::Confirm);
        assert!(!app.has_chapters());
        assert_eq!(up_down_label(&app), Some("60 s"));

        app.set_chapters(four_chapters());

        assert!(app.has_chapters());
        assert_eq!(up_down_label(&app), Some("Chapter"));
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

        assert_eq!(seeks_of(&mut app, Action::Down), seek_to(0));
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

        assert_eq!(seeks_of(&mut app, Action::Down), seek_to(0));
        assert_eq!(pill_text(&app).as_deref(), Some("0:00:00"));
    }

    #[test]
    fn the_name_pill_names_the_last_chapter_when_up_does_not_seek() {
        let mut app = playing_at(four_chapters(), 1300.0);

        assert_eq!(seeks_of(&mut app, Action::Up), Vec::new());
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

    fn chapter_line(fields: [(&'static str, &str); 6], quoted: &'static [&'static str]) -> Command {
        Command::Report(ReportLine {
            label: "chapter",
            fields: fields
                .into_iter()
                .map(|(key, value)| (key, value.to_owned()))
                .collect(),
            quoted,
        })
    }

    #[test]
    fn a_chapter_line_follows_each_seek_with_every_key_in_order() {
        let cases = [
            (
                Action::Up,
                30.0,
                [
                    ("direction", "next"),
                    ("moved", "yes"),
                    ("index", "2"),
                    ("title", "Part A"),
                    ("from", "30.00"),
                    ("to", "90.00"),
                ],
                90,
            ),
            (
                Action::Down,
                1300.25,
                [
                    ("direction", "previous"),
                    ("moved", "yes"),
                    ("index", "4"),
                    ("title", "Epilogue"),
                    ("from", "1300.25"),
                    ("to", "1265.00"),
                ],
                1265,
            ),
            (
                Action::Down,
                1.0,
                [
                    ("direction", "previous"),
                    ("moved", "yes"),
                    ("index", "1"),
                    ("title", "Prologue"),
                    ("from", "1.00"),
                    ("to", "0.00"),
                ],
                0,
            ),
        ];

        for (action, position, fields, target) in cases {
            let mut app = playing_at(four_chapters(), position);

            let mut expected = seek_to(target);
            expected.push(chapter_line(fields, &["title"]));
            assert_eq!(app.handle(action), expected, "{action:?} from {position}");
        }
    }

    #[test]
    fn the_chapter_line_of_an_up_that_does_not_seek_moves_nowhere() {
        let mut app = playing_at(four_chapters(), 1300.0);

        assert_eq!(
            app.handle(Action::Up),
            [chapter_line(
                [
                    ("direction", "next"),
                    ("moved", "no"),
                    ("index", "4"),
                    ("title", "Epilogue"),
                    ("from", "1300.00"),
                    ("to", "1300.00"),
                ],
                &["title"]
            )]
        );
    }

    #[test]
    fn the_chapter_line_of_down_to_0_before_the_first_chapter_names_none() {
        let chapters = chapters_of(&[("Part A", 10.0), ("Part B", 700.0), ("Part C", 1300.0)]);
        let mut app = playing_at(chapters, 5.0);

        let mut expected = seek_to(0);
        expected.push(chapter_line(
            [
                ("direction", "previous"),
                ("moved", "yes"),
                ("index", "none"),
                ("title", "none"),
                ("from", "5.00"),
                ("to", "0.00"),
            ],
            &[],
        ));
        assert_eq!(app.handle(Action::Down), expected);
    }

    #[test]
    fn the_chapter_line_of_a_down_that_cannot_seek_moves_nowhere() {
        let chapters = chapters_of(&[("Part A", -5.0), ("Part B", 600.0), ("Part C", 1200.0)]);
        let mut app = playing_at(chapters, 300.0);

        assert_eq!(
            app.handle(Action::Down),
            [chapter_line(
                [
                    ("direction", "previous"),
                    ("moved", "no"),
                    ("index", "1"),
                    ("title", "Part A"),
                    ("from", "300.00"),
                    ("to", "300.00"),
                ],
                &["title"]
            )]
        );
    }

    #[test]
    fn the_chapter_line_quotes_a_title_without_a_space_and_counts_a_title_without_a_letter() {
        let chapters = chapters_of(&[
            ("none", 0.0),
            ("01", 300.0),
            ("A\tB", 600.0),
            ("Part D", 900.0),
        ]);
        let titles = [
            (30.0, "1 title=\"none\" "),
            (330.0, "2 title=\"Chapter 2\" "),
            (630.0, "3 title=\"A B\" "),
        ];

        for (position, title) in titles {
            let mut app = playing_at(chapters.clone(), position);

            let lines = report_lines("chapter", app.handle(Action::Down));

            assert_eq!(lines.len(), 1, "from {position}");
            assert!(lines[0].contains(&format!("index={title}")), "{lines:?}");
        }
    }

    #[test]
    fn the_chapter_line_writes_a_double_quote_in_a_title_as_an_apostrophe() {
        let chapters = chapters_of(&[
            ("Prologue", 0.0),
            ("Say \"hi\"", 300.0),
            ("Part C", 600.0),
            ("Part D", 900.0),
        ]);
        let mut app = playing_at(chapters, 330.0);

        let lines = report_lines("chapter", app.handle(Action::Down));

        assert_eq!(
            lines,
            [
                "chapter: direction=previous moved=yes index=2 title=\"Say 'hi'\" from=330.00 \
                 to=300.00"
            ]
        );
    }

    #[test]
    fn the_chapter_line_reads_each_title_in_double_quotes_in_the_report() {
        let mut commands = Vec::new();
        for (action, position) in [(Action::Up, 30.0), (Action::Down, 1300.0)] {
            let mut app = playing_at(four_chapters(), position);
            commands.extend(app.handle(action));
        }

        let chapter_lines = report_lines("chapter", commands);

        assert_eq!(
            chapter_lines,
            [
                "chapter: direction=next moved=yes index=2 title=\"Part A\" from=30.00 to=90.00",
                "chapter: direction=previous moved=yes index=4 title=\"Epilogue\" from=1300.00 \
                 to=1265.00",
            ]
        );
    }
}
