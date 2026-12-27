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
mod tests;
