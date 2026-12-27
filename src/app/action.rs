//! The actions that input becomes and the commands that handling them returns.

use std::path::PathBuf;
use std::time::Duration;

use super::HintLine;
use crate::progress::{Mark, Stopped};
use crate::segments::Summary;
use crate::shows::ReportLine;

/// What the user asked for, independent of the gamepad, keyboard or touch that asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    PageUp,
    PageDown,
    Confirm,
    ToggleInfo,
    Snapshot,
    /// Marks the focused card's episode, or the focused film tile's film, watched, or new again
    /// when it is watched.
    ToggleWatched,
    Back,
    Quit,
    /// A tap on a tile of the home screen, by its row of `HomeView::rows` and its place among that
    /// row's `tiles`.
    TapHomeTile(usize, usize),
    /// A touch held on a tile of the home screen, by its row of `HomeView::rows` and its place
    /// among that row's `tiles`.
    LongPressTile(usize, usize),
    /// A tap on a season pill, by its index into `Series::seasons`.
    TapSeason(usize),
    /// A tap on a card, by its row from the first visible row and its column.
    TapCard(usize, usize),
    /// A touch held on a card, by its row from the first visible row and its column.
    LongPressCard(usize, usize),
    TapSeriesName,
    /// A drag of a row of the home screen by whole tiles, positive towards later tiles, by its row
    /// of `HomeView::rows`.
    ScrollRow(usize, i32),
    /// The end of a drag of a row of the home screen, by its row of `HomeView::rows`.
    RowDragEnded(usize),
    /// A drag of the home screen's page by whole lines, positive towards later lines.
    ScrollPage(i32),
    /// The end of a drag of the home screen's page.
    PageDragEnded,
    /// A drag of the grid by whole card rows, positive towards later rows.
    ScrollGrid(i32),
    GridDragEnded,
    /// A tap on the video, at its time since the process started.
    TapVideo(Duration),
    /// A tap on the paused glyph, at its time since the process started.
    TapPausedGlyph(Duration),
    /// A tap on the skip hint, at its time since the process started.
    TapSkipHint(Duration),
    TapBottomPanel,
    /// A tap on the quit dialog's Cancel button, or beside its panel.
    TapCancelQuit,
    /// A tap on the quit dialog's Quit button.
    TapQuit,
    VolumeDown,
    VolumeUp,
}

impl Action {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "Up",
            Self::Down => "Down",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::MoveUp => "MoveUp",
            Self::MoveDown => "MoveDown",
            Self::MoveLeft => "MoveLeft",
            Self::MoveRight => "MoveRight",
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::Confirm => "Confirm",
            Self::ToggleInfo => "ToggleInfo",
            Self::Snapshot => "Snapshot",
            Self::ToggleWatched => "ToggleWatched",
            Self::Back => "Back",
            Self::Quit => "Quit",
            Self::TapHomeTile(..) => "TapHomeTile",
            Self::LongPressTile(..) => "LongPressTile",
            Self::TapSeason(_) => "TapSeason",
            Self::TapCard(..) => "TapCard",
            Self::LongPressCard(..) => "LongPressCard",
            Self::TapSeriesName => "TapSeriesName",
            Self::ScrollRow(..) => "ScrollRow",
            Self::RowDragEnded(_) => "RowDragEnded",
            Self::ScrollPage(_) => "ScrollPage",
            Self::PageDragEnded => "PageDragEnded",
            Self::ScrollGrid(_) => "ScrollGrid",
            Self::GridDragEnded => "GridDragEnded",
            Self::TapVideo(_) => "TapVideo",
            Self::TapPausedGlyph(_) => "TapPausedGlyph",
            Self::TapSkipHint(_) => "TapSkipHint",
            Self::TapBottomPanel => "TapBottomPanel",
            Self::TapCancelQuit => "TapCancelQuit",
            Self::TapQuit => "TapQuit",
            Self::VolumeDown => "VolumeDown",
            Self::VolumeUp => "VolumeUp",
        }
    }
}

/// A side effect for the shell to carry out after `App::handle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Plays the file from the given second, or from its start when `None`.
    Play(PathBuf, Option<u32>),
    Pause(bool),
    /// A relative seek in seconds, negative to go back.
    Seek(i32),
    /// An absolute seek to this time from the start of the file.
    SeekTo(Duration),
    Stop,
    /// Places the subtitles mpv draws at the bottom of the picture at this `sub-pos`.
    SubtitlePosition(u32),
    /// Shows mpv's subtitle track of this number, or no subtitles when `None`.
    Subtitles(Option<i64>),
    /// Sets the player's volume to this level, in percent.
    Volume(u32),
    Snapshot,
    /// The progress store changed: write `App::progress_snapshot` to disk.
    SaveProgress,
    /// An episode stopped and its stop was recorded: the shell writes its `progress` line.
    ProgressStopped(Stopped),
    /// An episode was marked by hand and saved: the shell writes its `progress` line.
    ProgressMarked(Mark),
    /// The played file's segments were worked out: the shell writes its `segments` line.
    SegmentsFound(Summary),
    /// A moment of a skip hint for the report: the shell writes its `hint` line.
    Hint(HintLine),
    /// The edge of the skip hint moved a physical pixel or more: the shell syncs the UI
    /// (`specs/022-skip-countdown.md`, FR-6).
    HintEdge,
    /// A line for the session report: the shell writes it as it is.
    Report(ReportLine),
    /// The pill's time ended and it hid: the shell syncs the UI.
    PillGone,
    Quit,
}

impl Command {
    /// Whether the command changes an overlay that the shell syncs to the UI at once after a
    /// tick: a skip hint, its edge, the pill, or the track that the subtitle chip names.
    #[must_use]
    pub fn changes_overlays(&self) -> bool {
        matches!(
            self,
            Self::Hint(_) | Self::HintEdge | Self::PillGone | Self::Subtitles(_)
        )
    }
}
