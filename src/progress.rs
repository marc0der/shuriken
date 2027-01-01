//! Watch progress: what the store holds for each episode, and the key that names it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::library::Video;

mod file;

pub(crate) use file::write_through_temp;
pub use file::{
    LoadStatus, Loaded, ProgressError, Saver, load_store, load_store_or_missing, spawn_saver,
    write_store,
};

/// A stop under this share of the duration clears the saved position, and a playback counts as
/// played from it.
const START_SHARE: f64 = 0.05;
/// A stop from this share of the duration marks the episode watched, unless `ENDING_SECONDS`
/// starts later.
const WATCHED_SHARE: f64 = 0.90;
/// The most a stop before the end can leave and still mark the episode watched.
const ENDING_SECONDS: u32 = 300;
/// How far before the saved position a resumed episode starts.
const RESUME_REWIND_SECONDS: u32 = 5;

/// What the store holds for one episode.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StoredEntry")]
pub struct Entry {
    /// Whole seconds into the episode, when unfinished.
    pub position: Option<u32>,
    /// Whole seconds, as mpv reported it when the episode played.
    pub duration: Option<u32>,
    pub watched: bool,
    /// Whether a playback of the episode has ever counted as played.
    pub played: bool,
    /// Unix milliseconds of the stamp that made this the series' last played.
    pub last_played: Option<u64>,
}

impl Entry {
    /// Whether the episode has progress: a saved position, being watched, or a last-played time.
    /// A duration alone is none.
    #[must_use]
    pub fn has_progress(&self) -> bool {
        self.position.is_some() || self.watched || self.last_played.is_some()
    }
}

/// An entry as `progress.json` holds it, where a file written before `played` was stored lacks it.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct StoredEntry {
    position: Option<u32>,
    duration: Option<u32>,
    watched: bool,
    played: Option<bool>,
    last_played: Option<u64>,
}

impl From<StoredEntry> for Entry {
    fn from(stored: StoredEntry) -> Self {
        let played_before_it_was_stored = stored.last_played.is_some() && stored.duration.is_some();
        Self {
            position: stored.position,
            duration: stored.duration,
            watched: stored.watched,
            played: stored.played.unwrap_or(played_before_it_was_stored),
            last_played: stored.last_played,
        }
    }
}

/// What recording a stop left of the episode, and where mpv last reported the playback: the
/// values of the stop's `progress` line (`specs/007-watch-progress.md`, FR-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopped {
    pub watched: bool,
    /// Whether the episode has a saved position after the stop.
    pub unfinished: bool,
    /// Whole seconds; `None` when mpv never reported one.
    pub position: Option<u32>,
    /// Whole seconds; `None` when mpv never reported one.
    pub duration: Option<u32>,
}

/// What marking a card by hand made of its episode: the value of the mark's `progress` line
/// (`specs/007-watch-progress.md`, FR-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Watched,
    Unwatched,
}

/// Every episode's progress, by `key`. It keeps entries for files that a scan does not find.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    episodes: BTreeMap<String, Entry>,
}

impl Store {
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Entry> {
        self.episodes.get(key)
    }

    /// The entry for `key`, added empty when the store has none.
    pub fn entry_mut(&mut self, key: &str) -> &mut Entry {
        self.episodes.entry(key.to_owned()).or_default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.episodes.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.episodes.is_empty()
    }

    /// The next `last_played`: the clock, or one past the newest stamp when the clock reads earlier.
    #[must_use]
    pub fn next_stamp(&self, clock_ms: u64) -> u64 {
        let newest = self
            .episodes
            .values()
            .filter_map(|entry| entry.last_played)
            .max();
        match newest {
            Some(newest) => clock_ms.max(newest.saturating_add(1)),
            None => clock_ms,
        }
    }
}

/// The video's path relative to its root, which names its entry in the store.
#[must_use]
pub fn key(video: &Video) -> String {
    if video.folder.is_empty() {
        video.name.clone()
    } else {
        format!("{}/{}", video.folder, video.name)
    }
}

