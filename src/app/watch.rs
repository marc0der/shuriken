//! Watch progress in the application state: the store, the key of each video and the clock that
//! stamps last played (`specs/007-watch-progress.md`).

use std::sync::Arc;

use super::{App, Command};
use crate::progress::{Entry, Store};

impl App {
    /// Takes the progress store that was read at startup.
    pub fn set_progress(&mut self, store: Store) {
        self.progress = Arc::new(store);
    }

    /// Takes the Unix time in milliseconds at which the process started, which the time that
    /// `App::tick` takes counts from.
    pub fn set_wall_clock(&mut self, epoch_ms: u64) {
        self.epoch_ms = epoch_ms;
    }

    /// The store as it is now, for the saver to write.
    #[must_use]
    pub fn progress_snapshot(&self) -> Arc<Store> {
        Arc::clone(&self.progress)
    }

    /// What the store holds for `video`, an index into the scanned videos.
    #[must_use]
    pub fn progress_of(&self, video: usize) -> Option<&Entry> {
        self.progress.get(self.keys.get(video)?)
    }

    /// The played file showed its first frame. The first call of a playback makes its episode the
    /// series' last played and asks for a save; later calls, and calls outside playback, do
    /// nothing.
    #[must_use]
    pub fn playback_started(&mut self) -> Vec<Command> {
        let Some(playback) = self.playback.as_mut().filter(|playback| !playback.started) else {
            return Vec::new();
        };
        playback.started = true;
        let Some(key) = self.keys.get(playback.video) else {
            return Vec::new();
        };
        let stamp = self.progress.next_stamp(self.wall_clock_ms());
        Arc::make_mut(&mut self.progress).entry_mut(key).last_played = Some(stamp);
        vec![Command::SaveProgress]
    }

    fn wall_clock_ms(&self) -> u64 {
        let since_start = u64::try_from(self.now.as_millis()).unwrap_or(u64::MAX);
        self.epoch_ms.saturating_add(since_start)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use super::*;
    use crate::app::Action;
    use crate::library::Video;

    const FIRST: &str = "Show/Show - 01.mkv";

    fn video(name: &str) -> Video {
        Video::new(Path::new("/media"), Path::new("/media").join(name), 0)
    }

    fn scanned(names: &[&str]) -> App {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(names.iter().map(|name| video(name)).collect());
        app
    }

    fn show_of(episodes: usize) -> App {
        let names: Vec<String> = (1..=episodes)
            .map(|number| format!("Show/Show - {number:02}.mkv"))
            .collect();
        scanned(&names.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// Plays the first episode of `show_of`, reached from its tile.
    fn playing_first(episodes: usize) -> App {
        let mut app = show_of(episodes);
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);
        assert_eq!(
            app.playing().map(|video| video.name.as_str()),
            Some("Show - 01.mkv")
        );
        app
    }

    fn last_played(app: &App, key: &str) -> Option<u64> {
        app.progress_snapshot().get(key)?.last_played
    }

    fn store_with(key: &str, entry: Entry) -> Store {
        let mut store = Store::default();
        *store.entry_mut(key) = entry;
        store
    }

    #[test]
    fn the_first_frame_stamps_last_played_from_the_wall_clock_and_asks_for_a_save() {
        let mut app = show_of(2);
        app.set_wall_clock(1_000_000);
        let _ = app.tick(Duration::from_millis(2_500));
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);

        assert_eq!(app.playback_started(), vec![Command::SaveProgress]);

        assert_eq!(last_played(&app, FIRST), Some(1_002_500));
    }

    #[test]
    fn the_first_frame_stamps_only_the_played_episode() {
        let mut app = playing_first(3);

        let _ = app.playback_started();

        assert_eq!(app.progress_snapshot().len(), 1);
    }

    #[test]
    fn the_first_frame_keeps_the_rest_of_the_played_entry() {
        let mut app = show_of(2);
        app.set_progress(store_with(
            FIRST,
            Entry {
                position: Some(300),
                duration: Some(1_400),
                watched: true,
                last_played: Some(7),
            },
        ));
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);

        let _ = app.playback_started();

        let entry = app.progress_of(0).unwrap();
        assert_eq!(entry.position, Some(300));
        assert_eq!(entry.duration, Some(1_400));
        assert!(entry.watched);
        assert_ne!(entry.last_played, Some(7));
    }

    #[test]
    fn a_second_first_frame_in_the_same_playback_stamps_nothing() {
        let mut app = playing_first(2);
        app.set_wall_clock(1_000);
        let _ = app.playback_started();
        let stamp = last_played(&app, FIRST);
        let _ = app.tick(Duration::from_secs(60));

        assert_eq!(app.playback_started(), Vec::new());

        assert_eq!(last_played(&app, FIRST), stamp);
    }

