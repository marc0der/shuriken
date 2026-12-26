//! The home screen after a playback that started on it: Continue watching worked out again and
//! the focus on the played tile (`specs/026-home-screen.md, FR-21`).

use std::time::Duration;

use super::support::*;
use super::*;
use crate::app::{Command, Screen};
use crate::segments::Chapter;

const TWO_HOURS: f64 = 7_200.0;

/// `THREE_SHELVES` after the progress `entries`, with the focus on the film tile `name`.
fn on_film_tile(entries: &[(&str, Entry)], name: &str, moves: &[Action]) -> App {
    let mut app = three_shelves_after(entries);
    press(&mut app, moves);
    assert_eq!(app.zone(), Some(Zone::Series));
    let focused: Vec<String> = focused_tiles_by_id(&app)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    assert_eq!(focused, [name]);
    app
}

/// Plays the focused tile with A and shows its first frame.
fn play_the_focused_tile(app: &mut App) {
    let commands = app.handle(Action::Confirm);
    assert!(
        matches!(commands.as_slice(), [Command::Play(..)]),
        "{commands:?}"
    );
    let _ = app.playback_started();
}

/// Stops `app`'s playback with Back at `position` of `TWO_HOURS`.
fn back_at(app: &mut App, position: f64) {
    app.set_position(Some(position));
    app.set_duration(Some(TWO_HOURS));
    let _ = app.handle(Action::Back);
    assert_eq!(app.screen(), Screen::Browse);
}

/// Brings up the `Next Episode` hint of the playing first episode of `A` and presses it with A.
fn press_next_episode(app: &mut App) -> Vec<Command> {
    app.set_chapters(vec![
        Chapter {
            title: "Part A".to_owned(),
            start: 0.0,
        },
        Chapter {
            title: "Ending".to_owned(),
            start: 1_300.0,
        },
    ]);
    app.set_duration(Some(1_440.0));
    let _ = app.tick(Duration::from_secs(1));
    app.set_position(Some(1_350.0));
    let _ = app.hint_moves();
    app.handle(Action::Confirm)
}

fn plays_the_episode(commands: &[Command], file: &str) -> bool {
    commands
        .iter()
        .any(|command| matches!(command, Command::Play(path, _) if path.ends_with(file)))
}

fn with_continue_watching() -> [RowId; 4] {
    [
        RowId::Continue,
        RowId::Shelf(0),
        RowId::Shelf(1),
        RowId::Shelf(2),
    ]
}

/// The row, then the name, of every tile that `app.home()` hands focused.
fn focused_tile(app: &App) -> (RowId, String) {
    let mut tiles = focused_tiles_by_id(app);
    assert_eq!(tiles.len(), 1, "{tiles:?}");
    tiles.remove(0)
}

#[test]
fn back_from_a_film_of_a_shelf_row_works_continue_watching_out_again_and_keeps_its_tile_focused() {
    let mut app = on_film_tile(&[], "Akira", &[Action::Down]);
    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    play_the_focused_tile(&mut app);

    back_at(&mut app, 3_000.0);

    assert_eq!(row_ids(&app), with_continue_watching());
    assert_eq!(items_of_each_row(&app)[0], [AKIRA_INDEX]);
    assert_eq!(focused_tile(&app), (RowId::Shelf(1), "Akira".to_owned()));
    assert_eq!(app.zone(), Some(Zone::Series));
    assert_eq!(app.card(), None);
}

#[test]
fn the_end_of_a_film_of_a_shelf_row_takes_it_out_of_continue_watching_and_keeps_its_tile_focused() {
    let entries = [(AKIRA, unfinished_at(7))];
    let mut app = on_film_tile(&entries, "Akira", &[Action::Down, Action::Down]);
    assert_eq!(row_ids(&app), with_continue_watching());
    play_the_focused_tile(&mut app);

    let _ = app.playback_ended();

    assert_eq!(app.screen(), Screen::Browse);
    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    assert_eq!(focused_tile(&app), (RowId::Shelf(1), "Akira".to_owned()));
    assert_eq!(app.zone(), Some(Zone::Series));
}

#[test]
fn an_error_after_the_first_frame_of_a_film_of_a_shelf_row_shows_why_and_keeps_its_tile_focused() {
    let mut app = on_film_tile(&[], "Akira", &[Action::Down]);
    play_the_focused_tile(&mut app);
    app.set_position(Some(3_000.0));
    app.set_duration(Some(TWO_HOURS));

    let _ = app.playback_failed("decoding failed");

    assert_eq!(
        app.error(),
        Some("Could not play Akira (1988).mkv: decoding failed")
    );
    assert_eq!(row_ids(&app), with_continue_watching());
    assert_eq!(focused_tile(&app), (RowId::Shelf(1), "Akira".to_owned()));
    assert_eq!(app.zone(), Some(Zone::Series));
}

