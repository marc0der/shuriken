//! The fixtures that the tests of more than one module share.

use std::path::{Path, PathBuf};

use crate::app::{Action, App, Command};
use crate::diag::{Report, lines_after_flush};
use crate::library::{Roots, Video};
use crate::progress::{Entry, Store};
use crate::segments::Chapter;
use crate::tracks::{Track, TrackKind};

/// The video at `name` below the root `/media`.
pub(crate) fn video(name: &str) -> Video {
    Video::new(Path::new("/media"), Path::new("/media").join(name), 0)
}

/// The chapters of `(title, start)` pairs, in the order given.
pub(crate) fn chapters_of(titled_starts: &[(&str, f64)]) -> Vec<Chapter> {
    titled_starts
        .iter()
        .map(|&(title, start)| Chapter {
            title: title.to_owned(),
            start,
        })
        .collect()
}

/// A track of `kind` that mpv numbers `id`, tagged `lang`, with no title, codec or flag.
pub(crate) fn track(id: i64, kind: TrackKind, lang: Option<&str>) -> Track {
    Track {
        id,
        kind,
        lang: lang.map(str::to_owned),
        title: None,
        codec: None,
        channels: None,
        default: false,
        forced: false,
        external: false,
        hearing_impaired: false,
    }
}

/// One series, `Show`, with one season of `episodes` episodes, focused on its tile.
pub(crate) fn browsing(episodes: usize) -> App {
    let mut app = App::new(Path::new("/media"), None);
    app.finish_scan(
        (1..=episodes)
            .map(|number| video(&format!("Show/Show - {number:02}.mkv")))
            .collect(),
    );
    app
}

/// Plays card `card` of `browsing(episodes)`, reached by ending each card before it.
pub(crate) fn playing_card(episodes: usize, card: usize) -> App {
    let mut app = browsing(episodes);
    let _ = app.handle(Action::Confirm);
    let _ = app.handle(Action::Confirm);
    for _ in 0..card {
        let _ = app.playback_ended();
        let _ = app.handle(Action::Confirm);
    }
    app
}

/// The lines labelled `label`, without their time stamps, that a session report writes for the
/// report lines among `commands`.
pub(crate) fn report_lines(
    label: &str,
    commands: impl IntoIterator<Item = Command>,
) -> Vec<String> {
    let folder = tempfile::tempdir().expect("a temp folder");
    let report = Report::create(Some(folder.path()));
    for command in commands {
        if let Command::Report(line) = command {
            report.line(line.label, &line.fields);
        }
    }

    let labelled = format!("{label}:");
    lines_after_flush(&report, folder.path())
        .into_iter()
        .filter_map(|line| line.split_once("  ").map(|(_, line)| line.to_owned()))
        .filter(|line| line.starts_with(&labelled))
        .collect()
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