    #[test]
    fn each_playback_stamps_on_its_own_first_frame() {
        let mut app = playing_first(2);
        app.set_wall_clock(1_000);
        let _ = app.playback_started();
        let _ = app.handle(Action::Back);
        let _ = app.tick(Duration::from_secs(60));
        let _ = app.handle(Action::Confirm);

        assert_eq!(app.playback_started(), vec![Command::SaveProgress]);

        assert_eq!(last_played(&app, FIRST), Some(61_000));
    }

    #[test]
    fn a_failure_before_the_first_frame_stamps_nothing() {
        let mut app = playing_first(2);

        let _ = app.playback_failed("unsupported codec");

        assert!(app.progress_snapshot().is_empty());
        assert_eq!(app.playback_started(), Vec::new());
    }

    #[test]
    fn back_before_the_first_frame_stamps_nothing() {
        let mut app = playing_first(2);

        let _ = app.handle(Action::Back);

        assert!(app.progress_snapshot().is_empty());
        assert_eq!(app.playback_started(), Vec::new());
    }

    #[test]
    fn a_first_frame_outside_playback_stamps_nothing() {
        let mut app = show_of(2);

        assert_eq!(app.playback_started(), Vec::new());

        assert!(app.progress_snapshot().is_empty());
    }

    #[test]
    fn a_clock_behind_the_newest_stamp_still_stamps_after_it() {
        let mut app = show_of(2);
        app.set_progress(store_with(
            "Show/Show - 02.mkv",
            Entry {
                last_played: Some(5_000),
                ..Entry::default()
            },
        ));
        app.set_wall_clock(10);
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);

        let _ = app.playback_started();

        assert_eq!(last_played(&app, FIRST), Some(5_001));
    }

    #[test]
    fn a_snapshot_taken_before_a_stamp_does_not_change() {
        let mut app = playing_first(2);
        let before = app.progress_snapshot();

        let _ = app.playback_started();

        assert!(before.is_empty());
        assert_eq!(app.progress_snapshot().len(), 1);
    }

    #[test]
    fn an_entry_missing_from_the_scan_survives_finish_scan() {
        let mut app = App::new(Path::new("/media"), None);
        let gone = Entry {
            position: Some(600),
            watched: true,
            ..Entry::default()
        };
        app.set_progress(store_with("Gone/Gone - 01.mkv", gone.clone()));

        app.finish_scan(vec![video("Show/Show - 01.mkv")]);

        assert_eq!(
            app.progress_snapshot().get("Gone/Gone - 01.mkv"),
            Some(&gone)
        );
    }

    #[test]
    fn a_stamp_keeps_an_entry_missing_from_the_scan() {
        let mut app = show_of(1);
        let gone = Entry {
            watched: true,
            ..Entry::default()
        };
        app.set_progress(store_with("Gone/Gone - 01.mkv", gone.clone()));
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);

        let _ = app.playback_started();

        assert_eq!(
            app.progress_snapshot().get("Gone/Gone - 01.mkv"),
            Some(&gone)
        );
        assert_eq!(app.progress_snapshot().len(), 2);
    }

    #[test]
    fn progress_of_gives_the_entry_of_the_video_with_that_key() {
        let mut app = App::new(Path::new("/media"), None);
        let entry = Entry {
            position: Some(100),
            ..Entry::default()
        };
        app.set_progress(store_with("Show/Show - 02.mkv", entry.clone()));
        app.finish_scan(vec![
            video("Show/Show - 01.mkv"),
            video("Show/Show - 02.mkv"),
        ]);

        assert_eq!(app.progress_of(1), Some(&entry));
        assert_eq!(app.progress_of(0), None);
    }

    #[test]
    fn progress_of_a_video_the_scan_does_not_hold_is_none() {
        let app = show_of(2);

        assert_eq!(app.progress_of(2), None);
    }

    #[test]
    fn progress_set_after_the_scan_is_found_by_the_keys_of_that_scan() {
        let mut app = show_of(2);
        let entry = Entry {
            watched: true,
            ..Entry::default()
        };

        app.set_progress(store_with("Show/Show - 02.mkv", entry.clone()));

        assert_eq!(app.progress_of(1), Some(&entry));
    }

    #[test]
    fn a_second_scan_keys_its_own_videos() {
        let mut app = show_of(2);
        let entry = Entry {
            watched: true,
            ..Entry::default()
        };
        app.set_progress(store_with("Other/Other - 01.mkv", entry.clone()));

        app.finish_scan(vec![video("Other/Other - 01.mkv")]);

        assert_eq!(app.progress_of(0), Some(&entry));
        assert_eq!(app.progress_of(1), None);
    }
}
