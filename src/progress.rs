//! Watch progress: what the store holds for each episode, and the key that names it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::library::Video;

/// What the store holds for one episode.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    /// Whole seconds into the episode, when unfinished.
    pub position: Option<u32>,
    /// Whole seconds, as mpv reported it when the episode played.
    pub duration: Option<u32>,
    pub watched: bool,
    /// Unix milliseconds of the stamp that made this the series' last played.
    pub last_played: Option<u64>,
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

/// The video's path relative to the media folder, which names its entry in the store.
#[must_use]
pub fn key(video: &Video) -> String {
    if video.folder.is_empty() {
        video.name.clone()
    } else {
        format!("{}/{}", video.folder, video.name)
    }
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
            last_played: Some(1_765_540_000_123),
        };
        store.entry_mut("Paprika (2006).mkv").watched = true;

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
}