/// Records where playback stopped or was sampled: the thresholds of FR-3, or the end of the file.
pub fn apply_thresholds(
    entry: &mut Entry,
    position: Option<u32>,
    duration: Option<u32>,
    ended: bool,
) {
    let duration = duration.filter(|&seconds| seconds > 0);
    entry.duration = duration.or(entry.duration);
    if ended {
        entry.watched = true;
        entry.position = None;
        return;
    }
    let (Some(position), Some(duration)) = (position, duration) else {
        return;
    };
    if share(position, duration) < START_SHARE {
        entry.position = None;
    } else if reaches_watched_point(position, duration) {
        entry.watched = true;
        entry.position = None;
    } else {
        entry.position = Some(position);
    }
}

/// Whether `position` is at or past the watched point of `duration`, where a stop marks the
/// episode watched: `WATCHED_SHARE` of it, or `ENDING_SECONDS` before its end when that is later.
/// A duration of 0 has no watched point.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[must_use]
pub fn reaches_watched_point(position: u32, duration: u32) -> bool {
    duration > 0
        && share(position, duration) >= WATCHED_SHARE
        && position.saturating_add(ENDING_SECONDS) >= duration
}

/// The first whole second of `duration` that reaches the watched point, or `None` for a duration
/// of 0.
#[must_use]
pub fn watched_point(duration: u32) -> Option<u32> {
    (duration.saturating_sub(ENDING_SECONDS)..=duration)
        .find(|&position| reaches_watched_point(position, duration))
}

/// Whether a playback at `position` of `duration` counts as played: from `START_SHARE` of the
/// duration, or at once when mpv reports no duration above 0.
#[must_use]
pub fn counts_as_played(position: Option<u32>, duration: Option<u32>) -> bool {
    match duration.filter(|&seconds| seconds > 0) {
        None => true,
        Some(duration) => position.is_some_and(|position| share(position, duration) >= START_SHARE),
    }
}

fn share(position: u32, duration: u32) -> f64 {
    f64::from(position) / f64::from(duration)
}

