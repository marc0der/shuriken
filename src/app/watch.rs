//! Watch progress in the application state: the store, the key of each video and the clock that
//! stamps last played (`specs/007-watch-progress.md`).

use std::sync::Arc;

use super::next_up::{self, NextUp};
use super::{App, Command, Playback, SAVE_INTERVAL, whole_seconds};
use crate::progress::{self, Entry, Mark, Stopped, Store};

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
    pub(super) fn progress_of(&self, video: usize) -> Option<&Entry> {
        self.progress.get(self.keys.get(video)?)
    }

    /// The next-up episode of `series`, an index into `Shows::series` (FR-9).
    #[must_use]
    pub(super) fn series_next_up(&self, series: usize) -> Option<NextUp> {
        let series = self.shows.as_ref()?.series.get(series)?;
        next_up::next_up(series, |video| self.progress_of(video))
    }

    /// The series with the newest played episode (FR-11), an index into `Shows::series`.
    #[must_use]
    pub(super) fn most_recently_played_series(&self) -> Option<usize> {
        let series = &self.shows.as_ref()?.series;
        series
            .iter()
            .enumerate()
            .filter_map(|(index, series)| {
                let stamp = next_up::newest_stamp(series, |video| self.progress_of(video))?;
                Some((index, stamp))
            })
            .max_by_key(|&(_, stamp)| stamp)
            .map(|(index, _)| index)
    }

    /// The played file showed its first frame. Asks for a save when the playback counts as
    /// played at once; later calls, and calls outside playback, do nothing.
    #[must_use]
    pub fn playback_started(&mut self) -> Vec<Command> {
        let Some(playback) = self.playback.as_mut().filter(|playback| !playback.started) else {
            return Vec::new();
        };
        playback.started = true;
        playback.last_saved = self.now;
        if self.stamp_when_played(false) {
            vec![Command::SaveProgress]
        } else {
            Vec::new()
        }
    }

    /// Makes the played episode played and the series' last played once the started playback
    /// counts as played (Terms, Played) or, with `ended`, reaches the end of the file. Each
    /// playback does so once, and one that resumed at or past the end of the file never. Returns
    /// whether it did now.
    fn stamp_when_played(&mut self, ended: bool) -> bool {
        let Some(playback) = self.playback.as_ref().filter(|playback| {
            playback.started && !playback.counted_as_played && !playback.resumed_past_end()
        }) else {
            return false;
        };
        let position = playback.position.and_then(whole_seconds);
        let duration = playback.duration.and_then(whole_seconds);
        if !ended && !progress::counts_as_played(position, duration) {
            return false;
        }
        let Some(key) = self.keys.get(playback.video) else {
            return false;
        };
        let stamp = self.next_last_played();
        let entry = Arc::make_mut(&mut self.progress).entry_mut(key);
        entry.played = true;
        entry.last_played = Some(stamp);
        if let Some(playback) = &mut self.playback {
            playback.counted_as_played = true;
        }
        true
    }

    /// Marks the focused card's episode, or the focused film tile's film, by hand (FR-16). A
    /// watched episode becomes new again: a played one keeps its last-played time, and one never
    /// played loses it, so nothing of the mark is left. Any other becomes watched with no
    /// position, and the series' last played only when the series has no next up, or when the
    /// episode is next up or comes after it in series order. Asks for a save and the mark's
    /// `progress` line.
    pub(super) fn toggle_watched(&mut self) -> Vec<Command> {
        let Some(key) = self.focused_video().and_then(|video| self.keys.get(video)) else {
            return Vec::new();
        };
        let was_watched = self.progress.get(key).is_some_and(|entry| entry.watched);
        let stamps_last_played = !was_watched && self.marking_focused_moves_last_played();
        let stamp = self.next_last_played();
        let entry = Arc::make_mut(&mut self.progress).entry_mut(key);
        entry.watched = !was_watched;
        entry.position = None;
        if stamps_last_played {
            entry.last_played = Some(stamp);
        } else if was_watched && !entry.played {
            entry.last_played = None;
        }
        let mark = if was_watched {
            Mark::Unwatched
        } else {
            Mark::Watched
        };
        vec![Command::SaveProgress, Command::ProgressMarked(mark)]
    }

    /// Whether marking the focused card or film tile watched makes it its series' last played
    /// (FR-16).
    fn marking_focused_moves_last_played(&self) -> bool {
        let Some(place) = self.focused_place() else {
            return false;
        };
        let Some(series) = self
            .shows
            .as_ref()
            .and_then(|shows| shows.series.get(place.series))
        else {
            return false;
        };
        let marked = NextUp {
            season: place.season,
            episode: place.episode,
        };
        next_up::mark_moves_last_played(series, marked, |video| self.progress_of(video))
    }

    /// The session ends, as when the window closes: records the stop of a started playback that
    /// Quit has not recorded (FR-3, FR-20), then the `Hidden` line of the skip hint that still
    /// shows (019 FR-21).
    #[must_use]
    pub fn end_session(&mut self) -> Vec<Command> {
        let mut commands = self.record_stop(false);
        let hidden = self.hint_shown.take().map(|shown| self.hidden_line(shown));
        commands.extend(hidden.map(Command::Hint));
        commands
    }

    /// Applies the thresholds of FR-3 at the played position to the played entry, and asks for a
    /// save and the stop's `progress` line. Does nothing before the first frame showed or once
    /// the playback's stop is recorded, and leaves the playback in place for the caller to end.
    pub(super) fn record_stop(&mut self, ended: bool) -> Vec<Command> {
        if self
            .playback
            .as_ref()
            .is_some_and(|playback| playback.stop_recorded)
        {
            return Vec::new();
        }
        let Some(stopped) = self.apply_thresholds_at_position(ended) else {
            return Vec::new();
        };
        if let Some(playback) = &mut self.playback {
            playback.stop_recorded = true;
        }
        vec![Command::SaveProgress, Command::ProgressStopped(stopped)]
    }

    /// Saves the progress of a playback that goes on, as if it had stopped at its position
    /// (FR-4). Does nothing before the first frame showed.
    pub(super) fn save_position(&mut self) -> Option<Command> {
        self.apply_thresholds_at_position(false)?;
        let now = self.now;
        let playback = self.playback.as_mut()?;
        playback.last_saved = now;
        playback.watched_point_reached |= playback.at_watched_point();
        Some(Command::SaveProgress)
    }

    /// The save that a tick calls for: one every `SAVE_INTERVAL` while the playback plays, one as
    /// soon as the position is at the watched point and no save has seen it there, so that
    /// reaching it marks the episode watched at once, and one when the playback comes to count as
    /// played. A playback that has not shown its first frame has none.
    pub(super) fn timed_save(&mut self) -> Option<Command> {
        let stamped = self.stamp_when_played(false);
        let playback = self.playback.as_ref()?;
        let interval_passed =
            !playback.paused && self.now.saturating_sub(playback.last_saved) >= SAVE_INTERVAL;
        let point_first_reached = !playback.watched_point_reached && playback.at_watched_point();
        if interval_passed || point_first_reached {
            self.save_position()
        } else {
            stamped.then_some(Command::SaveProgress)
        }
    }

    /// The played file ended after the playback resumed at or past its end: the file was replaced
    /// by a shorter one. Drops the saved position, asks for a save and plays the file again from
    /// 0:00 in place of the playback. `None` for any other end.
    pub(super) fn restart_after_resuming_past_the_end(&mut self) -> Option<Vec<Command>> {
        let playback = self
            .playback
            .as_ref()
            .filter(|playback| playback.resumed_past_end())?;
        let video = playback.video;
        let key = self.keys.get(video)?;
        Arc::make_mut(&mut self.progress).entry_mut(key).position = None;
        let mut commands = vec![Command::SaveProgress];
        commands.extend(self.start_playback(video));
        Some(commands)
    }

    fn apply_thresholds_at_position(&mut self, ended: bool) -> Option<Stopped> {
        self.stamp_when_played(ended);
        let playback = self.playback.as_ref().filter(|playback| playback.started)?;
        let key = self.keys.get(playback.video)?;
        let position = playback.position.and_then(whole_seconds);
        let duration = playback.duration.and_then(whole_seconds);
        let resumed_past_end = playback.resumed_past_end();
        let entry = Arc::make_mut(&mut self.progress).entry_mut(key);
        if resumed_past_end {
            entry.position = None;
        } else {
            progress::apply_thresholds(entry, position, duration, ended);
        }
        Some(Stopped {
            watched: entry.watched,
            unfinished: entry.position.is_some(),
            position,
            duration,
        })
    }

    /// The stamp that makes an episode its series' last played now.
    fn next_last_played(&self) -> u64 {
        self.progress.next_stamp(self.wall_clock_ms())
    }

    fn wall_clock_ms(&self) -> u64 {
        let since_start = u64::try_from(self.now.as_millis()).unwrap_or(u64::MAX);
        self.epoch_ms.saturating_add(since_start)
    }
}

