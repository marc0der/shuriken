//! Application state and the handling of every input action.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::library::{Video, format_size};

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

/// One list row as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub folder: String,
    pub size: String,
    pub focused: bool,
}

/// The single owner of application state.
#[derive(Debug)]
pub struct App {
    folder: PathBuf,
    /// `None` until the background scan hands over its result.
    videos: Option<Vec<Video>>,
    focus: Option<usize>,
    /// The index of the first visible row.
    top: usize,
    /// The number of fully visible rows.
    page_rows: usize,
    screen: Screen,
}

impl App {
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_path_buf(),
            videos: None,
            focus: None,
            top: 0,
            page_rows: 1,
            screen: Screen::Browse,
        }
    }

    pub fn finish_scan(&mut self, videos: Vec<Video>) {
        self.focus = if videos.is_empty() { None } else { Some(0) };
        self.top = 0;
        self.videos = Some(videos);
    }

    pub fn set_page_rows(&mut self, page_rows: usize) {
        self.page_rows = page_rows.max(1);
        self.scroll_focus_into_view();
    }

    #[must_use]
    pub fn focus(&self) -> Option<usize> {
        self.focus
    }

    #[must_use]
    pub fn top(&self) -> usize {
        self.top
    }

    #[must_use]
    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// The fully visible rows plus the partly visible row below them.
    #[must_use]
    pub fn visible_rows(&self) -> Vec<Row> {
        let videos = self.videos.as_deref().unwrap_or_default();
        let end = (self.top + self.page_rows + 1).min(videos.len());
        let start = self.top.min(end);
        videos[start..end]
            .iter()
            .enumerate()
            .map(|(offset, video)| Row {
                name: video.name.clone(),
                folder: video.folder.clone(),
                size: format_size(video.size),
                focused: self.focus == Some(start + offset),
            })
            .collect()
    }

    #[must_use]
    pub fn handle(&mut self, action: Action) -> Vec<Command> {
        match (self.screen, action) {
            (Screen::Browse, Action::Up | Action::MoveUp) => self.move_focus_up(1),
            (Screen::Browse, Action::Down | Action::MoveDown) => self.move_focus_down(1),
            (Screen::Browse, Action::PageUp) => self.move_focus_up(self.page_rows),
            (Screen::Browse, Action::PageDown) => self.move_focus_down(self.page_rows),
            _ => {}
        }
        Vec::new()
    }

    fn move_focus_up(&mut self, rows: usize) {
        if let Some(focus) = self.focus {
            self.focus = Some(focus.saturating_sub(rows));
            self.scroll_focus_into_view();
        }
    }

    fn move_focus_down(&mut self, rows: usize) {
        let last_row = self.row_count().saturating_sub(1);
        if let Some(focus) = self.focus {
            self.focus = Some(focus.saturating_add(rows).min(last_row));
            self.scroll_focus_into_view();
        }
    }

    fn scroll_focus_into_view(&mut self) {
        let Some(focus) = self.focus else { return };
        if focus < self.top {
            self.top = focus;
        } else if focus >= self.top + self.page_rows {
            self.top = focus + 1 - self.page_rows;
        }
    }

    fn row_count(&self) -> usize {
        self.videos.as_ref().map_or(0, Vec::len)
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

    fn browsing(rows: usize, page_rows: usize) -> App {
        let mut app = App::new(Path::new("/media"));
        app.finish_scan((0..rows).map(|row| video(&format!("{row}.mkv"))).collect());
        app.set_page_rows(page_rows);
        app
    }

    fn focus_after(app: &mut App, actions: &[Action]) -> Option<usize> {
        for &action in actions {
            assert_eq!(app.handle(action), Vec::new());
        }
        app.focus()
    }

    #[test]
    fn down_moves_focus_one_row() {
        let mut app = browsing(5, 3);

        assert_eq!(focus_after(&mut app, &[Action::Down]), Some(1));
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn up_moves_focus_one_row() {
        let mut app = browsing(5, 3);

        assert_eq!(
            focus_after(&mut app, &[Action::Down, Action::Down, Action::Up]),
            Some(1)
        );
    }

    #[test]
    fn move_down_moves_focus_one_row() {
        let mut app = browsing(5, 3);

        assert_eq!(focus_after(&mut app, &[Action::MoveDown]), Some(1));
    }

    #[test]
    fn move_up_moves_focus_one_row() {
        let mut app = browsing(5, 3);

        assert_eq!(
            focus_after(
                &mut app,
                &[Action::MoveDown, Action::MoveDown, Action::MoveUp]
            ),
            Some(1),
        );
    }

    #[test]
    fn up_at_first_row_does_not_wrap() {
        let mut app = browsing(5, 3);

        assert_eq!(
            focus_after(&mut app, &[Action::Up, Action::MoveUp]),
            Some(0)
        );
    }

    #[test]
    fn down_at_last_row_does_not_wrap() {
        let mut app = browsing(3, 3);

        assert_eq!(
            focus_after(
                &mut app,
                &[Action::Down, Action::Down, Action::Down, Action::MoveDown]
            ),
            Some(2),
        );
    }

    #[test]
    fn page_down_moves_focus_one_page() {
        let mut app = browsing(10, 3);

        assert_eq!(focus_after(&mut app, &[Action::PageDown]), Some(3));
    }

    #[test]
    fn page_up_moves_focus_one_page() {
        let mut app = browsing(10, 3);

        assert_eq!(
            focus_after(
                &mut app,
                &[Action::PageDown, Action::PageDown, Action::PageUp]
            ),
            Some(3),
        );
    }

    #[test]
    fn page_down_stops_at_last_row() {
        let mut app = browsing(5, 3);

        assert_eq!(
            focus_after(&mut app, &[Action::PageDown, Action::PageDown]),
            Some(4)
        );
    }

    #[test]
    fn page_up_stops_at_first_row() {
        let mut app = browsing(10, 3);

        assert_eq!(
            focus_after(&mut app, &[Action::Down, Action::PageUp]),
            Some(0)
        );
    }

    #[test]
    fn moves_while_scanning_leave_no_focus() {
        let mut app = App::new(Path::new("/media"));

        assert_eq!(
            focus_after(
                &mut app,
                &[Action::Down, Action::PageDown, Action::Up, Action::PageUp]
            ),
            None,
        );
    }

    #[test]
    fn down_past_last_visible_row_scrolls_it_into_view() {
        let mut app = browsing(10, 3);

        let _ = focus_after(&mut app, &[Action::Down, Action::Down]);
        assert_eq!(app.top(), 0);

        let _ = focus_after(&mut app, &[Action::Down]);
        assert_eq!(app.top(), 1);
    }

    #[test]
    fn up_above_first_visible_row_scrolls_it_into_view() {
        let mut app = browsing(10, 3);
        let _ = focus_after(&mut app, &[Action::PageDown, Action::PageDown]);
        assert_eq!(app.top(), 4);

        let _ = focus_after(&mut app, &[Action::PageUp]);
        assert_eq!(app.top(), 3);
    }

    #[test]
    fn set_page_rows_keeps_focused_row_visible() {
        let mut app = browsing(10, 5);
        let _ = focus_after(&mut app, &[Action::PageDown]);
        assert_eq!(app.top(), 1);

        app.set_page_rows(2);

        assert_eq!(app.top(), 4);
        assert_eq!(app.focus(), Some(5));
    }

    #[test]
    fn set_page_rows_stores_at_least_one_row() {
        let mut app = browsing(10, 0);

        assert_eq!(focus_after(&mut app, &[Action::PageDown]), Some(1));
        assert_eq!(app.top(), 1);
    }

    #[test]
    fn visible_rows_show_one_page_plus_the_partial_row() {
        let mut app = App::new(Path::new("/media"));
        app.finish_scan(vec![
            Video::new(Path::new("/media"), PathBuf::from("/media/A.mkv"), 512),
            Video::new(
                Path::new("/media"),
                PathBuf::from("/media/Show/B.mkv"),
                2048,
            ),
            video("C.mkv"),
            video("D.mkv"),
        ]);
        app.set_page_rows(2);
        let _ = app.handle(Action::Down);

        assert_eq!(
            app.visible_rows(),
            vec![
                Row {
                    name: "A.mkv".into(),
                    folder: String::new(),
                    size: "512 B".into(),
                    focused: false,
                },
                Row {
                    name: "B.mkv".into(),
                    folder: "Show".into(),
                    size: "2.0 KB".into(),
                    focused: true,
                },
                Row {
                    name: "C.mkv".into(),
                    folder: String::new(),
                    size: "0 B".into(),
                    focused: false,
                },
            ],
        );
    }

    #[test]
    fn visible_rows_start_at_top_and_stop_at_last_row() {
        let mut app = browsing(4, 2);
        let _ = focus_after(&mut app, &[Action::PageDown, Action::PageDown]);

        let names: Vec<String> = app.visible_rows().into_iter().map(|row| row.name).collect();

        assert_eq!(app.top(), 2);
        assert_eq!(names, ["2.mkv", "3.mkv"]);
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