/// Where an episode starts: the saved position less the rewind, or `None` for the start of the file.
#[must_use]
pub fn resume_start(entry: &Entry) -> Option<u32> {
    let start = entry.position?.saturating_sub(RESUME_REWIND_SECONDS);
    (start > 0).then_some(start)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;

    fn video(path: &str) -> Video {
        Video::new(Path::new("/media"), PathBuf::from(path), 0)
    }

    fn played_at(last_played: Option<u64>) -> Entry {
        Entry {
            last_played,
            ..Entry::default()
        }
    }

    fn store_with_stamps(stamps: &[Option<u64>]) -> Store {
        let mut store = Store::default();
        for (index, stamp) in stamps.iter().enumerate() {
            *store.entry_mut(&format!("episode-{index}.mkv")) = played_at(*stamp);
        }
        store
    }

    #[test]
    fn key_joins_the_folder_and_the_name_with_a_slash() {
        let video = video("/media/Naruto/Season 1/Naruto - 05.mkv");

        assert_eq!(key(&video), "Naruto/Season 1/Naruto - 05.mkv");
    }

    #[test]
    fn key_is_the_name_alone_for_a_file_in_the_media_folder() {
        let video = video("/media/Paprika (2006).mkv");

        assert_eq!(key(&video), "Paprika (2006).mkv");
    }

    #[test]
    fn key_ignores_where_the_media_folder_is() {
        let here = Video::new(
            Path::new("/media"),
            PathBuf::from("/media/Naruto/Naruto - 05.mkv"),
            0,
        );
        let there = Video::new(
            Path::new("/run/media/card"),
            PathBuf::from("/run/media/card/Naruto/Naruto - 05.mkv"),
            0,
        );

        assert_eq!(key(&here), key(&there));
    }

    #[test]
    fn next_stamp_is_the_clock_in_an_empty_store() {
        assert_eq!(Store::default().next_stamp(1_000), 1_000);
    }

    #[test]
    fn next_stamp_is_the_clock_when_it_is_past_every_stamp() {
        let store = store_with_stamps(&[Some(100), Some(500)]);

        assert_eq!(store.next_stamp(501), 501);
    }

    #[test]
    fn next_stamp_is_one_past_the_newest_stamp_when_the_clock_equals_it() {
        let store = store_with_stamps(&[Some(100), Some(500)]);

        assert_eq!(store.next_stamp(500), 501);
    }

    #[test]
    fn next_stamp_is_one_past_the_newest_stamp_when_the_clock_moved_back() {
        let store = store_with_stamps(&[Some(900), Some(500)]);

        assert_eq!(store.next_stamp(10), 901);
    }

    #[test]
    fn next_stamp_ignores_entries_that_were_never_played() {
        let store = store_with_stamps(&[None, Some(40), None]);

        assert_eq!(store.next_stamp(30), 41);
        assert_eq!(store_with_stamps(&[None]).next_stamp(30), 30);
    }

    #[test]
    fn next_stamp_does_not_overflow_a_stamp_at_the_maximum() {
        let store = store_with_stamps(&[Some(u64::MAX)]);

        assert_eq!(store.next_stamp(0), u64::MAX);
    }

    #[test]
    fn get_is_none_for_a_key_the_store_does_not_hold() {
        assert_eq!(Store::default().get("Naruto/Naruto - 05.mkv"), None);
    }

    #[test]
    fn entry_mut_adds_an_empty_entry_that_get_then_finds() {
        let mut store = Store::default();

        store.entry_mut("Naruto/Naruto - 05.mkv").watched = true;

        assert_eq!(store.len(), 1);
        assert_eq!(
            store.get("Naruto/Naruto - 05.mkv"),
            Some(&Entry {
                watched: true,
                ..Entry::default()
            })
        );
    }

    #[test]
    fn entry_mut_returns_the_entry_it_already_holds() {
        let mut store = Store::default();
        store.entry_mut("a.mkv").position = Some(60);

        assert_eq!(store.entry_mut("a.mkv").position, Some(60));
        assert_eq!(store.len(), 1);
        assert!(!store.is_empty());
    }

    #[test]
    fn a_store_round_trips_through_json() {
        let mut store = Store::default();
        *store.entry_mut("Naruto/Season 1/Naruto - 05.mkv") = Entry {
            position: Some(754),
            duration: Some(1_420),
            watched: true,
            played: true,
            last_played: Some(1_765_540_000_123),
        };
        store.entry_mut("Paprika (2006).mkv").watched = true;
        *store.entry_mut("Naruto/Season 1/Naruto - 06.mkv") = Entry {
            duration: Some(1_420),
            played: false,
            last_played: Some(1_765_540_000_124),
            ..Entry::default()
        };
        *store.entry_mut("Perfect Blue (1997).mkv") = Entry {
            played: true,
            last_played: Some(1_765_540_000_125),
            ..Entry::default()
        };

        let json = serde_json::to_string_pretty(&store).expect("a store serialises");
        let read: Store = serde_json::from_str(&json).expect("the json reads back");

        assert_eq!(read, store);
    }

    #[test]
    fn an_empty_json_object_is_an_empty_store() {
        let store: Store = serde_json::from_str("{}").expect("an empty object reads");

        assert!(store.is_empty());
    }

    #[test]
    fn an_entry_missing_its_fields_reads_with_defaults() {
        let store: Store = serde_json::from_str(r#"{"episodes": {"a.mkv": {"watched": true}}}"#)
            .expect("a partial entry reads");

        assert_eq!(
            store.get("a.mkv"),
            Some(&Entry {
                watched: true,
                ..Entry::default()
            })
        );
    }

    fn read_entry(json: &str) -> Entry {
        let store: Store = serde_json::from_str(&format!(r#"{{"episodes": {{"a.mkv": {json}}}}}"#))
            .expect("the entry reads");
        store
            .get("a.mkv")
            .cloned()
            .expect("the store holds the entry")
    }

    #[test]
    fn an_old_entry_with_a_last_played_time_and_a_duration_reads_as_played() {
        let entry = read_entry(r#"{"duration": 1420, "last_played": 7}"#);

        assert!(entry.played);
        assert_eq!(entry.duration, Some(1_420));
        assert_eq!(entry.last_played, Some(7));
    }

    #[test]
    fn an_old_entry_with_only_a_last_played_time_reads_as_not_played() {
        let entry = read_entry(r#"{"watched": true, "last_played": 7}"#);

        assert!(!entry.played);
        assert!(entry.watched);
        assert_eq!(entry.last_played, Some(7));
    }

    #[test]
    fn an_old_entry_with_only_a_duration_reads_as_not_played() {
        let entry = read_entry(r#"{"position": 300, "duration": 1420}"#);

        assert!(!entry.played);
        assert_eq!(entry.position, Some(300));
    }

    #[test]
    fn an_entry_with_played_written_false_reads_as_not_played_despite_both_fields() {
        let entry = read_entry(r#"{"duration": 1420, "played": false, "last_played": 7}"#);

        assert!(!entry.played);
        assert_eq!(entry.last_played, Some(7));
    }

    #[test]
    fn an_entry_with_played_written_true_reads_as_played_without_either_field() {
        assert!(read_entry(r#"{"played": true}"#).played);
    }

    #[test]
    fn a_duration_alone_is_no_progress() {
        let entry = Entry {
            duration: Some(1_420),
            ..Entry::default()
        };

        assert!(!entry.has_progress());
        assert!(!Entry::default().has_progress());
    }

    #[test]
    fn a_position_being_watched_or_a_last_played_time_is_progress() {
        let with = |change: fn(&mut Entry)| {
            let mut entry = Entry::default();
            change(&mut entry);
            entry.has_progress()
        };

        assert!(with(|entry| entry.position = Some(300)));
        assert!(with(|entry| entry.watched = true));
        assert!(with(|entry| entry.last_played = Some(7)));
    }

    fn stopped(position: Option<u32>, duration: Option<u32>) -> Entry {
        let mut entry = Entry::default();
        apply_thresholds(&mut entry, position, duration, false);
        entry
    }

    fn rewatch_stopped(position: u32) -> Entry {
        let mut entry = Entry {
            watched: true,
            ..Entry::default()
        };
        apply_thresholds(&mut entry, Some(position), Some(1_000), false);
        entry
    }

    #[test]
    fn a_stop_at_the_very_start_saves_no_position() {
        let entry = stopped(Some(0), Some(1_000));

        assert_eq!(entry.position, None);
        assert!(!entry.watched);
    }

    #[test]
    fn a_stop_just_under_five_percent_clears_the_saved_position() {
        let mut entry = Entry {
            position: Some(300),
            ..Entry::default()
        };

        apply_thresholds(&mut entry, Some(49), Some(1_000), false);

        assert_eq!(entry.position, None);
        assert!(!entry.watched);
    }

    #[test]
    fn a_stop_at_five_percent_saves_the_position() {
        let entry = stopped(Some(50), Some(1_000));

        assert_eq!(entry.position, Some(50));
        assert!(!entry.watched);
    }

    #[test]
    fn a_stop_mid_episode_saves_the_position_over_an_older_one() {
        let mut entry = Entry {
            position: Some(100),
            ..Entry::default()
        };

        apply_thresholds(&mut entry, Some(500), Some(1_000), false);

        assert_eq!(entry.position, Some(500));
        assert!(!entry.watched);
    }

    #[test]
    fn a_stop_just_under_ninety_percent_saves_the_position() {
        let entry = stopped(Some(899), Some(1_000));

        assert_eq!(entry.position, Some(899));
        assert!(!entry.watched);
    }

    #[test]
    fn a_stop_at_ninety_percent_marks_watched_and_clears_the_position() {
        let mut entry = Entry {
            position: Some(500),
            ..Entry::default()
        };

        apply_thresholds(&mut entry, Some(900), Some(1_000), false);

        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn the_watched_point_is_reached_at_ninety_percent_and_not_just_under() {
        assert!(!reaches_watched_point(899, 1_000));
        assert!(reaches_watched_point(900, 1_000));
        assert!(reaches_watched_point(1_000, 1_000));
    }

    #[test]
    fn the_watched_point_is_never_reached_with_a_duration_of_nothing() {
        assert!(!reaches_watched_point(0, 0));
        assert!(!reaches_watched_point(10, 0));
    }

    #[test]
    fn the_watched_point_of_24_minutes_is_at_21_36() {
        assert!(!reaches_watched_point(21 * 60 + 35, 24 * 60));
        assert!(reaches_watched_point(21 * 60 + 36, 24 * 60));
    }

    #[test]
    fn the_watched_point_of_two_hours_is_at_1_55_00() {
        assert!(!reaches_watched_point(6_899, 7_200));
        assert!(reaches_watched_point(6_900, 7_200));
    }

    fn assert_watched_point_is(duration: u32, expected: u32) {
        assert_eq!(watched_point(duration), Some(expected));
        assert!(reaches_watched_point(expected, duration));
        assert!(!reaches_watched_point(expected - 1, duration));
    }

    #[test]
    fn watched_point_of_24_minutes_is_ninety_percent() {
        assert_watched_point_is(1_440, 1_296);
    }

    #[test]
    fn watched_point_of_an_hour_is_five_minutes_before_the_end() {
        assert_watched_point_is(3_600, 3_300);
    }

    #[test]
    fn watched_point_of_a_short_clip_is_ninety_percent() {
        assert_watched_point_is(100, 90);
    }

    #[test]
    fn watched_point_is_none_for_a_duration_of_nothing() {
        assert_eq!(watched_point(0), None);
    }

    #[test]
    fn a_stop_past_ninety_percent_of_two_hours_saves_the_position() {
        let entry = stopped(Some(6_600), Some(7_200));

        assert_eq!(entry.position, Some(6_600));
        assert!(!entry.watched);
    }

    #[test]
    fn a_playback_counts_as_played_from_five_percent_and_not_just_under() {
        assert!(!counts_as_played(Some(49), Some(1_000)));
        assert!(counts_as_played(Some(50), Some(1_000)));
        assert!(counts_as_played(Some(1_000), Some(1_000)));
    }

    #[test]
    fn a_playback_with_a_duration_but_no_position_never_counts_as_played() {
        assert!(!counts_as_played(None, Some(1_000)));
    }

    #[test]
    fn a_playback_without_a_duration_above_nothing_counts_as_played_at_once() {
        assert!(counts_as_played(None, None));
        assert!(counts_as_played(Some(0), None));
        assert!(counts_as_played(Some(0), Some(0)));
    }

    #[test]
    fn a_stop_past_the_duration_marks_watched() {
        let entry = stopped(Some(1_005), Some(1_000));

        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn the_thresholds_fall_between_whole_seconds_for_an_uneven_duration() {
        assert_eq!(stopped(Some(71), Some(1_423)).position, None);
        assert_eq!(stopped(Some(72), Some(1_423)).position, Some(72));
        assert_eq!(stopped(Some(1_280), Some(1_423)).position, Some(1_280));
        assert!(stopped(Some(1_281), Some(1_423)).watched);
    }

    #[test]
    fn the_end_of_the_file_marks_watched_and_clears_the_position() {
        let mut entry = Entry {
            position: Some(300),
            ..Entry::default()
        };

        apply_thresholds(&mut entry, Some(1_000), Some(1_000), true);

        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn the_end_of_the_file_wins_over_a_position_under_five_percent() {
        let mut entry = Entry::default();

        apply_thresholds(&mut entry, Some(10), Some(1_000), true);

        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn the_end_of_a_file_with_no_duration_marks_watched() {
        let mut entry = Entry {
            position: Some(300),
            ..Entry::default()
        };

        apply_thresholds(&mut entry, None, None, true);

        assert!(entry.watched);
        assert_eq!(entry.position, None);
        assert_eq!(entry.duration, None);
    }

    #[test]
    fn a_stop_with_no_duration_leaves_the_entry_as_it_was() {
        let before = Entry {
            position: Some(300),
            duration: Some(1_420),
            watched: true,
            played: true,
            last_played: Some(7),
        };
        let mut entry = before.clone();

        apply_thresholds(&mut entry, Some(1_400), None, false);

        assert_eq!(entry, before);
    }

    #[test]
    fn a_stop_with_a_zero_duration_leaves_the_entry_as_it_was() {
        let before = Entry {
            position: Some(300),
            duration: Some(1_420),
            ..Entry::default()
        };
        let mut entry = before.clone();

        apply_thresholds(&mut entry, Some(1), Some(0), false);

        assert_eq!(entry, before);
    }

    #[test]
    fn a_stop_with_no_position_keeps_the_saved_position_and_learns_the_duration() {
        let mut entry = Entry {
            position: Some(300),
            ..Entry::default()
        };

        apply_thresholds(&mut entry, None, Some(1_420), false);

        assert_eq!(entry.position, Some(300));
        assert!(!entry.watched);
        assert_eq!(entry.duration, Some(1_420));
    }

    #[test]
    fn a_stop_records_the_duration_mpv_reported() {
        let mut entry = Entry {
            duration: Some(1_000),
            ..Entry::default()
        };

        apply_thresholds(&mut entry, Some(500), Some(1_420), false);

        assert_eq!(entry.duration, Some(1_420));
    }

    #[test]
    fn a_stop_with_no_duration_keeps_the_known_duration() {
        let mut entry = Entry {
            duration: Some(1_420),
            ..Entry::default()
        };

        apply_thresholds(&mut entry, Some(500), None, false);

        assert_eq!(entry.duration, Some(1_420));
    }

    #[test]
    fn a_stop_leaves_last_played_alone() {
        let mut entry = Entry {
            last_played: Some(42),
            ..Entry::default()
        };

        apply_thresholds(&mut entry, Some(900), Some(1_000), false);
        apply_thresholds(&mut entry, None, None, true);

        assert_eq!(entry.last_played, Some(42));
    }

    #[test]
    fn a_rewatch_stopped_under_five_percent_stays_watched_with_no_position() {
        let entry = rewatch_stopped(49);

        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn a_rewatch_stopped_between_the_thresholds_is_watched_and_unfinished() {
        let entry = rewatch_stopped(500);

        assert!(entry.watched);
        assert_eq!(entry.position, Some(500));
    }

    #[test]
    fn a_rewatch_stopped_from_ninety_percent_stays_watched_with_no_position() {
        let entry = rewatch_stopped(950);

        assert!(entry.watched);
        assert_eq!(entry.position, None);
    }

    #[test]
    fn resume_start_is_none_without_a_saved_position() {
        assert_eq!(resume_start(&Entry::default()), None);
    }

    #[test]
    fn resume_start_is_none_for_a_position_under_the_rewind() {
        let entry = Entry {
            position: Some(3),
            ..Entry::default()
        };

        assert_eq!(resume_start(&entry), None);
    }

    #[test]
    fn resume_start_is_none_for_a_position_equal_to_the_rewind() {
        let entry = Entry {
            position: Some(5),
            ..Entry::default()
        };

        assert_eq!(resume_start(&entry), None);
    }

    #[test]
    fn resume_start_is_one_second_for_a_position_one_past_the_rewind() {
        let entry = Entry {
            position: Some(6),
            ..Entry::default()
        };

        assert_eq!(resume_start(&entry), Some(1));
    }

    #[test]
    fn resume_start_rewinds_a_normal_position_by_five_seconds() {
        let entry = Entry {
            position: Some(754),
            ..Entry::default()
        };

        assert_eq!(resume_start(&entry), Some(749));
    }

    #[test]
    fn resume_start_resumes_a_watched_episode_with_a_position() {
        let entry = Entry {
            position: Some(754),
            watched: true,
            ..Entry::default()
        };

        assert_eq!(resume_start(&entry), Some(749));
    }

    #[test]
    fn resume_start_is_none_for_a_watched_episode_with_no_position() {
        let entry = Entry {
            watched: true,
            ..Entry::default()
        };

        assert_eq!(resume_start(&entry), None);
    }
}
