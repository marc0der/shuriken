//! The tiles that a row shows after the home screen was worked out again, with two tiles across:
//! the focused tile shows, and a row that keeps its tiles keeps its place
//! (`specs/026-home-screen.md, FR-21`, `FR-23`).

use super::support::*;
use super::*;
use crate::app::{Command, Screen};

const PAPRIKA: &str = "Films/Paprika (2006).mkv";

/// The series `B` and `E` of two episodes each, in `Anime` and `TV Shows`, and the films Akira,
/// Paprika and Totoro in `Films`.
const FILES: [&str; 7] = [B_1, "Anime/B/B - 02.mkv", AKIRA, PAPRIKA, TOTORO, E_1, E_2];

const FILMS: RowId = RowId::Shelf(1);

/// `FILES` scanned with two tiles across and the progress `entries`.
fn scanned_with(entries: &[(&str, Entry)]) -> App {
    scanned_over(App::new(Path::new("/media"), None), &FILES, 2, entries)
}

/// Continue watching holds `B`, `E`, Totoro and Paprika, newest first, and its first tile has the
/// focus.
fn four_in_continue_watching() -> App {
    let app = scanned_with(&[
        (B_1, played_at(9)),
        (E_1, played_at(8)),
        (TOTORO, unfinished_at(7)),
        (PAPRIKA, unfinished_at(6)),
    ]);
    assert_eq!(items_of(&app, RowId::Continue), [0, 4, 3, 2]);
    assert_eq!(items_of(&app, FILMS), [1, 2, 3]);
    app
}

/// The indexes into `Shows::series` that the row `id` holds.
fn items_of(app: &App, id: RowId) -> Vec<usize> {
    let rows = &app.browse.home.rows;
    rows.iter()
        .find(|row| row.id == id)
        .map_or_else(Vec::new, |row| row.items.clone())
}

/// The position of the first tile that the row `id` of `app.home()` shows, then the name of each
/// tile that shows with whether it is focused.
fn shown_in(app: &App, id: RowId) -> (usize, Vec<(String, bool)>) {
    let rows = app.home().rows;
    let row = rows.into_iter().find(|row| row.id == id).unwrap();
    let tiles = row.tiles.into_iter();
    (
        row.first,
        tiles.map(|tile| (tile.name, tile.focused)).collect(),
    )
}

fn tile(name: &str, focused: bool) -> (String, bool) {
    (name.to_owned(), focused)
}

/// Continue watching with its third tile, Totoro, focused at the left edge of its second page,
/// and Totoro playing before its first frame.
fn playing_totoro_before_its_first_frame() -> App {
    let mut app = four_in_continue_watching();
    press(
        &mut app,
        &[Action::Right, Action::Right, Action::Right, Action::Left],
    );
    assert_eq!(
        shown_in(&app, RowId::Continue),
        (2, vec![tile("Totoro", true), tile("Paprika", false)])
    );
    let commands = app.handle(Action::Confirm);
    assert!(
        matches!(commands.as_slice(), [Command::Play(..)]),
        "{commands:?}"
    );
    app
}

#[test]
fn back_before_the_first_frame_of_a_film_of_continue_watching_keeps_the_row_in_its_place() {
    let mut app = playing_totoro_before_its_first_frame();

    let _ = app.handle(Action::Back);

    assert_eq!(app.screen(), Screen::Browse);
    assert_eq!(items_of(&app, RowId::Continue), [0, 4, 3, 2]);
    assert_eq!(
        shown_in(&app, RowId::Continue),
        (2, vec![tile("Totoro", true), tile("Paprika", false)])
    );
}

#[test]
fn an_error_before_the_first_frame_of_a_film_of_continue_watching_keeps_the_row_in_its_place() {
    let mut app = playing_totoro_before_its_first_frame();

    let _ = app.playback_failed("decoding failed");

    assert_eq!(app.screen(), Screen::Browse);
    assert_eq!(items_of(&app, RowId::Continue), [0, 4, 3, 2]);
    assert_eq!(
        shown_in(&app, RowId::Continue),
        (2, vec![tile("Totoro", true), tile("Paprika", false)])
    );
}

#[test]
fn a_film_that_left_continue_watching_shows_focused_in_its_shelf_row() {
    let mut app = scanned_with(&[(TOTORO, unfinished_at(7))]);
    assert_eq!(items_of(&app, RowId::Continue), [3]);
    assert_eq!(items_of(&app, FILMS), [1, 2, 3]);
    let _ = app.handle(Action::Confirm);
    let _ = app.playback_started();

    let _ = app.playback_ended();

    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    assert_eq!(
        shown_in(&app, FILMS),
        (1, vec![tile("Paprika", false), tile("Totoro", true)])
    );
}

#[test]
fn a_continue_watching_row_that_lost_items_shows_a_full_last_page() {
    let mut app = four_in_continue_watching();
    press(&mut app, &[Action::Right, Action::Right]);
    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);
    press(&mut app, &[Action::Right, Action::Down, Action::Confirm]);
    assert_eq!(
        shown_in(&app, RowId::Continue),
        (2, vec![tile("Totoro", false), tile("Paprika", false)])
    );

    press(&mut app, &[Action::Back]);

    assert_eq!(items_of(&app, RowId::Continue), [0, 4, 2]);
    assert_eq!(
        shown_in(&app, RowId::Continue),
        (1, vec![tile("E", false), tile("Paprika", false)])
    );
}
