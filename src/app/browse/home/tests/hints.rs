//! The hint bar on the home screen, which the kind of the focused tile picks
//! (`specs/026-home-screen.md, FR-12`).

use super::support::*;
use super::*;
use crate::app::browse::hints::{
    CONTINUE_SERIES_HINTS, FILM_HINTS, FILM_HINTS_ON_WATCHED, OPEN, PAGE, PLAY, QUIT,
    SHELF_SERIES_HINTS, UNWATCHED, WATCHED, assert_steady,
};

#[test]
fn a_series_tile_of_a_shelf_row_hints_open_page_quit() {
    let mut app = three_shelves_after(&[]);

    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "A".to_owned())]
    );
    assert_eq!(app.hints(), &[OPEN, PAGE, QUIT]);
    assert_eq!(app.hints(), SHELF_SERIES_HINTS);

    press(&mut app, &[Action::Down, Action::Down]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(2), "D".to_owned())]
    );
    assert_eq!(app.hints(), SHELF_SERIES_HINTS);
}

#[test]
fn a_series_tile_in_continue_watching_hints_play_page_quit() {
    let app = three_shelves_after(&[(A_1, unfinished_at(5))]);

    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "A".to_owned())]
    );
    assert_eq!(app.hints(), &[PLAY, PAGE, QUIT]);
    assert_eq!(app.hints(), CONTINUE_SERIES_HINTS);
}

#[test]
fn the_same_series_hints_open_on_its_shelf_row_and_play_in_continue_watching() {
    let mut app = three_shelves_after(&[(A_1, unfinished_at(5))]);
    assert_eq!(app.hints(), CONTINUE_SERIES_HINTS);

    press(&mut app, &[Action::Down]);

    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "A".to_owned())]
    );
    assert_eq!(app.hints(), SHELF_SERIES_HINTS);

    press(&mut app, &[Action::Up]);
    assert_eq!(app.hints(), CONTINUE_SERIES_HINTS);
}

#[test]
fn a_film_tile_hints_play_page_watched_quit() {
    let mut app = three_shelves_after(&[]);

    press(&mut app, &[Action::Down]);

    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(1), "Akira".to_owned())]
    );
    assert_eq!(app.hints(), &[PLAY, PAGE, WATCHED, QUIT]);
    assert_eq!(app.hints(), FILM_HINTS);
}

#[test]
fn a_watched_film_tile_hints_unwatched_in_the_place_of_watched() {
    let mut app = three_shelves_after(&[(AKIRA, watched_film())]);

    press(&mut app, &[Action::Down]);

    assert_eq!(app.hints(), &[PLAY, PAGE, UNWATCHED, QUIT]);
    assert_eq!(app.hints(), FILM_HINTS_ON_WATCHED);
}

#[test]
fn a_mark_turns_the_film_hint_to_unwatched_and_back() {
    let mut app = three_shelves_after(&[]);
    press(&mut app, &[Action::Down]);

    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);
    assert_eq!(app.hints(), FILM_HINTS_ON_WATCHED);

    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);
    assert_eq!(app.hints(), FILM_HINTS);
}

#[test]
fn the_film_hints_follow_the_focused_film() {
    let mut app = three_shelves_after(&[(TOTORO, watched_film())]);
    press(&mut app, &[Action::Down]);
    assert_eq!(app.hints(), FILM_HINTS);

    press(&mut app, &[Action::Right]);
    assert_eq!(app.hints(), FILM_HINTS_ON_WATCHED);

    press(&mut app, &[Action::Left]);
    assert_eq!(app.hints(), FILM_HINTS);
}

#[test]
fn a_film_tile_in_continue_watching_hints_as_a_film_does() {
    let app = three_shelves_after(&[(AKIRA, unfinished_at(5))]);

    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "Akira".to_owned())]
    );
    assert_eq!(app.hints(), FILM_HINTS);
}

#[test]
fn the_hints_follow_the_focus_from_a_film_to_a_series_and_back() {
    let mut app = three_shelves_after(&[]);

    press(&mut app, &[Action::Down]);
    assert_eq!(app.hints(), FILM_HINTS);

    press(&mut app, &[Action::Down]);
    assert_eq!(app.hints(), SHELF_SERIES_HINTS);

    press(&mut app, &[Action::Up]);
    assert_eq!(app.hints(), FILM_HINTS);
}

#[test]
fn the_two_film_rows_form_a_steady_row() {
    assert_steady(&[FILM_HINTS, FILM_HINTS_ON_WATCHED]);
    assert_eq!(
        [FILM_HINTS[2].rooms, FILM_HINTS_ON_WATCHED[2].rooms],
        [["Watched", "Unwatched"]; 2]
    );
}

fn watched_film() -> Entry {
    Entry {
        watched: true,
        ..Entry::default()
    }
}
