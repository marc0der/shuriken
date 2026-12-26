//! The home screen when it shows again: Continue watching worked out afresh, and the focus and
//! every row's current tile kept (`specs/026-home-screen.md, FR-23`).

use super::support::*;
use super::*;

/// `THREE_SHELVES` after progress on the series `A` and `B`, `B` more recent: Continue watching
/// holds `B` then `A`, two tiles across, with `B` focused.
fn a_and_b_in_continue_watching() -> App {
    three_shelves_after(&[(A_1, played_at(3)), (B_1, played_at(5))])
}

#[test]
fn a_mark_on_a_series_page_changes_continue_watching_only_after_back() {
    let mut app = three_shelves_after(&[]);
    press(&mut app, &[Action::Confirm]);
    assert_eq!(app.card(), Some(0));

    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);

    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    press(&mut app, &[Action::Back]);
    assert_eq!(
        row_ids(&app),
        [
            RowId::Continue,
            RowId::Shelf(0),
            RowId::Shelf(1),
            RowId::Shelf(2)
        ]
    );
    assert_eq!(items_of_each_row(&app)[0], [0]);
}

#[test]
fn back_keeps_the_focus_on_the_tile_the_page_was_opened_from_when_a_row_appears_above_it() {
    let mut app = three_shelves_after(&[]);
    press(&mut app, &[Action::Right, Action::Confirm]);
    assert_eq!(app.selected_series(), Some(1));
    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);

    press(&mut app, &[Action::Back]);

    assert_eq!(app.zone(), Some(Zone::Series));
    assert_eq!(app.selected_series(), Some(1));
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "B".to_owned())]
    );
    assert_eq!(app.browse.home.focused, 1);
}

#[test]
fn back_keeps_every_row_and_its_current_tile_when_no_row_changes() {
    let mut app = three_shelves_after(&[]);
    press(
        &mut app,
        &[
            Action::Right,
            Action::Right,
            Action::Down,
            Action::Right,
            Action::Up,
        ],
    );
    press(&mut app, &[Action::Confirm]);
    let before = current_and_first_of_each_row(&app);
    assert_eq!(before, [(2, 1), (1, 0), (0, 0)]);

    press(&mut app, &[Action::Back]);

    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    assert_eq!(current_and_first_of_each_row(&app), before);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "C".to_owned())]
    );
}

#[test]
fn working_the_row_out_again_keeps_the_focused_tile_of_a_shelf_row() {
    let mut app = three_shelves_after(&[]);
    press(&mut app, &[Action::Down, Action::Right]);
    let before = current_and_first_of_each_row(&app);

    app.show_home();

    assert_eq!(current_and_first_of_each_row(&app), before);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(1), "Totoro".to_owned())]
    );
}

#[test]
fn working_the_row_out_again_keeps_a_shelf_row_focused_as_a_row_appears_above_it() {
    let mut app = three_shelves_after(&[]);
    press(&mut app, &[Action::Down, Action::Right]);
    app.set_progress(store_of(&[(B_1, played_at(5))]));

    app.show_home();

    assert_eq!(row_ids(&app).len(), 4);
    assert_eq!(app.browse.home.focused, 2);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(1), "Totoro".to_owned())]
    );
}

#[test]
fn back_leaves_the_current_tile_of_continue_watching_on_the_item_it_was_on_at_its_new_place() {
    let mut app = a_and_b_in_continue_watching();
    press(
        &mut app,
        &[Action::Right, Action::Down, Action::Right, Action::Right],
    );
    assert_eq!(app.selected_series(), Some(2));
    press(&mut app, &[Action::Confirm]);
    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);
    assert_eq!(items_of_each_row(&app)[0], [1, 0]);

    press(&mut app, &[Action::Back]);

    assert_eq!(items_of_each_row(&app)[0], [2, 1, 0]);
    assert_eq!(current_and_first_of_each_row(&app)[0].0, 2);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "C".to_owned())]
    );
    press(&mut app, &[Action::Up]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "A".to_owned())]
    );
}

#[test]
fn back_leaves_the_current_tile_of_continue_watching_on_its_first_tile_once_its_item_left_the_row()
{
    let mut app = a_and_b_in_continue_watching();
    press(
        &mut app,
        &[Action::Right, Action::Down, Action::Confirm, Action::Left],
    );
    assert_eq!(app.selected_series(), Some(0));
    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);
    press(&mut app, &[Action::Right]);
    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);
    assert_eq!(items_of_each_row(&app)[0], [1, 0]);

    press(&mut app, &[Action::Back]);

    assert_eq!(items_of_each_row(&app)[0], [1]);
    assert_eq!(current_and_first_of_each_row(&app)[0], (0, 0));
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "A".to_owned())]
    );
    press(&mut app, &[Action::Up]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "B".to_owned())]
    );
}

/// Progress on `B`, then Totoro, then `E`, in time: Continue watching holds `E`, Totoro and `B`,
/// two tiles across, and its third tile `B` has the focus.
fn continue_watching_on_its_last_tile() -> App {
    let mut app = three_shelves_after(&[
        (B_1, played_at(5)),
        (TOTORO, unfinished_at(7)),
        (E_1, played_at(9)),
    ]);
    press(&mut app, &[Action::Right, Action::Right]);
    assert_eq!(current_and_first_of_each_row(&app)[0], (2, 1));
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "B".to_owned())]
    );
    app
}

