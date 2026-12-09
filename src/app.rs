//! Application state and the handling of every input action.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::library::{Video, format_size};
use crate::shows::{self, EpisodeAt, Shows};

pub mod browse;

use browse::Browse;

/// A second tap on the video within this time of the first is a double tap.
const DOUBLE_TAP_WINDOW: Duration = Duration::from_millis(300);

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

/// The state of the video being played, created fresh for every playback.
#[derive(Debug)]
struct Playback {
    row: usize,
    paused: bool,
    info_visible: bool,
    /// The time of a tap on the video that a second tap can still turn into a double tap.
    pending_tap: Option<Duration>,
}

/// The single owner of application state.
#[derive(Debug)]
pub struct App {
    folder: PathBuf,
    /// `None` until the background scan hands over its result.
    videos: Option<Vec<Video>>,
    /// The same videos grouped into series; `None` until the scan finishes.
    shows: Option<Shows>,
    browse: Browse,
    focus: Option<usize>,
    /// The index of the first visible row.
    top: usize,
    /// The number of fully visible rows.
    page_rows: usize,
    /// `None` in `Screen::Browse`.
    playback: Option<Playback>,
    /// Why the last playback failed, shown with the list until the next playback starts.
    error: Option<String>,
}

impl App {
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_path_buf(),
            videos: None,
            shows: None,
            browse: Browse::default(),
            focus: None,
            top: 0,
            page_rows: 1,
            playback: None,
            error: None,
        }
    }

    pub fn finish_scan(&mut self, videos: Vec<Video>) {
        self.focus = if videos.is_empty() { None } else { Some(0) };
        self.top = 0;
        let shows = shows::group(&self.folder, &videos);
        self.browse = Browse::after_scan(&shows);
        self.shows = Some(shows);
        self.videos = Some(videos);
    }

    #[must_use]
    pub fn shows(&self) -> Option<&Shows> {
        self.shows.as_ref()
    }

    pub fn set_page_rows(&mut self, page_rows: usize) {
        self.page_rows = page_rows.max(1);
        self.scroll_focus_into_view();
        self.top = self.top.min(self.last_top());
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
        if self.playback.is_some() {
            Screen::Playing
        } else {
            Screen::Browse
        }
    }

    #[must_use]
    pub fn playing(&self) -> Option<&Video> {
        let row = self.playback.as_ref()?.row;
        self.videos.as_ref()?.get(row)
    }

    #[must_use]
    pub fn playing_episode(&self) -> Option<EpisodeAt> {
        let row = self.playback.as_ref()?.row;
        self.shows.as_ref()?.locate(row)
    }

    #[must_use]
    pub fn paused(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|playback| playback.paused)
    }

    #[must_use]
    pub fn info_visible(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|playback| playback.info_visible)
    }

    #[must_use]
    pub fn back_visible(&self) -> bool {
        self.paused()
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
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The played file reached its end: focus the next row in the list.
    #[must_use]
    pub fn playback_ended(&mut self) -> Vec<Command> {
        let Some(playback) = self.playback.take() else {
            return Vec::new();
        };
        let last_row = self.row_count().saturating_sub(1);
        self.return_to_list((playback.row + 1).min(last_row))
    }

    /// The played file could not be loaded or played: keep its row focused and show why.
    #[must_use]
    pub fn playback_failed(&mut self, reason: &str) -> Vec<Command> {
        let Some(playback) = self.playback.take() else {
            return Vec::new();
        };
        let name = self
            .videos
            .as_ref()
            .and_then(|videos| videos.get(playback.row))
            .map_or("", |video| video.name.as_str());
        self.error = Some(format!("Could not play {name}: {reason}"));
        self.return_to_list(playback.row)
    }

    #[must_use]
    pub fn handle(&mut self, action: Action) -> Vec<Command> {
        match (self.screen(), action) {
            (_, Action::Snapshot) => return vec![Command::Snapshot],
            (_, Action::Quit) => return vec![Command::Quit],
            (Screen::Browse, Action::Up | Action::MoveUp) => self.move_focus_up(1),
            (Screen::Browse, Action::Down | Action::MoveDown) => self.move_focus_down(1),
            (Screen::Browse, Action::PageUp) => self.move_focus_up(self.page_rows),
            (Screen::Browse, Action::PageDown) => self.move_focus_down(self.page_rows),
            (Screen::Browse, Action::Confirm) => {
                if let Some(row) = self.focus {
                    return self.start_playback(row);
                }
            }
            (Screen::Browse, Action::TapRow(offset)) => return self.tap_row(offset),
            (Screen::Browse, Action::Scroll(rows)) => self.scroll(rows),
            (Screen::Browse, Action::DragEnded) => self.focus_middle_row_if_offscreen(),
            (Screen::Playing, Action::Up) => return vec![Command::Seek(60)],
            (Screen::Playing, Action::Down) => return vec![Command::Seek(-60)],
            (Screen::Playing, Action::Left) => return vec![Command::Seek(-10)],
            (Screen::Playing, Action::Right) => return vec![Command::Seek(10)],
            (Screen::Playing, Action::Confirm) => return self.toggle_pause(),
            (Screen::Playing, Action::ToggleInfo) => {
                if let Some(playback) = &mut self.playback {
                    playback.info_visible = !playback.info_visible;
                }
            }
            (Screen::Playing, Action::Back) => return self.stop_playback(),
            (Screen::Playing, Action::TapVideo(at)) => return self.tap_video(at),
            _ => {}
        }
        Vec::new()
    }

    fn start_playback(&mut self, row: usize) -> Vec<Command> {
        let Some(video) = self.videos.as_ref().and_then(|videos| videos.get(row)) else {
            return Vec::new();
        };
        let path = video.path.clone();
        self.error = None;
        self.playback = Some(Playback {
            row,
            paused: false,
            info_visible: false,
            pending_tap: None,
        });
        vec![Command::Play(path)]
    }

    fn toggle_pause(&mut self) -> Vec<Command> {
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };
        playback.paused = !playback.paused;
        vec![Command::Pause(playback.paused)]
    }

    fn tap_video(&mut self, at: Duration) -> Vec<Command> {
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };
        playback.info_visible = !playback.info_visible;
        match playback.pending_tap.take() {
            Some(first) if at.saturating_sub(first) <= DOUBLE_TAP_WINDOW => self.toggle_pause(),
            _ => {
                playback.pending_tap = Some(at);
                Vec::new()
            }
        }
    }

    fn stop_playback(&mut self) -> Vec<Command> {
        let Some(playback) = self.playback.take() else {
            return Vec::new();
        };
        self.return_to_list(playback.row)
    }

    fn return_to_list(&mut self, focus: usize) -> Vec<Command> {
        self.focus = Some(focus);
        self.scroll_focus_into_view();
        vec![Command::Stop]
    }

    fn tap_row(&mut self, offset: usize) -> Vec<Command> {
        let row = self.top + offset;
        if row >= self.row_count() {
            return Vec::new();
        }
        self.focus = Some(row);
        self.scroll_focus_into_view();
        self.start_playback(row)
    }

    fn scroll(&mut self, rows: i32) {
        self.top = self
            .top
            .saturating_add_signed(rows as isize)
            .min(self.last_top());
    }

    fn focus_middle_row_if_offscreen(&mut self) {
        let Some(focus) = self.focus else { return };
        if (self.top..self.top + self.page_rows).contains(&focus) {
            return;
        }
        let last_row = self.row_count().saturating_sub(1);
        self.focus = Some((self.top + (self.page_rows - 1) / 2).min(last_row));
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

    /// The `top` that shows the last row at the bottom of a full page.
    fn last_top(&self) -> usize {
        self.row_count().saturating_sub(self.page_rows)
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
    fn page_growth_keeps_the_last_page_full() {
        let mut app = browsing(10, 9);
        let _ = focus_after(&mut app, &[Action::PageDown, Action::PageDown]);
        assert_eq!(app.focus(), Some(9));

        app.set_page_rows(8);
        assert_eq!(app.top(), 2);
        app.set_page_rows(9);

        assert_eq!(app.top(), 1);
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

    fn playing_row(rows: usize, row: usize) -> App {
        let mut app = browsing(rows, 3);
        for _ in 0..row {
            let _ = app.handle(Action::Down);
        }
        let _ = app.handle(Action::Confirm);
        app
    }

    fn playing_name(app: &App) -> Option<&str> {
        app.playing().map(|video| video.name.as_str())
    }

    #[test]
    fn confirm_in_list_plays_focused_video() {
        let mut app = browsing(5, 3);
        let _ = focus_after(&mut app, &[Action::Down, Action::Down]);

        let commands = app.handle(Action::Confirm);

        assert_eq!(commands, vec![Command::Play(PathBuf::from("/media/2.mkv"))]);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(playing_name(&app), Some("2.mkv"));
    }

    #[test]
    fn confirm_without_rows_does_not_play() {
        let mut scanning = App::new(Path::new("/media"));
        let mut empty = browsing(0, 3);

        for app in [&mut scanning, &mut empty] {
            assert_eq!(app.handle(Action::Confirm), Vec::new());
            assert_eq!(app.screen(), Screen::Browse);
            assert_eq!(app.playing(), None);
        }
    }

    #[test]
    fn playback_starts_unpaused() {
        let app = playing_row(3, 0);

        assert!(!app.paused());
    }

    #[test]
    fn confirm_while_playing_pauses_and_resumes() {
        let mut app = playing_row(3, 0);

        assert_eq!(app.handle(Action::Confirm), vec![Command::Pause(true)]);
        assert!(app.paused());

        assert_eq!(app.handle(Action::Confirm), vec![Command::Pause(false)]);
        assert!(!app.paused());
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn toggle_info_while_playing_shows_and_hides_panel() {
        let mut app = playing_row(3, 0);

        assert_eq!(app.handle(Action::ToggleInfo), Vec::new());
        assert!(app.info_visible());

        assert_eq!(app.handle(Action::ToggleInfo), Vec::new());
        assert!(!app.info_visible());
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn toggle_info_in_list_has_no_effect() {
        let mut app = browsing(3, 3);
        let _ = focus_after(&mut app, &[Action::Down]);

        assert_eq!(app.handle(Action::ToggleInfo), Vec::new());
        assert!(!app.info_visible());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.focus(), Some(1));
    }

    #[test]
    fn info_panel_hidden_when_playback_starts() {
        let mut app = playing_row(3, 0);
        let _ = app.handle(Action::ToggleInfo);
        assert!(app.info_visible());

        let _ = app.handle(Action::Back);
        let _ = app.handle(Action::Confirm);

        assert_eq!(app.screen(), Screen::Playing);
        assert!(!app.info_visible());
    }

    #[test]
    fn pause_is_cleared_when_playback_starts() {
        let mut app = playing_row(3, 0);
        let _ = app.handle(Action::Confirm);
        assert!(app.paused());

        let _ = app.handle(Action::Back);
        let _ = app.handle(Action::Confirm);

        assert!(!app.paused());
    }

    #[test]
    fn back_while_playing_stops_and_keeps_played_row_focused() {
        let mut app = playing_row(5, 3);

        assert_eq!(app.handle(Action::Back), vec![Command::Stop]);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.playing(), None);
        assert_eq!(app.focus(), Some(3));
    }

    #[test]
    fn back_scrolls_played_row_into_view() {
        let mut app = browsing(10, 3);
        let _ = app.handle(Action::Scroll(5));
        let _ = app.handle(Action::Confirm);

        assert_eq!(app.handle(Action::Back), vec![Command::Stop]);
        assert_eq!(app.focus(), Some(0));
        assert_eq!(app.top(), 0);
    }

    #[test]
    fn back_in_list_has_no_effect() {
        let mut app = browsing(3, 3);
        let _ = focus_after(&mut app, &[Action::Down]);

        assert_eq!(app.handle(Action::Back), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.focus(), Some(1));
    }

    #[test]
    fn back_button_shows_only_while_paused() {
        let mut app = browsing(3, 3);
        assert!(!app.back_visible());

        let _ = app.handle(Action::Confirm);
        assert!(!app.back_visible());

        let _ = app.handle(Action::Confirm);
        assert!(app.back_visible());

        let _ = app.handle(Action::Back);
        assert!(!app.back_visible());
        assert!(!app.paused());
    }

    #[test]
    fn snapshot_returns_snapshot_command_on_both_screens() {
        let mut app = browsing(3, 3);
        assert_eq!(app.handle(Action::Snapshot), vec![Command::Snapshot]);
        assert_eq!(app.screen(), Screen::Browse);

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.handle(Action::Snapshot), vec![Command::Snapshot]);
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn quit_returns_quit_command_on_both_screens() {
        let mut app = browsing(3, 3);
        let _ = app.handle(Action::Down);
        assert_eq!(app.handle(Action::Quit), vec![Command::Quit]);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.focus(), Some(1));

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.handle(Action::Quit), vec![Command::Quit]);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(playing_name(&app), Some("1.mkv"));
    }

    #[test]
    fn up_while_playing_seeks_60_forward() {
        let mut app = playing_row(3, 1);

        assert_eq!(app.handle(Action::Up), vec![Command::Seek(60)]);
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn down_while_playing_seeks_60_back() {
        let mut app = playing_row(3, 1);

        assert_eq!(app.handle(Action::Down), vec![Command::Seek(-60)]);
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn left_while_playing_seeks_10_back() {
        let mut app = playing_row(3, 1);

        assert_eq!(app.handle(Action::Left), vec![Command::Seek(-10)]);
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn right_while_playing_seeks_10_forward() {
        let mut app = playing_row(3, 1);

        assert_eq!(app.handle(Action::Right), vec![Command::Seek(10)]);
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn seeking_keeps_the_played_row_and_pause_state() {
        let mut app = playing_row(3, 1);
        let _ = app.handle(Action::Confirm);

        for action in [Action::Up, Action::Down, Action::Left, Action::Right] {
            let _ = app.handle(action);
        }

        assert_eq!(playing_name(&app), Some("1.mkv"));
        assert!(app.paused());
    }

    #[test]
    fn stick_and_page_moves_while_playing_have_no_effect() {
        let mut app = playing_row(10, 1);

        for action in [
            Action::MoveUp,
            Action::MoveDown,
            Action::PageUp,
            Action::PageDown,
        ] {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            assert_eq!(app.screen(), Screen::Playing, "{action:?}");
            assert_eq!(playing_name(&app), Some("1.mkv"), "{action:?}");
            assert_eq!(app.focus(), Some(1), "{action:?}");
            assert_eq!(app.top(), 0, "{action:?}");
        }
    }

    #[test]
    fn left_in_list_has_no_effect() {
        let mut app = browsing(3, 3);
        let _ = focus_after(&mut app, &[Action::Down]);

        assert_eq!(app.handle(Action::Left), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.focus(), Some(1));
    }

    #[test]
    fn right_in_list_has_no_effect() {
        let mut app = browsing(3, 3);
        let _ = focus_after(&mut app, &[Action::Down]);

        assert_eq!(app.handle(Action::Right), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.focus(), Some(1));
    }

    #[test]
    fn tap_row_plays_the_tapped_row() {
        let mut app = browsing(10, 3);
        let _ = app.handle(Action::Scroll(2));

        let commands = app.handle(Action::TapRow(1));

        assert_eq!(commands, vec![Command::Play(PathBuf::from("/media/3.mkv"))]);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(playing_name(&app), Some("3.mkv"));
        assert_eq!(app.focus(), Some(3));
    }

    #[test]
    fn tap_on_partly_visible_row_scrolls_it_into_view() {
        let mut app = browsing(10, 3);

        let _ = app.handle(Action::TapRow(3));

        assert_eq!(app.focus(), Some(3));
        assert_eq!(app.top(), 1);
    }

    #[test]
    fn tap_below_last_row_has_no_effect() {
        let mut app = browsing(2, 3);

        assert_eq!(app.handle(Action::TapRow(2)), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.focus(), Some(0));
    }

    #[test]
    fn list_touch_while_scanning_has_no_effect() {
        let mut app = App::new(Path::new("/media"));

        for action in [Action::TapRow(0), Action::Scroll(1), Action::DragEnded] {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            assert_eq!(app.screen(), Screen::Browse, "{action:?}");
            assert_eq!(app.focus(), None, "{action:?}");
            assert_eq!(app.top(), 0, "{action:?}");
        }
    }

    #[test]
    fn tap_row_while_playing_has_no_effect() {
        let mut app = playing_row(5, 1);

        assert_eq!(app.handle(Action::TapRow(3)), Vec::new());
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(playing_name(&app), Some("1.mkv"));
        assert_eq!(app.focus(), Some(1));
    }

    #[test]
    fn scroll_keeps_focus() {
        let mut app = browsing(10, 3);

        assert_eq!(focus_after(&mut app, &[Action::Scroll(2)]), Some(0));
        assert_eq!(app.top(), 2);

        assert_eq!(focus_after(&mut app, &[Action::Scroll(-1)]), Some(0));
        assert_eq!(app.top(), 1);
    }

    #[test]
    fn scroll_stops_at_first_and_last_page() {
        let mut app = browsing(10, 3);

        let _ = focus_after(&mut app, &[Action::Scroll(-5)]);
        assert_eq!(app.top(), 0);

        let _ = focus_after(&mut app, &[Action::Scroll(100)]);
        assert_eq!(app.top(), 7);
    }

    #[test]
    fn scroll_with_fewer_rows_than_a_page_stays_at_top() {
        let mut app = browsing(2, 3);

        let _ = focus_after(&mut app, &[Action::Scroll(1)]);

        assert_eq!(app.top(), 0);
    }

    #[test]
    fn scroll_while_playing_has_no_effect() {
        let mut app = playing_row(10, 1);

        assert_eq!(app.handle(Action::Scroll(3)), Vec::new());
        assert_eq!(app.top(), 0);
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn drag_end_moves_offscreen_focus_to_middle_row() {
        let mut app = browsing(20, 5);

        assert_eq!(
            focus_after(&mut app, &[Action::Scroll(6), Action::DragEnded]),
            Some(8),
        );
        assert_eq!(app.top(), 6);
    }

    #[test]
    fn drag_end_moves_partly_visible_focus_to_middle_row() {
        let mut app = browsing(20, 4);
        let _ = focus_after(&mut app, &[Action::PageDown]);
        assert_eq!(app.top(), 1);

        assert_eq!(
            focus_after(&mut app, &[Action::Scroll(-1), Action::DragEnded]),
            Some(1),
        );
        assert_eq!(app.top(), 0);
    }

    #[test]
    fn drag_end_keeps_visible_focus() {
        let mut app = browsing(20, 5);
        let _ = focus_after(&mut app, &[Action::Down, Action::Down]);

        assert_eq!(
            focus_after(&mut app, &[Action::Scroll(2), Action::DragEnded]),
            Some(2),
        );
    }

    #[test]
    fn drag_end_while_playing_has_no_effect() {
        let mut app = browsing(10, 3);
        let _ = app.handle(Action::Scroll(5));
        let _ = app.handle(Action::Confirm);

        assert_eq!(app.handle(Action::DragEnded), Vec::new());
        assert_eq!(app.focus(), Some(0));
        assert_eq!(app.screen(), Screen::Playing);
    }

    fn tap_video_at(app: &mut App, millis: u64) -> Vec<Command> {
        app.handle(Action::TapVideo(Duration::from_millis(millis)))
    }

    #[test]
    fn tap_video_toggles_info_panel() {
        let mut app = playing_row(3, 0);

        assert_eq!(tap_video_at(&mut app, 1_000), Vec::new());
        assert!(app.info_visible());
        assert!(!app.paused());
    }

    #[test]
    fn double_tap_restores_panel_and_toggles_pause() {
        let mut app = playing_row(3, 0);

        let _ = tap_video_at(&mut app, 1_000);
        assert_eq!(tap_video_at(&mut app, 1_300), vec![Command::Pause(true)]);
        assert!(!app.info_visible());
        assert!(app.paused());

        let _ = tap_video_at(&mut app, 2_000);
        assert_eq!(tap_video_at(&mut app, 2_100), vec![Command::Pause(false)]);
        assert!(!app.info_visible());
        assert!(!app.paused());
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn tap_after_300_ms_toggles_panel_again() {
        let mut app = playing_row(3, 0);

        let _ = tap_video_at(&mut app, 1_000);
        assert_eq!(tap_video_at(&mut app, 1_301), Vec::new());
        assert!(!app.info_visible());
        assert!(!app.paused());
    }

    #[test]
    fn tap_after_double_tap_starts_a_new_tap() {
        let mut app = playing_row(3, 0);
        let _ = tap_video_at(&mut app, 1_000);
        let _ = tap_video_at(&mut app, 1_100);

        assert_eq!(tap_video_at(&mut app, 1_200), Vec::new());
        assert!(app.info_visible());
        assert!(app.paused());
    }

    #[test]
    fn tap_video_in_list_has_no_effect() {
        let mut app = browsing(3, 3);
        let _ = focus_after(&mut app, &[Action::Down]);

        assert_eq!(tap_video_at(&mut app, 1_000), Vec::new());
        assert_eq!(tap_video_at(&mut app, 1_100), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.focus(), Some(1));
        assert!(!app.info_visible());
    }

    #[test]
    fn pending_tap_is_cleared_when_playback_starts() {
        let mut app = playing_row(3, 0);
        let _ = tap_video_at(&mut app, 1_000);
        let _ = app.handle(Action::Back);
        let _ = app.handle(Action::Confirm);

        assert_eq!(tap_video_at(&mut app, 1_100), Vec::new());
        assert!(app.info_visible());
        assert!(!app.paused());
    }

    #[test]
    fn end_of_file_focuses_next_row() {
        let mut app = playing_row(5, 1);

        assert_eq!(app.playback_ended(), vec![Command::Stop]);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.playing(), None);
        assert_eq!(app.focus(), Some(2));
        assert_eq!(app.error(), None);
    }

    #[test]
    fn end_of_last_file_keeps_focus_on_it() {
        let mut app = playing_row(3, 2);

        assert_eq!(app.playback_ended(), vec![Command::Stop]);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.focus(), Some(2));
    }

    #[test]
    fn end_of_file_scrolls_next_row_into_view() {
        let mut app = playing_row(5, 2);
        assert_eq!(app.top(), 0);

        let _ = app.playback_ended();

        assert_eq!(app.focus(), Some(3));
        assert_eq!(app.top(), 1);
    }

    #[test]
    fn failed_file_shows_error_in_list() {
        let mut app = playing_row(5, 1);

        assert_eq!(
            app.playback_failed("unsupported codec"),
            vec![Command::Stop]
        );
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.playing(), None);
        assert_eq!(app.focus(), Some(1));
        assert_eq!(app.error(), Some("Could not play 1.mkv: unsupported codec"));
    }

    #[test]
    fn failed_file_scrolls_played_row_into_view() {
        let mut app = browsing(10, 3);
        let _ = app.handle(Action::Scroll(5));
        let _ = app.handle(Action::Confirm);

        let _ = app.playback_failed("unsupported codec");

        assert_eq!(app.focus(), Some(0));
        assert_eq!(app.top(), 0);
    }

    #[test]
    fn error_stays_in_list_until_next_playback_starts() {
        let mut app = playing_row(5, 1);
        let _ = app.playback_failed("unsupported codec");

        let _ = app.handle(Action::Down);
        assert_eq!(app.error(), Some("Could not play 1.mkv: unsupported codec"));

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(app.error(), None);
    }

    #[test]
    fn playback_ended_in_list_has_no_effect() {
        let mut app = browsing(5, 3);
        let _ = focus_after(&mut app, &[Action::Down]);

        assert_eq!(app.playback_ended(), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.focus(), Some(1));
    }

    #[test]
    fn playback_failed_in_list_has_no_effect() {
        let mut app = browsing(5, 3);
        let _ = focus_after(&mut app, &[Action::Down]);

        assert_eq!(app.playback_failed("unsupported codec"), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.focus(), Some(1));
        assert_eq!(app.error(), None);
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
    fn scanning_has_no_shows() {
        let app = App::new(Path::new("/media"));

        assert_eq!(app.shows(), None);
    }

    #[test]
    fn empty_scan_has_no_series() {
        let mut app = App::new(Path::new("/media"));

        app.finish_scan(Vec::new());

        assert_eq!(app.shows(), Some(&Shows::default()));
    }

    fn sized_video(path: &str, size: u64) -> Video {
        Video::new(Path::new("/media"), PathBuf::from(path), size)
    }

    /// An episode's title, overline, meta line and video index.
    type EpisodeLabels<'a> = (&'a str, Option<&'a str>, &'a str, usize);

    #[test]
    fn finished_scan_groups_the_videos() {
        let mut app = App::new(Path::new("/media"));

        app.finish_scan(vec![
            sized_video("/media/Gantz/Season 2/Gantz - 01.mkv", 1536),
            sized_video("/media/a.mkv", 512),
            sized_video("/media/Gantz/Season 1/Gantz S01E02.mkv", 2048),
            sized_video("/media/Gantz/Special.mkv", 0),
        ]);

        let shows = app.shows().unwrap();
        let series: Vec<(&str, &str, &str, usize)> = shows
            .series
            .iter()
            .map(|series| {
                (
                    series.name.as_str(),
                    series.meta.as_str(),
                    series.short_meta.as_str(),
                    series.tint,
                )
            })
            .collect();
        let gantz_episodes: Vec<(&str, Vec<EpisodeLabels>)> = shows.series[1]
            .seasons
            .iter()
            .map(|season| {
                let episodes = season
                    .episodes
                    .iter()
                    .map(|episode| {
                        (
                            episode.title.as_str(),
                            episode.overline.as_deref(),
                            episode.meta.as_str(),
                            episode.video,
                        )
                    })
                    .collect();
                (season.name.as_str(), episodes)
            })
            .collect();

        assert_eq!(
            series,
            [
                ("a", "1 episode", "1 episode", 4),
                ("Gantz", "3 seasons · 3 episodes", "3 seasons", 7),
            ]
        );
        assert_eq!(
            gantz_episodes,
            [
                ("Episodes", vec![("Special", None, "0 B", 3)]),
                ("Season 1", vec![("Episode 2", Some("EP 02"), "2.0 KB", 2)]),
                ("Season 2", vec![("Episode 1", Some("EP 01"), "1.5 KB", 0)]),
            ]
        );
    }

    #[test]
    fn playing_episode_locates_the_played_video() {
        let paths = [
            "/media/Show/Season 2/a.mkv",
            "/media/Movie.mkv",
            "/media/Show/Season 1/b.mkv",
        ];
        let mut app = App::new(Path::new("/media"));
        app.finish_scan(paths.iter().map(|path| sized_video(path, 0)).collect());
        app.set_page_rows(3);
        let at = |series, season, episode| EpisodeAt {
            series,
            season,
            episode,
        };
        let expected = [at(1, 1, 0), at(0, 0, 0), at(1, 0, 0)];

        assert_eq!(app.playing_episode(), None);
        for (row, expected) in expected.into_iter().enumerate() {
            let commands = app.handle(Action::Confirm);

            assert_eq!(commands, vec![Command::Play(PathBuf::from(paths[row]))]);
            assert_eq!(app.playing_episode(), Some(expected), "row {row}");
            let episode = &app.shows().unwrap().series[expected.series].seasons[expected.season]
                .episodes[expected.episode];
            assert_eq!(episode.video, row);

            let _ = app.handle(Action::Back);
            assert_eq!(app.playing_episode(), None);
            let _ = app.handle(Action::Down);
        }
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