#[test]
fn a_film_played_from_continue_watching_to_its_end_leaves_the_row_for_its_tile_in_its_shelf_row() {
    let mut app = on_film_tile(&[(TOTORO, unfinished_at(7))], "Totoro", &[]);
    assert_eq!(focused_tile(&app).0, RowId::Continue);
    assert_eq!(current_and_first_of_each_row(&app)[2], (0, 0));
    play_the_focused_tile(&mut app);

    let _ = app.playback_ended();

    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    assert_eq!(focused_tile(&app), (RowId::Shelf(1), "Totoro".to_owned()));
    assert_eq!(current_and_first_of_each_row(&app)[1].0, 1);
    assert_eq!(app.zone(), Some(Zone::Series));
}

#[test]
fn back_from_a_film_of_continue_watching_that_stays_in_it_focuses_its_tile_at_its_new_place() {
    let entries = [(AKIRA, unfinished_at(9)), (TOTORO, unfinished_at(7))];
    let mut app = on_film_tile(&entries, "Totoro", &[Action::Right]);
    assert_eq!(items_of_each_row(&app)[0], [AKIRA_INDEX, TOTORO_INDEX]);
    play_the_focused_tile(&mut app);

    back_at(&mut app, 3_000.0);

    assert_eq!(items_of_each_row(&app)[0], [TOTORO_INDEX, AKIRA_INDEX]);
    assert_eq!(focused_tile(&app), (RowId::Continue, "Totoro".to_owned()));
    assert_eq!(current_and_first_of_each_row(&app)[0].0, 0);
}

#[test]
fn an_error_after_the_first_frame_of_a_film_of_continue_watching_focuses_its_tile_at_its_new_place()
{
    let entries = [(AKIRA, unfinished_at(9)), (TOTORO, unfinished_at(7))];
    let mut app = on_film_tile(&entries, "Totoro", &[Action::Right]);
    play_the_focused_tile(&mut app);
    app.set_position(Some(3_000.0));
    app.set_duration(Some(TWO_HOURS));

    let _ = app.playback_failed("decoding failed");

    assert_eq!(items_of_each_row(&app)[0], [TOTORO_INDEX, AKIRA_INDEX]);
    assert_eq!(focused_tile(&app), (RowId::Continue, "Totoro".to_owned()));
    assert_eq!(current_and_first_of_each_row(&app)[0].0, 0);
}

/// `THREE_SHELVES` on the tile of the series `A` in its shelf row, where A opens a page, playing
/// its first episode after its first frame.
fn playing_a_series_from_its_tile() -> App {
    let mut app = on_film_tile(&[], "A", &[]);
    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    let _ = app.start_playback(0);
    let _ = app.playback_started();
    app
}

#[test]
fn the_end_of_an_episode_played_from_a_series_tile_returns_to_the_tile_and_opens_no_page() {
    let mut app = playing_a_series_from_its_tile();

    let _ = app.playback_ended();

    assert_eq!(row_ids(&app), with_continue_watching());
    assert_eq!(items_of_each_row(&app)[0], [0]);
    assert_eq!(focused_tile(&app), (RowId::Shelf(0), "A".to_owned()));
    assert_eq!(
        (app.zone(), app.card(), app.page_open()),
        (Some(Zone::Series), None, false)
    );
}

#[test]
fn back_at_the_watched_point_of_an_episode_played_from_a_series_tile_opens_no_page() {
    let mut app = playing_a_series_from_its_tile();

    back_at(&mut app, 7_000.0);

    assert_eq!(row_ids(&app), with_continue_watching());
    assert_eq!(focused_tile(&app), (RowId::Shelf(0), "A".to_owned()));
    assert_eq!(
        (app.zone(), app.card(), app.page_open()),
        (Some(Zone::Series), None, false)
    );
}

#[test]
fn next_episode_of_an_episode_played_from_a_series_tile_leaves_the_focus_on_the_tile() {
    let mut app = playing_a_series_from_its_tile();

    let commands = press_next_episode(&mut app);

    assert!(plays_the_episode(&commands, "A - 02.mkv"), "{commands:?}");
    assert_eq!(app.screen(), Screen::Playing);
    assert_eq!(focused_tile(&app), (RowId::Shelf(0), "A".to_owned()));
    assert_eq!(
        (app.zone(), app.card(), app.page_open()),
        (Some(Zone::Series), None, false)
    );
}
