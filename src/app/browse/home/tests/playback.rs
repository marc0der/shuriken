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

/// The meta line of the one tile that `app.home()` hands focused.
fn focused_meta(app: &App) -> String {
    let rows = app.home().rows;
    let mut focused: Vec<_> = rows
        .into_iter()
        .flat_map(|row| row.tiles)
        .filter(|tile| tile.focused)
        .collect();
    assert_eq!(focused.len(), 1, "{focused:?}");
    focused.remove(0).meta
}

fn watched_at(stamp: u64) -> Entry {
    Entry {
        watched: true,
        played: true,
        last_played: Some(stamp),
        ..Entry::default()
    }
}

fn current_tiles(app: &App) -> Vec<usize> {
    let rows = current_and_first_of_each_row(app);
    rows.into_iter().map(|(current, _)| current).collect()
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

/// `THREE_SHELVES` with the series `A` and `B` under way, `B` more recently: Continue watching
/// holds `B` then `A`, and `B` has the focus.
fn a_and_b_under_way() -> App {
    three_shelves_after(&[(A_1, unfinished_at(5)), (B_1, unfinished_at(9))])
}

/// `a_and_b_under_way` with `A`, the second tile of Continue watching, focused.
fn a_of_continue_watching() -> App {
    let mut app = a_and_b_under_way();
    press(&mut app, &[Action::Right]);
    assert_eq!(focused_tile(&app), (RowId::Continue, "A".to_owned()));
    assert_eq!(focused_meta(&app), "S1, E1");
    app
}

#[test]
fn a_on_a_series_tile_of_continue_watching_plays_its_next_up_from_its_saved_position() {
    let mut app = three_shelves_after(&[(E_2, unfinished_at(5))]);
    assert_eq!(focused_tile(&app), (RowId::Continue, "E".to_owned()));

    let commands = app.handle(Action::Confirm);

    let [Command::Play(path, start)] = commands.as_slice() else {
        panic!("{commands:?}");
    };
    assert!(path.ends_with("E - 02.mkv"), "{path:?}");
    assert_eq!(*start, Some(295));
    assert_eq!(app.screen(), Screen::Playing);
}

#[test]
fn a_on_a_series_tile_of_continue_watching_plays_the_episode_after_a_watched_one_from_its_start() {
    let mut app = three_shelves_after(&[(B_1, watched_at(5))]);
    assert_eq!(focused_tile(&app), (RowId::Continue, "B".to_owned()));

    let commands = app.handle(Action::Confirm);

    let [Command::Play(path, start)] = commands.as_slice() else {
        panic!("{commands:?}");
    };
    assert!(path.ends_with("B - 02.mkv"), "{path:?}");
    assert_eq!(*start, None);
}

#[test]
fn a_on_a_series_tile_of_continue_watching_opens_no_page() {
    let mut app = a_and_b_under_way();
    let page = app.page_key();

    let _ = app.handle(Action::Confirm);

    assert_eq!(app.screen(), Screen::Playing);
    assert_eq!(app.page_key(), page);
    assert_eq!(
        (app.zone(), app.card(), app.page_open()),
        (Some(Zone::Series), None, false)
    );
}

#[test]
fn a_on_the_same_series_in_its_shelf_row_still_opens_its_page_and_plays_nothing() {
    let mut app = a_and_b_under_way();
    press(&mut app, &[Action::Down]);
    assert_eq!(focused_tile(&app), (RowId::Shelf(0), "A".to_owned()));

    press(&mut app, &[Action::Confirm]);

    assert_eq!(app.screen(), Screen::Browse);
    assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(0)));
}

#[test]
fn back_from_a_series_played_from_continue_watching_focuses_its_tile_with_its_new_label() {
    let mut app = a_of_continue_watching();
    play_the_focused_tile(&mut app);

    back_at(&mut app, 7_000.0);

    assert_eq!(items_of_each_row(&app)[0], [0, 1]);
    assert_eq!(focused_tile(&app), (RowId::Continue, "A".to_owned()));
    assert_eq!(focused_meta(&app), "S1, E2");
    assert_eq!(current_tiles(&app)[0], 0);
    assert!(!app.page_open());
}

