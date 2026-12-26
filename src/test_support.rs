//! The fixtures that the tests of more than one module share.

use std::path::{Path, PathBuf};

use crate::app::App;
use crate::library::{Roots, Video};
use crate::progress::{Entry, Store};

/// The video at `name` below the root `/media`.
pub(crate) fn video(name: &str) -> Video {
    Video::new(Path::new("/media"), Path::new("/media").join(name), 0)
}

/// An app over `/media` and a second root that holds no video, so that the one shelf which holds
/// every video shows as a row of tiles, not as the shelf grid
/// (`specs/026-home-screen.md, FR-4`).
pub(crate) fn app_over_a_row() -> App {
    let roots = Roots {
        folders: vec![PathBuf::from("/media"), PathBuf::from("/empty")],
        unreadable: Vec::new(),
    };
    App::with_roots(&roots, None)
}

/// A progress store that holds each of `entries` under its key.
pub(crate) fn store_of(entries: &[(&str, Entry)]) -> Store {
    let mut store = Store::default();
    for (key, entry) in entries {
        *store.entry_mut(key) = entry.clone();
    }
    store
}

/// An entry whose only progress is the last-played time `stamp`.
pub(crate) fn played_at(stamp: u64) -> Entry {
    Entry {
        last_played: Some(stamp),
        ..Entry::default()
    }
}
