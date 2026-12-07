//! Application state and the handling of every input action.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::library::Video;

/// What the user asked for, independent of the gamepad, keyboard or touch that asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    MoveUp,
    MoveDown,
    PageUp,
    PageDown,
    Confirm,
    ToggleInfo,
    Snapshot,
    Back,
    Quit,
    /// A tap on a list row, counted from the first visible row.
    TapRow(usize),
    /// A drag of the list by whole rows.
    Scroll(i32),
    DragEnded,
    /// A tap on the video, at its time since the process started.
    TapVideo(Duration),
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
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::Confirm => "Confirm",
            Self::ToggleInfo => "ToggleInfo",
            Self::Snapshot => "Snapshot",
            Self::Back => "Back",
            Self::Quit => "Quit",
            Self::TapRow(_) => "TapRow",
            Self::Scroll(_) => "Scroll",
            Self::DragEnded => "DragEnded",
            Self::TapVideo(_) => "TapVideo",
        }
    }
}

/// A side effect for the shell to carry out after `App::handle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Play(PathBuf),
    Pause(bool),
    /// A relative seek in seconds, negative to go back.
    Seek(i32),
    Stop,
    Snapshot,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Browse,
    Playing,
}

/// The single owner of application state.
#[derive(Debug)]
pub struct App {
    folder: PathBuf,
    /// `None` until the background scan hands over its result.
    videos: Option<Vec<Video>>,
    focus: Option<usize>,
    screen: Screen,
}

impl App {
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_path_buf(),
            videos: None,
            focus: None,
            screen: Screen::Browse,
        }
    }

    pub fn finish_scan(&mut self, videos: Vec<Video>) {
        self.focus = if videos.is_empty() { None } else { Some(0) };
        self.videos = Some(videos);
    }

    #[must_use]
    pub fn focus(&self) -> Option<usize> {
        self.focus
    }

    #[must_use]
    pub fn screen(&self) -> Screen {
        self.screen
    }

    #[must_use]
    pub fn handle(&mut self, _action: Action) -> Vec<Command> {
        Vec::new()
    }

    /// The text shown in place of the list, if any.
    #[must_use]
    pub fn message(&self) -> Option<String> {
        match &self.videos {
            None => Some(format!("Scanning {}…", self.folder.display())),
            Some(videos) if videos.is_empty() => {
                Some(format!("No videos were found in {}", self.folder.display()))
            }
            Some(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video(name: &str) -> Video {
        Video::new(Path::new("/media"), Path::new("/media").join(name), 0)
    }

    #[test]
    fn scanning_shows_message_without_focus() {
        let app = App::new(Path::new("/media"));

        assert_eq!(app.message().as_deref(), Some("Scanning /media…"));
        assert_eq!(app.focus(), None);
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn finish_scan_focuses_first_row() {
        let mut app = App::new(Path::new("/media"));

        app.finish_scan(vec![video("A.mkv"), video("B.mkv")]);

        assert_eq!(app.focus(), Some(0));
        assert_eq!(app.message(), None);
    }

    #[test]
    fn empty_scan_shows_no_videos_message() {
        let mut app = App::new(Path::new("/media"));

        app.finish_scan(Vec::new());

        assert_eq!(
            app.message().as_deref(),
            Some("No videos were found in /media"),
        );
        assert_eq!(app.focus(), None);
    }

    #[test]
    fn action_name_is_the_variant_name() {
        let actions = [
            Action::Up,
            Action::Down,
            Action::Left,
            Action::Right,
            Action::MoveUp,
            Action::MoveDown,
            Action::PageUp,
            Action::PageDown,
            Action::Confirm,
            Action::ToggleInfo,
            Action::Snapshot,
            Action::Back,
            Action::Quit,
            Action::TapRow(3),
            Action::Scroll(-2),
            Action::DragEnded,
            Action::TapVideo(Duration::from_millis(5)),
        ];

        for action in actions {
            let debug = format!("{action:?}");
            let variant = debug.split('(').next().unwrap();
            assert_eq!(action.name(), variant);
        }
    }
}
