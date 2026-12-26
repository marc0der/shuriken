//! The fixtures that the tests of the home screen's sub-modules share.

use super::*;
use crate::app::{Command, Screen};
pub(super) use crate::test_support::{played_at, store_of};

pub(super) const AKIRA: &str = "Films/Akira (1988).mkv";
pub(super) const TOTORO: &str = "Films/Totoro (1988).mkv";
pub(super) const A_1: &str = "Anime/A/A - 01.mkv";
pub(super) const A_2: &str = "Anime/A/A - 02.mkv";
pub(super) const B_1: &str = "Anime/B/B - 01.mkv";
pub(super) const E_1: &str = "TV Shows/E/E - 01.mkv";
pub(super) const E_2: &str = "TV Shows/E/E - 02.mkv";

/// The indexes into `Shows::series` of the films that `THREE_SHELVES` holds, after its series `A`,
/// `B` and `C`.
pub(super) const AKIRA_INDEX: usize = 3;
pub(super) const TOTORO_INDEX: usize = 4;

/// The series `A`, `B` and `C` of two episodes each, which fill one root.
pub(super) const THREE_SERIES: [&str; 6] = [
    "A/A - 01.mkv",
    "A/A - 02.mkv",
    "B/B - 01.mkv",
    "B/B - 02.mkv",
    "C/C - 01.mkv",
    "C/C - 02.mkv",
];

pub(super) const TWO_HOURS: f64 = 7_200.0;

pub(super) const THREE_SHELF_IDS: [RowId; 3] = [RowId::Shelf(0), RowId::Shelf(1), RowId::Shelf(2)];

pub(super) fn watched_at(stamp: u64) -> Entry {
    Entry {
        watched: true,
        played: true,
        last_played: Some(stamp),
        ..Entry::default()
    }
}

pub(super) fn unfinished_at(stamp: u64) -> Entry {
    Entry {
        position: Some(300),
        duration: Some(1_200),
        last_played: Some(stamp),
        ..Entry::default()
    }
}

/// `files` below `/media`, scanned over `app` with `tiles` tiles across and the progress `entries`.
pub(super) fn scanned_over(
    mut app: App,
    files: &[&str],
    tiles: usize,
    entries: &[(&str, Entry)],
) -> App {
    app.set_layout(Layout {
        tiles,
        columns: 1,
        rows: 1,
    });
    app.set_progress(store_of(entries));
    app.finish_scan(files.iter().copied().map(video).collect());
    app
}

/// `THREE_SHELVES` scanned with two tiles across and the progress `entries`.
pub(super) fn three_shelves_after(entries: &[(&str, Entry)]) -> App {
    scanned_over(
        App::new(Path::new("/media"), None),
        &THREE_SHELVES,
        2,
        entries,
    )
}

/// Sends each of `actions` to `app`, which none of them leaves with a player command.
pub(super) fn press(app: &mut App, actions: &[Action]) {
    for &action in actions {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
    }
}

pub(super) fn row_ids(app: &App) -> Vec<RowId> {
    app.home().rows.iter().map(|row| row.id).collect()
}

pub(super) fn items_of_each_row(app: &App) -> Vec<Vec<usize>> {
    let rows = &app.browse.home.rows;
    rows.iter().map(|row| row.items.clone()).collect()
}

/// The row and name of every tile that `app.home()` hands focused.
pub(super) fn focused_tiles_by_id(app: &App) -> Vec<(RowId, String)> {
    let rows = app.home().rows;
    rows.into_iter()
        .flat_map(|row| {
            let id = row.id;
            let focused = row.tiles.into_iter().filter(|tile| tile.focused);
            focused.map(move |tile| (id, tile.name)).collect::<Vec<_>>()
        })
        .collect()
}

/// Plays the focused tile with A and shows its first frame.
pub(super) fn play_the_focused_tile(app: &mut App) {
    let commands = app.handle(Action::Confirm);
    assert!(
        matches!(commands.as_slice(), [Command::Play(..)]),
        "{commands:?}"
    );
    let _ = app.playback_started();
}

/// Stops `app`'s playback with Back at `position` of `TWO_HOURS`.
pub(super) fn back_at(app: &mut App, position: f64) {
    app.set_position(Some(position));
    app.set_duration(Some(TWO_HOURS));
    let _ = app.handle(Action::Back);
    assert_eq!(app.screen(), Screen::Browse);
}