#[test]
fn the_end_of_a_series_played_from_continue_watching_focuses_its_tile_with_its_new_label() {
    let mut app = a_of_continue_watching();
    play_the_focused_tile(&mut app);

    let _ = app.playback_ended();

    assert_eq!(app.screen(), Screen::Browse);
    assert_eq!(items_of_each_row(&app)[0], [0, 1]);
    assert_eq!(focused_tile(&app), (RowId::Continue, "A".to_owned()));
    assert_eq!(focused_meta(&app), "S1, E2");
    assert_eq!(current_tiles(&app)[0], 0);
    assert!(!app.page_open());
}

#[test]
fn next_episode_of_a_series_played_from_continue_watching_returns_to_its_tile_with_its_new_label() {
    let mut app = a_of_continue_watching();
    play_the_focused_tile(&mut app);

    let commands = press_next_episode(&mut app);
    assert!(plays_the_episode(&commands, "A - 02.mkv"), "{commands:?}");
    let _ = app.playback_started();
    back_at(&mut app, 3_000.0);

    assert_eq!(items_of_each_row(&app)[0], [0, 1]);
    assert_eq!(focused_tile(&app), (RowId::Continue, "A".to_owned()));
    assert_eq!(focused_meta(&app), "S1, E2");
    assert_eq!(current_tiles(&app)[0], 0);
    assert!(!app.page_open());
}

#[test]
fn the_end_of_the_last_episode_of_a_series_in_continue_watching_leaves_it_for_its_shelf_tile() {
    let mut app = three_shelves_after(&[(E_1, watched_at(4)), (E_2, unfinished_at(5))]);
    assert_eq!(row_ids(&app), with_continue_watching());
    assert_eq!(focused_tile(&app), (RowId::Continue, "E".to_owned()));
    play_the_focused_tile(&mut app);

    let _ = app.playback_ended();

    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    assert_eq!(focused_tile(&app), (RowId::Shelf(2), "E".to_owned()));
    assert_eq!(current_tiles(&app)[2], 1);
    assert_eq!(
        (app.zone(), app.card(), app.page_open()),
        (Some(Zone::Series), None, false)
    );
}

/// `a_and_b_under_way` with each row's current tile moved off its first, and the focus back on
/// Continue watching's `A`: the `Anime` row's `C`, Totoro of `Films` and `E` of `TV Shows`.
fn with_a_current_tile_in_each_row() -> App {
    let mut app = a_and_b_under_way();
    press(
        &mut app,
        &[
            Action::Right,
            Action::Down,
            Action::Right,
            Action::Right,
            Action::Down,
            Action::Right,
            Action::Down,
            Action::Right,
            Action::Up,
            Action::Up,
            Action::Up,
        ],
    );
    assert_eq!(current_tiles(&app), [1, 2, 1, 1]);
    assert_eq!(focused_tile(&app), (RowId::Continue, "A".to_owned()));
    app
}

#[test]
fn each_row_keeps_its_current_tile_across_a_series_page() {
    let mut app = with_a_current_tile_in_each_row();

    press(&mut app, &[Action::Down, Action::Confirm]);
    assert!(app.page_open());
    press(&mut app, &[Action::Back]);

    assert_eq!(focused_tile(&app), (RowId::Shelf(0), "C".to_owned()));
    assert_eq!(current_tiles(&app), [1, 2, 1, 1]);
}

#[test]
fn each_row_keeps_its_current_tile_across_playback_from_continue_watching() {
    let mut app = with_a_current_tile_in_each_row();
    play_the_focused_tile(&mut app);

    back_at(&mut app, 7_000.0);

    assert_eq!(focused_tile(&app), (RowId::Continue, "A".to_owned()));
    assert_eq!(current_tiles(&app), [0, 2, 1, 1]);
    press(&mut app, &[Action::Down]);
    assert_eq!(focused_tile(&app), (RowId::Shelf(0), "C".to_owned()));
}