impl Playback {
    /// Whether the saved position this playback resumed from is at or past the end of the file.
    /// It is not while the file's duration is unknown.
    fn resumed_past_end(&self) -> bool {
        self.resumed_from
            .zip(self.duration.and_then(whole_seconds))
            .is_some_and(|(resumed_from, duration)| resumed_from >= duration)
    }

    /// Whether stopping this playback now marks its episode watched by the watched point (FR-3),
    /// so that the browse screen moves on to next up (FR-15).
    pub(super) fn watched_by_stop(&self) -> bool {
        self.started && !self.resumed_past_end() && self.at_watched_point()
    }

    /// Whether the latest position and duration are at or past the watched point.
    fn at_watched_point(&self) -> bool {
        let position = self.position.and_then(whole_seconds);
        let duration = self.duration.and_then(whole_seconds);
        position
            .zip(duration)
            .is_some_and(|(position, duration)| progress::reaches_watched_point(position, duration))
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use super::*;
    use crate::app::browse::{Layout, Zone};
    use crate::app::tests::press_pause;
    use crate::app::{Action, Screen};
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
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        assert_eq!(
            app.playing().map(|video| video.name.as_str()),
            Some("Show - 01.mkv")
        );
        app
    }

    /// Opens the page of `Show`, which focuses its next up, goes Left to its first episode, which
    /// stays put when next up is the first, and plays it.
    fn play_first_episode(app: &mut App) -> Vec<Command> {
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Left);
        app.handle(Action::Confirm)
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
    fn a_first_frame_without_a_duration_stamps_last_played_from_the_wall_clock_and_asks_to_save() {
        let mut app = show_of(2);
        app.set_wall_clock(1_000_000);
        let _ = app.tick(Duration::from_millis(2_500));
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);

        assert_eq!(app.playback_started(), vec![Command::SaveProgress]);