#[test]
fn working_the_row_out_again_keeps_the_focus_on_the_same_item_of_continue_watching() {
    let mut app = continue_watching_on_its_last_tile();
    app.set_progress(store_of(&[
        (B_1, played_at(8)),
        (TOTORO, unfinished_at(7)),
        (E_1, played_at(9)),
    ]));

    app.show_home();

    assert_eq!(items_of_each_row(&app)[0], [6, 1, TOTORO_INDEX]);
    assert_eq!(current_and_first_of_each_row(&app)[0], (1, 1));
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "B".to_owned())]
    );
}

#[test]
fn working_the_row_out_again_focuses_the_shelf_tile_of_an_item_that_left_continue_watching() {
    let mut app = continue_watching_on_its_last_tile();
    app.set_progress(store_of(&[(TOTORO, unfinished_at(7)), (E_1, played_at(9))]));

    app.show_home();

    assert_eq!(items_of_each_row(&app)[0], [6, TOTORO_INDEX]);
    assert_eq!(current_and_first_of_each_row(&app)[0], (0, 0));
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "B".to_owned())]
    );
    assert_eq!(current_and_first_of_each_row(&app)[1].0, 1);
    press(&mut app, &[Action::Up]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "E".to_owned())]
    );
}

#[test]
fn working_the_row_out_again_focuses_the_shelf_tile_of_the_item_once_continue_watching_has_no_item()
{
    let mut app = continue_watching_on_its_last_tile();
    app.set_progress(Store::default());

    app.show_home();

    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "B".to_owned())]
    );
    assert_eq!(current_and_first_of_each_row(&app)[0].0, 1);
}

#[test]
fn working_the_row_out_again_scrolls_the_page_to_the_focused_line_as_a_row_appears_above_it() {
    let mut app = App::new(Path::new("/media"), None);
    app.set_home_metrics(METRICS);
    let mut app = scanned_over(app, &THREE_SHELVES, 2, &[]);
    assert_eq!(scroll(&app), 0.0);
    press(&mut app, &[Action::Confirm]);
    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);

    press(&mut app, &[Action::Back]);

    assert_eq!(row_tops(&app), [0.0, 113.0, 226.0, 339.0]);
    assert_eq!(scroll(&app), 113.0);
}

/// Eight series of two episodes in one shelf, which fills lines of three, and progress on `S05`,
/// with room for every line.
fn the_shelf_grid_below_continue_watching() -> App {
    let files: Vec<String> = (0..8)
        .flat_map(|series| {
            (1..=2).map(move |episode| format!("S{series:02}/S{series:02} - {episode:02}.mkv"))
        })
        .collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let mut app = App::new(Path::new("/media"), None);
    app.set_home_metrics(METRICS);
    scanned_over(app, &files, 3, &[("S05/S05 - 02.mkv", played_at(9))])
}

#[test]
fn up_from_the_first_line_of_the_shelf_grid_reaches_the_current_tile_of_continue_watching_and_down_returns()
 {
    let mut app = the_shelf_grid_below_continue_watching();
    press(&mut app, &[Action::Down, Action::Right, Action::Confirm]);
    assert_eq!(app.selected_series(), Some(1));
    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);
    press(&mut app, &[Action::Back]);
    assert_eq!(items_of_each_row(&app)[0], [1, 5]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "S01".to_owned())]
    );

    press(&mut app, &[Action::Up]);

    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "S05".to_owned())]
    );
    press(&mut app, &[Action::Down]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "S01".to_owned())]
    );
}

#[test]
fn a_new_scan_after_the_rows_showed_again_focuses_the_first_tile_of_continue_watching() {
    let mut app = three_shelves_after(&[(B_1, played_at(5)), (E_1, played_at(9))]);
    press(&mut app, &[Action::Down, Action::Right]);
    app.show_home();
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "B".to_owned())]
    );

    app.finish_scan(THREE_SHELVES.map(video).to_vec());

    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "E".to_owned())]
    );
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0); 4]);
}

#[test]
fn each_scan_changes_the_home_key() {
    let mut app = App::new(Path::new("/media"), None);
    let unscanned = app.home_key();

    app.finish_scan(THREE_SHELVES.map(video).to_vec());
    let scanned = app.home_key();
    app.finish_scan(THREE_SHELVES.map(video).to_vec());

    assert_ne!(scanned, unscanned);
    assert_ne!(app.home_key(), scanned);
}

#[test]
fn leaving_a_series_page_changes_the_home_key_and_opening_it_does_not() {
    let mut app = three_shelves_after(&[]);
    let before = app.home_key();

    press(&mut app, &[Action::Confirm, Action::Right]);
    assert_eq!(app.home_key(), before);
    press(&mut app, &[Action::Back]);

    assert_ne!(app.home_key(), before);
}

#[test]
fn a_playback_from_the_home_screen_changes_the_home_key_when_it_returns_and_not_before() {
    let mut app = three_shelves_after(&[]);
    press(&mut app, &[Action::Down]);
    let before = app.home_key();

    play_the_focused_tile(&mut app);
    assert_eq!(app.home_key(), before);
    back_at(&mut app, 3_000.0);

    assert_ne!(app.home_key(), before);
}

#[test]
fn moves_and_a_mark_on_the_home_screen_keep_the_home_key() {
    let mut app = three_shelves_after(&[]);
    let before = app.home_key();

    press(
        &mut app,
        &[
            Action::Down,
            Action::Right,
            Action::PageDown,
            Action::Left,
            Action::Up,
        ],
    );
    press(&mut app, &[Action::Down]);
    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);

    assert_eq!(app.home_key(), before);
}