        assert_eq!(last_played(&app, FIRST), Some(1_002_500));
    }

    #[test]
    fn a_series_next_up_reads_each_episode_by_its_video() {
        let mut app = show_of(3);
        app.set_progress(store_with(
            "Show/Show - 02.mkv",
            Entry {
                watched: true,
                last_played: Some(9),
                ..Entry::default()
            },
        ));

        assert_eq!(
            app.series_next_up(0),
            Some(NextUp {
                season: 0,
                episode: 2
            })
        );
    }

    #[test]
    fn a_series_without_progress_or_missing_from_the_library_has_no_next_up() {
        let app = show_of(3);

        assert_eq!(app.series_next_up(0), None);
        assert_eq!(app.series_next_up(1), None);
    }

    #[test]
    fn the_first_frame_without_a_duration_stamps_only_the_played_episode() {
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
                played: true,
                last_played: Some(7),
            },
        ));
        let _ = app.handle(Action::Confirm);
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
    fn each_playback_without_a_duration_stamps_on_its_own_first_frame() {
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

    const DURATION: f64 = 1_423.0;

    fn stopped_command(
        watched: bool,
        unfinished: bool,
        position: Option<u32>,
        duration: Option<u32>,
    ) -> Command {
        Command::ProgressStopped(Stopped {
            watched,
            unfinished,
            position,
            duration,
        })
    }

    /// `playing_first(2)` with `entry` stored for it, after its first frame, with the position
    /// and duration mpv last reported.
    fn started_with(entry: Entry, position: Option<f64>, duration: Option<f64>) -> App {
        let mut app = show_of(2);
        app.set_progress(store_with(FIRST, entry));
        let _ = play_first_episode(&mut app);
        let _ = app.playback_started();
        app.set_position(position);
        app.set_duration(duration);
        app
    }

    fn started_at(position: f64) -> App {
        started_with(Entry::default(), Some(position), Some(DURATION))
    }

    fn unfinished_entry() -> Entry {
        Entry {
            position: Some(900),
            duration: Some(1_423),
            watched: false,
            played: true,
            last_played: Some(7),
        }
    }

    fn first_entry(app: &App) -> Entry {
        app.progress_of(0).unwrap().clone()
    }

    /// `playing_first(2)` with `entry` stored for it, the wall clock at 1 000 000, and the position
    /// and duration mpv reported before its first frame, which it then shows. Gives what the first
    /// frame asked for.
    fn first_frame_at(
        entry: Entry,
        position: Option<f64>,
        duration: Option<f64>,
    ) -> (App, Vec<Command>) {
        let mut app = show_of(2);
        app.set_progress(store_with(FIRST, entry));
        app.set_wall_clock(1_000_000);
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        app.set_position(position);
        app.set_duration(duration);
        let commands = app.playback_started();
        (app, commands)
    }

    fn played_and_stamp(app: &App) -> (bool, Option<u64>) {
        let entry = first_entry(app);
        (entry.played, entry.last_played)
    }

    #[test]
    fn a_playback_counts_as_played_at_five_percent_and_saves_then() {
        let (mut app, commands) = first_frame_at(Entry::default(), Some(0.0), Some(1_000.0));
        assert_eq!(commands, Vec::new());
        app.set_position(Some(49.0));
        assert_eq!(tick_at(&mut app, 1_000), Vec::new());
        assert_eq!(played_and_stamp(&app), (false, None));

        app.set_position(Some(50.0));
        assert_eq!(tick_at(&mut app, 2_000), vec![Command::SaveProgress]);

        assert_eq!(played_and_stamp(&app), (true, Some(1_002_000)));
    }

    #[test]
    fn a_playback_counts_as_played_once() {
        let (mut app, _) = first_frame_at(Entry::default(), Some(0.0), Some(1_000.0));
        app.set_position(Some(50.0));
        assert_eq!(tick_at(&mut app, 1_000), vec![Command::SaveProgress]);
        app.set_position(Some(60.0));

        assert_eq!(tick_at(&mut app, 2_000), Vec::new());
        let _ = app.handle(Action::Back);

        assert_eq!(played_and_stamp(&app), (true, Some(1_001_000)));
    }

    #[test]
    fn a_stop_just_under_five_percent_never_counts_as_played() {
        let (mut app, _) = first_frame_at(Entry::default(), Some(49.0), Some(1_000.0));
        let _ = tick_at(&mut app, 30_000);

        let _ = app.handle(Action::Back);

        assert_eq!(played_and_stamp(&app), (false, None));
    }

    #[test]
    fn a_stop_at_five_percent_counts_as_played_before_its_tick() {
        let (mut app, _) = first_frame_at(Entry::default(), Some(0.0), Some(1_000.0));
        app.set_position(Some(50.0));

        let _ = app.handle(Action::Back);

        assert_eq!(played_and_stamp(&app), (true, Some(1_000_000)));
    }

    #[test]
    fn a_playback_resumed_past_five_percent_counts_as_played_at_its_first_frame() {
        let (app, commands) = first_frame_at(at_position(600), Some(595.0), Some(1_000.0));

        assert_eq!(commands, vec![Command::SaveProgress]);
        assert_eq!(played_and_stamp(&app), (true, Some(1_000_000)));
    }

    #[test]
    fn a_playback_without_a_duration_counts_as_played_at_its_first_frame() {
        let (app, commands) = first_frame_at(Entry::default(), None, None);

        assert_eq!(commands, vec![Command::SaveProgress]);
        assert_eq!(played_and_stamp(&app), (true, Some(1_000_000)));
    }

    #[test]
    fn the_end_of_the_file_counts_as_played_under_five_percent() {
        let (mut app, _) = first_frame_at(Entry::default(), Some(10.0), Some(1_000.0));

        let _ = app.playback_ended();

        assert_eq!(played_and_stamp(&app), (true, Some(1_000_000)));
    }

    #[test]
    fn a_playback_resumed_past_the_end_never_counts_as_played() {
        let (mut app, commands) = first_frame_at(at_position(1_000), Some(600.0), Some(600.0));
        assert_eq!(commands, Vec::new());
        let _ = tick_at(&mut app, 10_000);

        let _ = app.playback_ended();

        assert_eq!(played_and_stamp(&app), (false, None));
    }

    #[test]
    fn a_play_that_never_counts_as_played_keeps_last_played_and_next_up() {
        let mut app = show_of(3);
        let _ = app.handle(Action::Confirm);
        let second = Entry {
            last_played: Some(7),
            ..unfinished_entry()
        };
        app.set_progress(store_with(SECOND, second.clone()));
        let _ = app.handle(Action::Confirm);
        app.set_position(Some(40.0));
        app.set_duration(Some(DURATION));
        let _ = app.playback_started();

        let _ = app.handle(Action::Back);

        assert_eq!(played_and_stamp(&app), (false, None));
        assert_eq!(entry_of(&app, SECOND), second);
        assert_eq!(app.series_next_up(0), next_up_at(1));
    }

    #[test]
    fn a_play_that_never_counts_as_played_keeps_the_startup_series() {
        let mut app = scanned(&["Another/Another - 01.mkv", FIRST, SECOND]);
        let _ = app.handle(Action::Confirm);
        app.set_progress(store_with(
            FIRST,
            Entry {
                last_played: Some(7),
                ..Entry::default()
            },
        ));
        let _ = app.handle(Action::Confirm);
        assert_eq!(
            app.playing().map(|video| video.name.as_str()),
            Some("Another - 01.mkv")
        );
        app.set_position(Some(40.0));
        app.set_duration(Some(DURATION));
        let _ = app.playback_started();

        let _ = app.handle(Action::Back);

        assert_eq!(
            app.progress_snapshot().get("Another/Another - 01.mkv"),
            Some(&Entry {
                duration: Some(1_423),
                ..Entry::default()
            })
        );
        assert_eq!(app.most_recently_played_series(), Some(1));
    }

    #[test]
    fn back_mid_episode_saves_the_position_and_reports_the_stop() {
        let mut app = started_at(600.0);

        assert_eq!(
            app.handle(Action::Back),
            vec![
                Command::Stop,
                Command::SaveProgress,
                stopped_command(false, true, Some(600), Some(1_423)),
            ]
        );

        let entry = first_entry(&app);
        assert_eq!(entry.position, Some(600));
        assert_eq!(entry.duration, Some(1_423));
        assert!(!entry.watched);
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn back_near_the_start_clears_the_saved_position_and_reports_where_it_stopped() {
        let mut app = started_with(unfinished_entry(), Some(40.0), Some(DURATION));

        let commands = app.handle(Action::Back);

        assert_eq!(
            commands[2],
            stopped_command(false, false, Some(40), Some(1_423))
        );
        assert_eq!(first_entry(&app).position, None);
    }

    #[test]
    fn back_from_ninety_percent_marks_watched_and_clears_the_position() {
        let mut app = started_with(unfinished_entry(), Some(1_281.0), Some(DURATION));

        let commands = app.handle(Action::Back);

        assert_eq!(
            commands[2],
            stopped_command(true, false, Some(1_281), Some(1_423))
        );
        let entry = first_entry(&app);
        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn back_with_no_duration_leaves_the_progress_as_it_was() {
        let mut app = started_with(unfinished_entry(), Some(50.0), None);

        let commands = app.handle(Action::Back);

        assert_eq!(commands[2], stopped_command(false, true, Some(50), None));
        let entry = first_entry(&app);
        assert_eq!(entry.position, Some(900));
        assert_eq!(entry.duration, Some(1_423));
        assert!(!entry.watched);
    }

    #[test]
    fn a_rewatch_stopped_midway_is_watched_and_unfinished() {
        let watched = Entry {
            watched: true,
            ..Entry::default()
        };
        let mut app = started_with(watched, Some(600.0), Some(DURATION));

        let commands = app.handle(Action::Back);

        assert_eq!(
            commands[2],
            stopped_command(true, true, Some(600), Some(1_423))
        );
        let entry = first_entry(&app);
        assert!(entry.watched);
        assert_eq!(entry.position, Some(600));
    }

    #[test]
    fn a_rewatch_stopped_near_the_start_stays_watched() {
        let watched = Entry {
            watched: true,
            position: Some(900),
            ..Entry::default()
        };
        let mut app = started_with(watched, Some(10.0), Some(DURATION));

        let commands = app.handle(Action::Back);

        assert_eq!(
            commands[2],
            stopped_command(true, false, Some(10), Some(1_423))
        );
        let entry = first_entry(&app);
        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn the_end_marks_watched_wherever_the_last_position_was_and_reports_the_stop() {
        let mut app = started_with(unfinished_entry(), Some(1_000.0), Some(DURATION));

        assert_eq!(
            app.playback_ended(),
            vec![
                Command::Stop,
                Command::SaveProgress,
                stopped_command(true, false, Some(1_000), Some(1_423)),
            ]
        );

        let entry = first_entry(&app);
        assert!(entry.watched);
        assert_eq!(entry.position, None);
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn the_end_of_a_file_with_no_duration_still_marks_watched() {
        let mut app = started_with(Entry::default(), None, None);

        let commands = app.playback_ended();

        assert_eq!(commands[2], stopped_command(true, false, None, None));
        assert!(first_entry(&app).watched);
    }

    #[test]
    fn quit_during_a_started_playback_records_the_stop_before_quit_and_keeps_playing() {
        let mut app = started_at(600.0);

        assert_eq!(
            app.handle(Action::Quit),
            vec![
                Command::SaveProgress,
                stopped_command(false, true, Some(600), Some(1_423)),
                Command::Quit,
            ]
        );

        assert_eq!(first_entry(&app).position, Some(600));
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn a_second_quit_only_quits() {
        let mut app = started_at(600.0);
        let _ = app.handle(Action::Quit);
        app.set_position(Some(700.0));

        assert_eq!(app.handle(Action::Quit), vec![Command::Quit]);

        assert_eq!(first_entry(&app).position, Some(600));
    }

    #[test]
    fn the_end_of_the_session_records_the_stop_of_a_started_playback() {
        let mut app = started_at(600.0);

        assert_eq!(
            app.end_session(),
            vec![
                Command::SaveProgress,
                stopped_command(false, true, Some(600), Some(1_423)),
            ]
        );

        assert_eq!(first_entry(&app).position, Some(600));
    }

    #[test]
    fn the_end_of_the_session_records_the_stop_once() {
        let mut app = started_at(600.0);
        let _ = app.end_session();
        app.set_position(Some(1_281.0));

        assert_eq!(app.end_session(), Vec::new());

        let entry = first_entry(&app);
        assert_eq!(entry.position, Some(600));
        assert!(!entry.watched);
    }

    #[test]
    fn the_end_of_the_session_after_quit_records_nothing_more() {
        let mut app = started_at(600.0);
        let _ = app.handle(Action::Quit);
        app.set_position(Some(1_281.0));

        assert_eq!(app.end_session(), Vec::new());

        let entry = first_entry(&app);
        assert_eq!(entry.position, Some(600));
        assert!(!entry.watched);
    }

    #[test]
    fn the_end_of_the_session_before_the_first_frame_records_nothing() {
        let mut app = show_of(2);
        app.set_progress(store_with(FIRST, unfinished_entry()));
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        app.set_position(Some(40.0));
        app.set_duration(Some(DURATION));

        assert_eq!(app.end_session(), Vec::new());

        assert_eq!(first_entry(&app), unfinished_entry());
    }

    #[test]
    fn the_end_of_the_session_while_browsing_records_nothing() {
        let mut app = started_at(600.0);
        let _ = app.handle(Action::Back);

        assert_eq!(app.end_session(), Vec::new());
    }

    #[test]
    fn an_end_after_quit_records_nothing_more() {
        let mut app = started_at(600.0);
        let _ = app.handle(Action::Quit);

        assert_eq!(app.playback_ended(), vec![Command::Stop]);

        let entry = first_entry(&app);
        assert!(!entry.watched);
        assert_eq!(entry.position, Some(600));
    }

    #[test]
    fn quit_before_the_first_frame_only_quits() {
        let mut app = playing_first(2);
        app.set_position(Some(600.0));
        app.set_duration(Some(DURATION));

        assert_eq!(app.handle(Action::Quit), vec![Command::Quit]);

        assert!(app.progress_snapshot().is_empty());
    }

    #[test]
    fn back_before_the_first_frame_records_nothing() {
        let mut app = show_of(2);
        app.set_progress(store_with(FIRST, unfinished_entry()));
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        app.set_position(Some(40.0));
        app.set_duration(Some(DURATION));

        assert_eq!(app.handle(Action::Back), vec![Command::Stop]);

        assert_eq!(first_entry(&app), unfinished_entry());
    }

    #[test]
    fn a_failure_after_the_first_frame_records_the_stop_and_shows_the_error() {
        let mut app = started_at(600.0);

        assert_eq!(
            app.playback_failed("decoder lost"),
            vec![
                Command::Stop,
                Command::SaveProgress,
                stopped_command(false, true, Some(600), Some(1_423)),
            ]
        );

        assert_eq!(first_entry(&app).position, Some(600));
        assert_eq!(
            app.error(),
            Some("Could not play Show - 01.mkv: decoder lost")
        );
    }

    #[test]
    fn a_failure_before_the_first_frame_records_nothing() {
        let mut app = show_of(2);
        app.set_progress(store_with(FIRST, unfinished_entry()));
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        app.set_position(Some(40.0));

        assert_eq!(
            app.playback_failed("unsupported codec"),
            vec![Command::Stop]
        );

        assert_eq!(first_entry(&app), unfinished_entry());
    }

    #[test]
    fn a_stop_changes_only_the_played_entry() {
        let other = Entry {
            position: Some(100),
            last_played: Some(3),
            ..Entry::default()
        };
        let gone = Entry {
            watched: true,
            ..Entry::default()
        };
        let mut store = store_with("Show/Show - 02.mkv", other.clone());
        *store.entry_mut("Gone/Gone - 01.mkv") = gone.clone();
        let mut app = show_of(2);
        app.set_progress(store);
        let _ = play_first_episode(&mut app);
        let _ = app.playback_started();
        app.set_position(Some(600.0));
        app.set_duration(Some(DURATION));

        let _ = app.handle(Action::Back);

        let store = app.progress_snapshot();
        assert_eq!(store.get("Show/Show - 02.mkv"), Some(&other));
        assert_eq!(store.get("Gone/Gone - 01.mkv"), Some(&gone));
        assert_eq!(store.len(), 3);
    }

    #[test]
    fn a_stop_keeps_the_stamp_of_the_first_frame() {
        let mut app = started_at(600.0);
        let stamp = last_played(&app, FIRST);
        let _ = app.tick(Duration::from_secs(30));

        let _ = app.handle(Action::Back);

        assert!(stamp.is_some());
        assert_eq!(last_played(&app, FIRST), stamp);
    }

    #[test]
    fn a_stop_rounds_the_times_down_to_whole_seconds() {
        let mut app = started_with(Entry::default(), Some(599.9), Some(1_422.9));

        let commands = app.handle(Action::Back);

        assert_eq!(
            commands[2],
            stopped_command(false, true, Some(599), Some(1_422))
        );
    }

    #[test]
    fn a_stop_reports_a_time_that_is_not_a_point_in_the_file_as_unknown() {
        let mut app = started_with(Entry::default(), Some(f64::NAN), Some(-1.0));

        let commands = app.handle(Action::Back);

        assert_eq!(commands[2], stopped_command(false, false, None, None));
        assert_eq!(first_entry(&app).position, None);
    }

    #[test]
    fn back_while_paused_records_the_stop_before_the_subtitles_return() {
        let mut app = started_at(600.0);
        let _ = press_pause(&mut app);

        assert_eq!(
            app.handle(Action::Back),
            vec![
                Command::Stop,
                Command::SaveProgress,
                stopped_command(false, true, Some(600), Some(1_423)),
                Command::SubtitlePosition(crate::app::USUAL_SUBTITLE_POSITION),
            ]
        );
    }

    #[test]
    fn an_end_after_back_records_nothing_more() {
        let mut app = started_at(600.0);
        let _ = app.handle(Action::Back);

        assert_eq!(app.playback_ended(), Vec::new());

        let entry = first_entry(&app);
        assert!(!entry.watched);
        assert_eq!(entry.position, Some(600));
    }

    fn tick_at(app: &mut App, millis: u64) -> Vec<Command> {
        app.tick(Duration::from_millis(millis))
    }

    fn lowered_subtitles() -> Command {
        Command::SubtitlePosition(crate::app::USUAL_SUBTITLE_POSITION)
    }

    #[test]
    fn a_tick_saves_a_started_playback_ten_seconds_after_its_first_frame() {
        let mut app = started_at(600.0);

        assert_eq!(tick_at(&mut app, 9_999), Vec::new());
        assert_eq!(first_entry(&app).position, None);

        assert_eq!(tick_at(&mut app, 10_000), vec![Command::SaveProgress]);

        let entry = first_entry(&app);
        assert_eq!(entry.position, Some(600));
        assert_eq!(entry.duration, Some(1_423));
        assert!(!entry.watched);
    }

    #[test]
    fn each_timed_save_starts_the_ten_seconds_again() {
        let mut app = started_at(600.0);
        let _ = tick_at(&mut app, 10_000);

        assert_eq!(tick_at(&mut app, 19_999), Vec::new());
        assert_eq!(tick_at(&mut app, 20_000), vec![Command::SaveProgress]);
        assert_eq!(tick_at(&mut app, 29_999), Vec::new());
    }

    #[test]
    fn the_ten_seconds_count_from_the_first_frame_not_from_the_start_of_the_load() {
        let mut app = playing_first(2);
        let _ = tick_at(&mut app, 30_000);
        let _ = app.playback_started();
        app.set_position(Some(600.0));
        app.set_duration(Some(DURATION));

        assert_eq!(tick_at(&mut app, 39_999), Vec::new());
        assert_eq!(tick_at(&mut app, 40_000), vec![Command::SaveProgress]);
    }

    #[test]
    fn a_timed_save_applies_the_thresholds_at_the_position() {
        let mut app = started_with(unfinished_entry(), Some(40.0), Some(DURATION));

        let _ = tick_at(&mut app, 10_000);

        let entry = first_entry(&app);
        assert_eq!(entry.position, None);
        assert!(!entry.watched);
    }

    #[test]
    fn a_timed_save_keeps_the_stamp_and_asks_for_no_stop_line() {
        let mut app = started_at(600.0);
        let stamp = last_played(&app, FIRST);

        let commands = tick_at(&mut app, 10_000);

        assert_eq!(commands, vec![Command::SaveProgress]);
        assert_eq!(last_played(&app, FIRST), stamp);
    }

    #[test]
    fn a_tick_saves_nothing_before_the_first_frame() {
        let mut app = playing_first(2);
        app.set_position(Some(600.0));
        app.set_duration(Some(DURATION));

        assert_eq!(tick_at(&mut app, 60_000), Vec::new());

        assert!(app.progress_snapshot().is_empty());
    }

    #[test]
    fn a_tick_saves_nothing_outside_playback() {
        let mut app = show_of(2);

        assert_eq!(tick_at(&mut app, 60_000), Vec::new());

        assert!(app.progress_snapshot().is_empty());
    }

    #[test]
    fn a_tick_saves_nothing_after_playback_ended() {
        let mut app = started_at(600.0);
        let _ = app.handle(Action::Back);

        assert_eq!(tick_at(&mut app, 60_000), Vec::new());
    }

    #[test]
    fn a_tick_does_not_save_a_paused_playback() {
        let mut app = started_at(600.0);
        let _ = press_pause(&mut app);

        assert_eq!(tick_at(&mut app, 60_000), Vec::new());
    }

    #[test]
    fn pausing_a_started_playback_saves_the_position_after_the_pause() {
        let mut app = started_at(600.0);

        assert_eq!(
            press_pause(&mut app),
            vec![
                lowered_subtitles(),
                Command::Pause(true),
                Command::SaveProgress,
            ]
        );

        assert_eq!(first_entry(&app).position, Some(600));
    }

    #[test]
    fn pausing_with_a_double_tap_saves_the_position() {
        let mut app = started_at(600.0);
        let _ = app.handle(Action::TapVideo(Duration::from_millis(1_000)));

        let commands = app.handle(Action::TapVideo(Duration::from_millis(1_100)));

        assert_eq!(
            commands,
            vec![
                Command::Pause(true),
                Command::SaveProgress,
                lowered_subtitles()
            ]
        );
        assert_eq!(first_entry(&app).position, Some(600));
    }

    #[test]
    fn resuming_saves_nothing() {
        let mut app = started_at(600.0);
        let _ = press_pause(&mut app);

        assert_eq!(app.handle(Action::Confirm), vec![Command::Pause(false)]);
    }

    #[test]
    fn pausing_before_the_first_frame_saves_nothing() {
        let mut app = playing_first(2);
        app.set_position(Some(600.0));
        app.set_duration(Some(DURATION));

        let commands = press_pause(&mut app);

        assert_eq!(commands, vec![lowered_subtitles(), Command::Pause(true)]);
        assert!(app.progress_snapshot().is_empty());
    }

    #[test]
    fn pausing_applies_the_thresholds_at_the_position() {
        let mut near_the_start = started_with(unfinished_entry(), Some(40.0), Some(DURATION));
        let _ = press_pause(&mut near_the_start);
        assert_eq!(first_entry(&near_the_start).position, None);
        assert!(!first_entry(&near_the_start).watched);

        let mut near_the_end = started_with(unfinished_entry(), Some(1_281.0), Some(DURATION));
        let _ = press_pause(&mut near_the_end);
        assert_eq!(first_entry(&near_the_end).position, None);
        assert!(first_entry(&near_the_end).watched);
    }

    #[test]
    fn pausing_asks_for_no_stop_line() {
        let mut app = started_at(600.0);

        let commands = press_pause(&mut app);

        assert!(
            commands
                .iter()
                .all(|command| !matches!(command, Command::ProgressStopped(_))),
            "{commands:?}"
        );
    }

    #[test]
    fn a_pause_save_starts_the_ten_seconds_again() {
        let mut app = started_at(600.0);
        let _ = tick_at(&mut app, 5_000);
        let _ = press_pause(&mut app);
        let _ = app.handle(Action::Confirm);
        assert_eq!(tick_at(&mut app, 10_000), vec![lowered_subtitles()]);

        assert_eq!(tick_at(&mut app, 14_999), Vec::new());
        assert_eq!(tick_at(&mut app, 15_000), vec![Command::SaveProgress]);
    }

    #[test]
    fn reaching_ninety_percent_marks_watched_at_the_next_tick() {
        let mut app = started_at(1_000.0);
        assert_eq!(tick_at(&mut app, 1_000), Vec::new());
        app.set_position(Some(1_281.0));

        assert_eq!(tick_at(&mut app, 2_000), vec![Command::SaveProgress]);

        let entry = first_entry(&app);
        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn just_under_ninety_percent_waits_for_the_ten_seconds() {
        let mut app = started_at(1_000.0);
        app.set_position(Some(1_280.0));

        assert_eq!(tick_at(&mut app, 1_000), Vec::new());
        assert!(!first_entry(&app).watched);

        assert_eq!(tick_at(&mut app, 10_000), vec![Command::SaveProgress]);
        assert_eq!(first_entry(&app).position, Some(1_280));
        assert!(!first_entry(&app).watched);
    }

    #[test]
    fn the_watched_point_saves_once_and_then_the_ten_seconds_rule_applies() {
        let mut app = started_at(1_281.0);
        assert_eq!(tick_at(&mut app, 1_000), vec![Command::SaveProgress]);

        assert_eq!(tick_at(&mut app, 2_000), Vec::new());
        assert_eq!(tick_at(&mut app, 10_999), Vec::new());
        assert_eq!(tick_at(&mut app, 11_000), vec![Command::SaveProgress]);
    }

    #[test]
    fn a_tick_marks_two_hours_watched_from_1_55_00_not_1_50_00() {
        let mut app = started_with(Entry::default(), Some(6_600.0), Some(7_200.0));

        assert_eq!(tick_at(&mut app, 1_000), Vec::new());
        assert!(!first_entry(&app).watched);

        app.set_position(Some(6_900.0));
        assert_eq!(tick_at(&mut app, 2_000), vec![Command::SaveProgress]);
        assert!(first_entry(&app).watched);
    }

    #[test]
    fn the_watched_point_needs_a_known_duration() {
        let mut app = started_with(Entry::default(), Some(1_281.0), None);

        assert_eq!(tick_at(&mut app, 1_000), Vec::new());
    }

    #[test]
    fn a_pause_at_the_watched_point_leaves_no_second_save_for_it() {
        let mut app = started_at(1_281.0);
        let _ = press_pause(&mut app);
        assert!(first_entry(&app).watched);
        let _ = app.handle(Action::Confirm);

        assert_eq!(tick_at(&mut app, 1_000), Vec::new());
    }

    #[test]
    fn a_seek_to_the_watched_point_while_paused_saves_at_the_next_tick() {
        let mut app = started_at(600.0);
        let _ = press_pause(&mut app);
        app.set_position(Some(1_281.0));

        assert_eq!(tick_at(&mut app, 1_000), vec![Command::SaveProgress]);

        assert!(first_entry(&app).watched);
    }

    #[test]
    fn a_tick_that_saves_and_hides_the_osd_returns_the_save_first() {
        let mut app = started_at(600.0);
        let _ = press_pause(&mut app);
        app.set_position(Some(1_281.0));

        assert_eq!(
            tick_at(&mut app, 300_000),
            vec![Command::SaveProgress, lowered_subtitles()]
        );
    }

    #[test]
    fn each_playback_saves_at_its_own_watched_point() {
        let mut app = started_at(1_281.0);
        assert_eq!(tick_at(&mut app, 1_000), vec![Command::SaveProgress]);
        let _ = app.handle(Action::Back);
        let _ = app.handle(Action::Confirm);
        let _ = app.playback_started();
        app.set_position(Some(1_281.0));
        app.set_duration(Some(DURATION));

        assert_eq!(tick_at(&mut app, 2_000), vec![Command::SaveProgress]);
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
        let _ = play_first_episode(&mut app);

        let _ = app.playback_started();

        assert_eq!(last_played(&app, FIRST), Some(5_001));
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
        let _ = app.handle(Action::Confirm);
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

    fn first_episode() -> PathBuf {
        PathBuf::from("/media/Show/Show - 01.mkv")
    }

    /// What A on the first episode, with `entry` stored for it, sends to the player.
    fn play_with(entry: Entry) -> Vec<Command> {
        let mut app = show_of(2);
        app.set_progress(store_with(FIRST, entry));
        play_first_episode(&mut app)
    }

    fn at_position(position: u32) -> Entry {
        Entry {
            position: Some(position),
            ..Entry::default()
        }
    }

    #[test]
    fn a_position_under_the_rewind_plays_from_the_start() {
        assert_eq!(
            play_with(at_position(3)),
            vec![Command::Play(first_episode(), None)]
        );
    }

    #[test]
    fn a_normal_position_plays_five_seconds_before_it() {
        assert_eq!(
            play_with(at_position(754)),
            vec![Command::Play(first_episode(), Some(749))]
        );
    }

    #[test]
    fn a_watched_episode_with_no_position_plays_from_the_start() {
        let watched = Entry {
            watched: true,
            ..Entry::default()
        };

        assert_eq!(
            play_with(watched),
            vec![Command::Play(first_episode(), None)]
        );
    }

    #[test]
    fn a_watched_and_unfinished_episode_resumes() {
        let rewatch = Entry {
            watched: true,
            position: Some(600),
            ..Entry::default()
        };

        assert_eq!(
            play_with(rewatch),
            vec![Command::Play(first_episode(), Some(595))]
        );
    }

    #[test]
    fn an_episode_with_no_entry_plays_from_the_start() {
        let mut app = show_of(2);
        let _ = app.handle(Action::Confirm);
        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::Play(first_episode(), None)]
        );
    }

    #[test]
    fn a_resume_starts_from_the_entry_of_the_played_episode_only() {
        let mut app = show_of(2);
        app.set_progress(store_with("Show/Show - 02.mkv", at_position(754)));

        assert_eq!(
            play_first_episode(&mut app),
            vec![Command::Play(first_episode(), None)]
        );
    }

    fn resumed_from(entry: Entry) -> Option<u32> {
        let mut app = show_of(2);
        app.set_progress(store_with(FIRST, entry));
        let _ = play_first_episode(&mut app);
        app.playback.as_ref().unwrap().resumed_from
    }

    #[test]
    fn a_playback_keeps_the_saved_position_it_resumed_from() {
        assert_eq!(resumed_from(at_position(754)), Some(754));
    }

    #[test]
    fn a_playback_keeps_a_saved_position_under_the_rewind_too() {
        assert_eq!(resumed_from(at_position(3)), Some(3));
    }

    #[test]
    fn a_playback_without_a_saved_position_resumed_from_nothing() {
        assert_eq!(resumed_from(Entry::default()), None);
    }

    /// The first episode saved at `saved` seconds, played again as a file of `duration` seconds
    /// that has shown its first frame and sits at its end.
    fn replaced_file(saved: u32, duration: f64) -> App {
        let entry = Entry {
            position: Some(saved),
            duration: Some(1_423),
            ..Entry::default()
        };
        let mut app = show_of(2);
        app.set_progress(store_with(FIRST, entry));
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        let _ = app.playback_started();
        app.set_duration(Some(duration));
        app.set_position(Some(duration));
        app
    }

    #[test]
    fn a_position_past_the_end_plays_from_the_start() {
        let mut app = replaced_file(1_000, 600.0);

        assert_eq!(
            app.playback_ended(),
            vec![Command::SaveProgress, Command::Play(first_episode(), None)]
        );

        let entry = first_entry(&app);
        assert_eq!(entry.position, None);
        assert!(!entry.watched);
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn a_position_at_the_end_plays_from_the_start() {
        let mut app = replaced_file(600, 600.0);

        assert_eq!(
            app.playback_ended(),
            vec![Command::SaveProgress, Command::Play(first_episode(), None)]
        );
    }

    #[test]
    fn a_position_just_under_the_end_ends_as_usual() {
        let mut app = replaced_file(599, 600.0);

        let commands = app.playback_ended();

        assert_eq!(commands[0], Command::Stop);
        assert!(first_entry(&app).watched);
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn a_file_of_unknown_length_ends_as_usual_after_a_resume() {
        let mut app = replaced_file(1_000, 600.0);
        app.set_duration(None);

        let commands = app.playback_ended();

        assert_eq!(commands[0], Command::Stop);
        assert!(first_entry(&app).watched);
    }

    #[test]
    fn a_restart_keeps_the_watched_state_it_found() {
        let mut app = replaced_file(1_000, 600.0);
        Arc::make_mut(&mut app.progress).entry_mut(FIRST).watched = true;

        let _ = app.playback_ended();

        let entry = first_entry(&app);
        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn a_restart_before_the_first_frame_still_drops_the_position() {
        let mut app = show_of(2);
        app.set_progress(store_with(FIRST, at_position(1_000)));
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        app.set_duration(Some(600.0));

        assert_eq!(
            app.playback_ended(),
            vec![Command::SaveProgress, Command::Play(first_episode(), None)]
        );

        assert_eq!(first_entry(&app).position, None);
    }

    #[test]
    fn a_restart_starts_a_new_playback_that_ends_as_usual() {
        let mut app = replaced_file(1_000, 600.0);
        let _ = app.playback_ended();

        assert_eq!(app.playback_started(), vec![Command::SaveProgress]);
        app.set_duration(Some(600.0));
        app.set_position(Some(590.0));
        let commands = app.playback_ended();

        assert_eq!(
            commands,
            vec![
                Command::Stop,
                Command::SaveProgress,
                stopped_command(true, false, Some(590), Some(600)),
            ]
        );
        assert!(first_entry(&app).watched);
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn a_save_that_dropped_the_position_does_not_stop_the_restart() {
        let mut app = replaced_file(1_000, 600.0);
        let _ = tick_at(&mut app, 10_000);
        assert_eq!(first_entry(&app).position, None);

        assert_eq!(
            app.playback_ended(),
            vec![Command::SaveProgress, Command::Play(first_episode(), None)]
        );
    }

    #[test]
    fn a_timed_save_at_the_end_of_a_replaced_file_only_drops_the_position() {
        let mut app = replaced_file(1_000, 600.0);

        assert_eq!(tick_at(&mut app, 10_000), vec![Command::SaveProgress]);

        let entry = first_entry(&app);
        assert_eq!(entry.position, None);
        assert!(!entry.watched);
    }

    #[test]
    fn pausing_at_the_end_of_a_replaced_file_only_drops_the_position() {
        let mut app = replaced_file(1_000, 600.0);

        assert_eq!(
            press_pause(&mut app),
            vec![
                lowered_subtitles(),
                Command::Pause(true),
                Command::SaveProgress,
            ]
        );

        let entry = first_entry(&app);
        assert_eq!(entry.position, None);
        assert!(!entry.watched);
    }

    #[test]
    fn back_at_the_end_of_a_replaced_file_only_drops_the_position() {
        let mut app = replaced_file(1_000, 600.0);

        assert_eq!(
            app.handle(Action::Back),
            vec![
                Command::Stop,
                Command::SaveProgress,
                stopped_command(false, false, Some(600), Some(600)),
            ]
        );

        let entry = first_entry(&app);
        assert_eq!(entry.position, None);
        assert!(!entry.watched);
    }

    /// Series `Show` with two seasons of two episodes each, focused on its tile.
    fn two_seasons() -> App {
        scanned(&[
            "Show/Season 1/Show - 01.mkv",
            "Show/Season 1/Show - 02.mkv",
            "Show/Season 2/Show - 01.mkv",
            "Show/Season 2/Show - 02.mkv",
        ])
    }

    /// Plays card `card` of season `season` of `app`, reached through the pills, and shows its
    /// first frame.
    fn playing_in_season(mut app: App, season: usize, card: usize) -> App {
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Up);
        for _ in 0..season {
            let _ = app.handle(Action::Right);
        }
        let _ = app.handle(Action::Down);
        for _ in 0..card {
            let _ = app.handle(Action::Down);
        }
        let _ = app.handle(Action::Confirm);
        assert_eq!(app.screen(), Screen::Playing);
        let _ = app.playback_started();
        app
    }

    #[test]
    fn the_end_of_a_seasons_last_episode_focuses_next_up_in_the_next_season() {
        let mut app = playing_in_season(two_seasons(), 0, 1);

        let _ = app.playback_ended();

        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn the_end_of_the_series_last_episode_focuses_its_first_episode() {
        let mut app = playing_in_season(two_seasons(), 1, 1);

        let _ = app.playback_ended();

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn the_end_of_an_episode_focuses_the_card_after_it_in_its_season() {
        let mut app = playing_in_season(two_seasons(), 0, 0);

        let _ = app.playback_ended();

        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn the_end_of_the_series_last_episode_scrolls_the_grid_back_to_the_first_episode() {
        let mut app = scanned(&[
            "Show/Show - 01.mkv",
            "Show/Show - 02.mkv",
            "Show/Show - 03.mkv",
            "Show/Show - 04.mkv",
            "Show/Show - 05.mkv",
            "Show/Show - 06.mkv",
        ]);
        app.set_layout(Layout {
            tiles: 1,
            columns: 2,
            rows: 1,
        });
        for action in [Action::Confirm, Action::Down, Action::Down, Action::Right] {
            let _ = app.handle(action);
        }
        assert_eq!((app.card(), app.first_row()), (Some(5), 2));
        let _ = app.handle(Action::Confirm);
        let _ = app.playback_started();

        let _ = app.playback_ended();

        assert_eq!((app.card(), app.first_row()), (Some(0), 0));
    }

    #[test]
    fn the_end_of_an_episode_that_showed_no_frame_focuses_next_up_from_earlier_progress() {
        let mut app = two_seasons();
        app.set_progress(store_with(
            "Show/Season 2/Show - 02.mkv",
            Entry {
                position: Some(300),
                last_played: Some(5),
                ..Entry::default()
            },
        ));
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::TapSeason(0));
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);
        assert_eq!(
            (app.screen(), app.selected_season()),
            (Screen::Playing, Some(0))
        );

        let _ = app.playback_ended();

        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(1));
    }

    /// 24 minutes, whose watched point is 21:36.
    const TWENTY_FOUR_MINUTES: f64 = 1_440.0;
    const TWO_HOURS: f64 = 7_200.0;

    /// Stops `app`'s playback with Back at `position` of `duration`.
    fn back_at(app: &mut App, position: f64, duration: f64) {
        app.set_position(Some(position));
        app.set_duration(Some(duration));
        let _ = app.handle(Action::Back);
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn back_at_the_watched_point_focuses_next_up() {
        let mut app = playing_in_season(two_seasons(), 0, 1);

        back_at(&mut app, 1_296.0, TWENTY_FOUR_MINUTES);

        assert!(app.progress_of(1).unwrap().watched);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn back_at_the_watched_point_scrolls_next_up_into_view() {
        let mut app = show_of(3);
        app.set_layout(Layout {
            tiles: 1,
            columns: 1,
            rows: 1,
        });
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        let _ = app.playback_started();

        back_at(&mut app, 1_300.0, TWENTY_FOUR_MINUTES);

        assert_eq!((app.card(), app.first_row()), (Some(1), 1));
    }

    #[test]
    fn back_just_before_the_watched_point_keeps_the_played_card_focused() {
        let mut app = playing_in_season(two_seasons(), 0, 1);

        back_at(&mut app, 1_295.0, TWENTY_FOUR_MINUTES);

        let entry = app.progress_of(1).unwrap();
        assert!(!entry.watched);
        assert_eq!(entry.position, Some(1_295));
        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn back_past_ninety_percent_of_two_hours_keeps_the_played_card_focused() {
        let mut app = playing_in_season(two_seasons(), 0, 0);

        back_at(&mut app, 6_600.0, TWO_HOURS);

        let entry = app.progress_of(0).unwrap();
        assert!(!entry.watched);
        assert_eq!(entry.position, Some(6_600));
        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn back_under_five_percent_keeps_the_played_card_focused() {
        let mut app = show_of(3);
        let _ = app.handle(Action::Confirm);
        app.set_progress(store_with(
            SECOND,
            Entry {
                last_played: Some(7),
                ..unfinished_entry()
            },
        ));
        let _ = app.handle(Action::Confirm);
        app.set_position(Some(40.0));
        app.set_duration(Some(DURATION));
        let _ = app.playback_started();

        let _ = app.handle(Action::Back);

        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(0)));
        assert_eq!(app.series_next_up(0), next_up_at(1));
    }

    #[test]
    fn back_without_a_duration_keeps_the_played_card_focused() {
        let watched = Entry {
            watched: true,
            ..Entry::default()
        };
        let mut app = started_with(watched, Some(600.0), None);

        let _ = app.handle(Action::Back);

        assert_eq!(app.screen(), Screen::Browse);
        assert!(first_entry(&app).watched);
        assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(0)));
        assert_eq!(app.series_next_up(0), next_up_at(1));
    }

    #[test]
    fn back_at_the_watched_point_of_a_file_resumed_past_its_end_keeps_its_card_focused() {
        let mut store = store_with(FIRST, unfinished_entry());
        *store.entry_mut("Show/Show - 02.mkv") = Entry {
            position: Some(2_000),
            played: true,
            last_played: Some(5),
            ..Entry::default()
        };
        let mut app = grid_on(2, 0);
        app.set_progress(store);
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);
        app.set_duration(Some(TWENTY_FOUR_MINUTES));
        let _ = app.playback_started();

        back_at(&mut app, TWENTY_FOUR_MINUTES, TWENTY_FOUR_MINUTES);

        assert!(!app.progress_of(1).unwrap().watched);
        assert_eq!(
            app.series_next_up(0),
            Some(NextUp {
                season: 0,
                episode: 0
            })
        );
        assert_eq!(app.card(), Some(1));
    }

    const AKIRA: &str = "Akira (1988).mkv";
    const PAPRIKA: &str = "Paprika (2006).mkv";

    /// Three loose films, which a films shelf shows as the film series Akira, Paprika and Perfect
    /// Blue, with the focus on the tile `tile`.
    fn films_on(tile: usize) -> App {
        let mut app = scanned(&[AKIRA, PAPRIKA, "Perfect Blue (1997).mkv"]);
        app.set_layout(Layout {
            tiles: 3,
            columns: 1,
            rows: 1,
        });
        for _ in 0..tile {
            let _ = app.handle(Action::Right);
        }
        assert_eq!(app.selected_series(), Some(tile));
        assert_eq!((app.zone(), app.card()), (Some(Zone::Series), None));
        app
    }

    /// `films_on(tile)`, playing its film after its first frame.
    fn playing_film(tile: usize) -> App {
        let mut app = films_on(tile);
        let _ = app.handle(Action::Confirm);
        let _ = app.playback_started();
        app
    }

    /// Asserts that the focus is on the tile `tile` of `films_on`, with no page open.
    fn assert_on_film_tile(app: &App, tile: usize) {
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.selected_series(), Some(tile));
        assert_eq!((app.zone(), app.card()), (Some(Zone::Series), None));
    }

    /// The meta and the check of tile `index` as the browse screen draws it.
    fn tile_of(app: &App, index: usize) -> (String, bool) {
        let tile = app.tiles().remove(index);
        (tile.meta, tile.watched)
    }

    #[test]
    fn a_on_a_film_tile_plays_its_film_and_keeps_the_tile_focused() {
        let mut app = films_on(1);

        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::Play(PathBuf::from("/media").join(PAPRIKA), None)]
        );

        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(
            app.playing().map(|video| video.name.as_str()),
            Some(PAPRIKA)
        );
        assert_eq!(app.selected_series(), Some(1));
        assert_eq!((app.zone(), app.card()), (Some(Zone::Series), None));
    }

    #[test]
    fn a_on_a_film_tile_resumes_its_film_where_it_stopped() {
        let mut app = films_on(1);
        app.set_progress(store_with(PAPRIKA, at_position(754)));

        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::Play(
                PathBuf::from("/media").join(PAPRIKA),
                Some(749)
            )]
        );
    }

    #[test]
    fn the_end_of_a_film_keeps_its_tile_focused() {
        let mut app = playing_film(0);

        let _ = app.playback_ended();

        assert!(app.progress_of(0).unwrap().watched);
        assert_on_film_tile(&app, 0);
    }

    #[test]
    fn back_before_the_watched_point_of_a_film_keeps_its_tile_focused() {
        let mut app = playing_film(2);

        back_at(&mut app, 3_000.0, TWO_HOURS);

        assert!(!app.progress_of(2).unwrap().watched);
        assert_on_film_tile(&app, 2);
    }

    #[test]
    fn a_film_that_fails_to_play_keeps_its_tile_focused_and_shows_why() {
        let mut app = films_on(1);
        let _ = app.handle(Action::Confirm);

        let _ = app.playback_failed("loading failed");

        assert_eq!(
            app.error(),
            Some("Could not play Paprika (2006).mkv: loading failed")
        );
        assert_on_film_tile(&app, 1);
    }

    #[test]
    fn a_film_tile_keeps_its_year_as_films_play() {
        let mut app = playing_film(0);
        assert!(app.progress_of(0).unwrap().played);
        assert_eq!(tile_of(&app, 0), ("1988".to_owned(), false), "played");

        let _ = app.playback_ended();
        assert!(app.progress_of(0).unwrap().watched);
        assert_eq!(tile_of(&app, 0), ("1988".to_owned(), false), "watched");

        let mut app = playing_film(1);
        back_at(&mut app, 3_000.0, TWO_HOURS);
        assert_eq!(app.progress_of(1).unwrap().position, Some(3_000));
        assert_eq!(tile_of(&app, 1), ("2006".to_owned(), false), "unfinished");
    }

    #[test]
    fn back_past_the_watched_point_of_a_film_keeps_its_tile_focused() {
        let mut app = playing_film(1);

        back_at(&mut app, 7_000.0, TWO_HOURS);

        assert!(app.progress_of(1).unwrap().watched);
        assert_on_film_tile(&app, 1);
    }

    #[test]
    fn a_film_series_has_no_next_up() {
        let mut app = playing_film(1);

        let _ = app.playback_ended();

        assert!(app.progress_of(1).unwrap().watched);
        assert_eq!(app.series_next_up(1), None);
    }

    #[test]
    fn a_lone_video_series_of_a_series_shelf_has_a_next_up() {
        let mut app = scanned(&[
            "Lone/Lone - 01.mkv",
            "Show/Season 1/Show - 01.mkv",
            "Show/Season 1/Show - 02.mkv",
        ]);
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        let _ = app.playback_started();
        assert_eq!(
            app.playing().map(|video| video.name.as_str()),
            Some("Lone - 01.mkv")
        );

        let _ = app.playback_ended();

        assert!(app.progress_of(0).unwrap().watched);
        assert_eq!(
            app.series_next_up(0),
            Some(NextUp {
                season: 0,
                episode: 0
            })
        );
    }

    const SECOND: &str = "Show/Show - 02.mkv";

    /// `show_of(episodes)` with its grid focused on card `card`.
    fn grid_on(episodes: usize, card: usize) -> App {
        let mut app = show_of(episodes);
        let _ = app.handle(Action::Confirm);
        for _ in 0..card {
            let _ = app.handle(Action::Down);
        }
        assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(card)));
        app
    }

    fn marked(mark: Mark) -> Vec<Command> {
        vec![Command::SaveProgress, Command::ProgressMarked(mark)]
    }

    fn entry_of(app: &App, key: &str) -> Entry {
        app.progress_snapshot().get(key).cloned().unwrap()
    }

    #[test]
    fn toggling_a_new_card_marks_it_watched_and_reports_the_mark() {
        let mut app = grid_on(3, 1);

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Watched));

        let entry = entry_of(&app, SECOND);
        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn toggling_an_unfinished_card_marks_it_watched_and_clears_its_position() {
        let mut app = grid_on(3, 1);
        app.set_progress(store_with(SECOND, unfinished_entry()));

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Watched));

        let entry = entry_of(&app, SECOND);
        assert!(entry.watched);
        assert_eq!(entry.position, None);
        assert_eq!(entry.duration, Some(1_423));
    }

    #[test]
    fn toggling_a_watched_card_makes_it_new_again() {
        let mut app = grid_on(3, 1);
        app.set_progress(store_with(
            SECOND,
            Entry {
                duration: Some(1_423),
                watched: true,
                last_played: Some(7),
                ..Entry::default()
            },
        ));

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Unwatched));

        let entry = entry_of(&app, SECOND);
        assert!(!entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn toggling_a_watched_and_unfinished_card_clears_both() {
        let mut app = grid_on(3, 1);
        app.set_progress(store_with(
            SECOND,
            Entry {
                watched: true,
                ..unfinished_entry()
            },
        ));

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Unwatched));

        let entry = entry_of(&app, SECOND);
        assert!(!entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn toggling_twice_marks_watched_then_new_again() {
        let mut app = grid_on(3, 1);

        let first = app.handle(Action::ToggleWatched);
        let second = app.handle(Action::ToggleWatched);

        assert_eq!(first, marked(Mark::Watched));
        assert_eq!(second, marked(Mark::Unwatched));
        assert!(!entry_of(&app, SECOND).watched);
    }

    #[test]
    fn marking_watched_stamps_last_played_from_the_wall_clock() {
        let mut app = grid_on(3, 1);
        app.set_wall_clock(1_000_000);
        let _ = app.tick(Duration::from_millis(2_500));

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(last_played(&app, SECOND), Some(1_002_500));
    }

    #[test]
    fn marking_watched_stamps_after_the_newest_stamp_when_the_clock_is_behind() {
        let mut app = grid_on(3, 1);
        app.set_progress(store_with(
            FIRST,
            Entry {
                last_played: Some(9_000),
                ..Entry::default()
            },
        ));
        app.set_wall_clock(1_000);

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(last_played(&app, SECOND), Some(9_001));
    }

    #[test]
    fn marking_watched_makes_the_card_next_ups_last_played() {
        let mut app = grid_on(3, 1);

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(
            app.series_next_up(0),
            Some(NextUp {
                season: 0,
                episode: 2
            })
        );
    }

    const THIRD: &str = "Show/Show - 03.mkv";

    #[expect(
        clippy::unnecessary_wraps,
        reason = "debt: return the `NextUp` unwrapped"
    )]
    fn next_up_at(episode: usize) -> Option<NextUp> {
        Some(NextUp { season: 0, episode })
    }

    #[test]
    fn marking_an_episode_before_next_up_keeps_next_up_and_the_focus() {
        let mut app = grid_on(4, 1);
        let third = Entry {
            last_played: Some(7),
            ..unfinished_entry()
        };
        app.set_progress(store_with(THIRD, third.clone()));
        app.set_wall_clock(5_000);

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Watched));

        let second = entry_of(&app, SECOND);
        assert!(second.watched);
        assert_eq!(second.last_played, None);
        assert_eq!(entry_of(&app, THIRD), third);
        assert_eq!(app.series_next_up(0), next_up_at(2));
        assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(1)));
    }

    #[test]
    fn marking_an_episode_before_next_up_keeps_its_own_older_stamp() {
        let mut app = grid_on(4, 1);
        let mut store = store_with(
            SECOND,
            Entry {
                played: false,
                last_played: Some(3),
                ..unfinished_entry()
            },
        );
        store.entry_mut(THIRD).last_played = Some(7);
        app.set_progress(store);
        app.set_wall_clock(5_000);

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(last_played(&app, SECOND), Some(3));
        assert_eq!(app.series_next_up(0), next_up_at(2));
    }

    #[test]
    fn marking_next_up_moves_next_up_past_it() {
        let mut app = grid_on(4, 1);
        app.set_progress(store_with(
            SECOND,
            Entry {
                last_played: Some(7),
                ..unfinished_entry()
            },
        ));
        app.set_wall_clock(5_000);

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(last_played(&app, SECOND), Some(5_000));
        assert_eq!(app.series_next_up(0), next_up_at(2));
    }

    #[test]
    fn marking_an_episode_after_next_up_moves_next_up_past_it() {
        let mut app = grid_on(4, 2);
        app.set_progress(store_with(
            FIRST,
            Entry {
                last_played: Some(7),
                ..unfinished_entry()
            },
        ));
        app.set_wall_clock(5_000);

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(last_played(&app, THIRD), Some(5_000));
        assert_eq!(app.series_next_up(0), next_up_at(3));
    }

    #[test]
    fn making_a_card_new_again_keeps_its_last_played() {
        let mut app = grid_on(3, 1);
        app.set_progress(store_with(
            SECOND,
            Entry {
                watched: true,
                played: true,
                last_played: Some(7),
                ..Entry::default()
            },
        ));
        app.set_wall_clock(5_000);

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(last_played(&app, SECOND), Some(7));
    }

    #[test]
    fn clearing_a_mark_on_an_episode_never_played_leaves_no_progress() {
        let mut app = grid_on(3, 1);
        app.set_wall_clock(5_000);
        let _ = app.handle(Action::ToggleWatched);
        assert_eq!(last_played(&app, SECOND), Some(5_000));

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Unwatched));

        assert!(!entry_of(&app, SECOND).has_progress());
        assert_eq!(app.series_next_up(0), None);
        assert_eq!(app.most_recently_played_series(), None);
        assert_eq!(app.tiles()[0].meta, "3 episodes");
    }

    #[test]
    fn clearing_a_mark_on_an_episode_never_played_restores_next_up() {
        let mut app = grid_on(4, 2);
        let first = Entry {
            watched: true,
            ..unfinished_entry()
        };
        app.set_progress(store_with(FIRST, first));
        app.set_wall_clock(5_000);
        let _ = app.handle(Action::ToggleWatched);
        assert_eq!(app.series_next_up(0), next_up_at(3));

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(last_played(&app, THIRD), None);
        assert_eq!(app.series_next_up(0), next_up_at(0));
    }

    /// `show_of(3)` with its grid on card `card`, every episode watched and the third played
    /// last, so next up has wrapped to the first.
    fn wrapped_on(card: usize) -> App {
        let mut app = grid_on(3, card);
        let mut store = Store::default();
        for (stamp, key) in [(1, FIRST), (2, SECOND), (3, THIRD)] {
            *store.entry_mut(key) = Entry {
                watched: true,
                played: true,
                last_played: Some(stamp),
                ..Entry::default()
            };
        }
        app.set_progress(store);
        app.set_wall_clock(5_000);
        assert_eq!(app.series_next_up(0), next_up_at(0));
        app
    }

    #[test]
    fn after_a_wrap_marking_the_unwatched_first_episode_moves_next_up_to_the_second() {
        let mut app = wrapped_on(0);
        let _ = app.handle(Action::ToggleWatched);
        assert_eq!(app.series_next_up(0), next_up_at(0));

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Watched));

        assert_eq!(last_played(&app, FIRST), Some(5_000));
        assert_eq!(app.series_next_up(0), next_up_at(1));
        assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(0)));
    }

    #[test]
    fn after_a_wrap_x_on_the_watched_first_episode_clears_it_and_keeps_next_up() {
        let mut app = wrapped_on(0);
        assert_eq!(app.tiles()[0].meta, "Watched");

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Unwatched));

        assert!(!entry_of(&app, FIRST).watched);
        assert_eq!(last_played(&app, FIRST), Some(1));
        assert_eq!(app.series_next_up(0), next_up_at(0));
        assert_eq!(app.tiles()[0].meta, "S1, E1");
    }

    #[test]
    fn a_mark_changes_only_the_focused_card() {
        let mut app = grid_on(3, 1);
        app.set_progress(store_with(FIRST, unfinished_entry()));

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(app.progress_snapshot().len(), 2);
        assert_eq!(entry_of(&app, FIRST), unfinished_entry());
    }

    #[test]
    fn a_mark_keeps_the_focus() {
        let mut app = grid_on(3, 1);

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(1)));
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn a_film_mark_changes_only_its_film() {
        let mut app = films_on(1);
        app.set_progress(store_with(AKIRA, unfinished_entry()));
        app.set_wall_clock(5_000);

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Watched));

        let paprika = entry_of(&app, PAPRIKA);
        assert!(paprika.watched);
        assert_eq!(paprika.position, None);
        assert_eq!(paprika.last_played, Some(5_000));
        assert_eq!(app.most_recently_played_series(), Some(1));
        assert_eq!(app.progress_snapshot().len(), 2);
        assert_eq!(entry_of(&app, AKIRA), unfinished_entry());
    }

    #[test]
    fn x_on_a_film_tile_marks_its_film_watched_then_new_again_and_keeps_the_tile_focused() {
        let mut app = films_on(1);

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Watched));
        assert!(entry_of(&app, PAPRIKA).watched);
        assert_on_film_tile(&app, 1);

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Unwatched));
        assert!(!entry_of(&app, PAPRIKA).has_progress());
        assert_eq!(app.most_recently_played_series(), None);
        assert_on_film_tile(&app, 1);
    }

    #[test]
    fn clearing_the_mark_of_a_film_that_was_played_keeps_its_last_played() {
        let mut app = films_on(1);
        app.set_progress(store_with(
            PAPRIKA,
            Entry {
                watched: true,
                played: true,
                last_played: Some(7),
                ..Entry::default()
            },
        ));

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Unwatched));

        assert!(!entry_of(&app, PAPRIKA).watched);
        assert_eq!(last_played(&app, PAPRIKA), Some(7));
        assert_on_film_tile(&app, 1);
    }

    #[test]
    fn x_on_a_film_tile_clears_the_position_of_an_unfinished_film() {
        let mut app = films_on(0);
        app.set_progress(store_with(AKIRA, at_position(754)));

        assert_eq!(app.handle(Action::ToggleWatched), marked(Mark::Watched));

        let akira = entry_of(&app, AKIRA);
        assert!(akira.watched);
        assert_eq!(akira.position, None);
    }

    #[test]
    fn a_film_tile_keeps_its_year_after_a_mark() {
        let mut app = films_on(1);

        let _ = app.handle(Action::ToggleWatched);
        assert!(app.progress_of(1).unwrap().watched);
        assert_eq!(tile_of(&app, 1), ("2006".to_owned(), false), "watched");

        let _ = app.handle(Action::ToggleWatched);
        assert!(!app.progress_of(1).unwrap().watched);
        assert_eq!(tile_of(&app, 1), ("2006".to_owned(), false), "new again");
    }

    #[test]
    fn toggling_watched_during_playback_does_nothing() {
        for paused in [false, true] {
            let mut app = playing_first(3);
            let _ = app.playback_started();
            if paused {
                let _ = press_pause(&mut app);
            }
            let before = app.progress_snapshot();

            assert_eq!(
                app.handle(Action::ToggleWatched),
                Vec::new(),
                "paused {paused}"
            );

            assert_eq!(app.progress_snapshot(), before, "paused {paused}");
        }
    }
}
