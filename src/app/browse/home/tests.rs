use std::path::Path;

use super::*;
use crate::app::browse::Layout;
use crate::app::tests::video;

/// Three series, `A`, `B` and `C`, of two episodes each, scanned, with `tiles` tiles across.
fn three_series(tiles: usize) -> App {
    let mut app = App::new(Path::new("/media"), None);
    app.finish_scan(Vec::from(
        [
            "A/A - 01.mkv",
            "A/A - 02.mkv",
            "B/B - 01.mkv",
            "B/B - 02.mkv",
            "C/C - 01.mkv",
            "C/C - 02.mkv",
        ]
        .map(video),
    ));
    app.set_layout(Layout {
        tiles,
        columns: 1,
        rows: 1,
    });
    app
}

fn row_of(items: &[usize], current: usize, first: usize) -> Row {
    Row {
        id: RowId::Shelf(0),
        items: items.to_vec(),
        current,
        first,
    }
}

/// The rows of `three_series`, held in reverse by a second row, the second focused.
fn two_rows_the_second_focused() -> Home {
    Home {
        rows: vec![row_of(&[0, 1, 2], 0, 0), row_of(&[2, 1, 0], 1, 0)],
        focused: 1,
    }
}

fn current_and_first_of_each_row(app: &App) -> Vec<(usize, usize)> {
    let rows = &app.browse.home.rows;
    rows.iter().map(|row| (row.current, row.first)).collect()
}

#[test]
fn a_scan_gives_home_one_row_of_every_series_on_its_first_tile() {
    let app = three_series(2);

    let home = &app.browse.home;
    assert_eq!(home.focused, 0);
    assert_eq!(home.rows.len(), 1);
    let row = &home.rows[0];
    assert_eq!(row.id, RowId::Shelf(0));
    assert_eq!(row.items, [0, 1, 2]);
    assert_eq!((row.current, row.first), (0, 0));
}

#[test]
fn a_scan_that_finds_no_series_gives_home_one_row_without_items() {
    let mut app = App::new(Path::new("/media"), None);
    app.finish_scan(Vec::new());

    let home = &app.browse.home;
    assert_eq!(home.rows.len(), 1);
    assert!(home.rows[0].items.is_empty());
    assert_eq!(home.series(), None);
    assert_eq!(app.selected_series(), None);
}

#[test]
fn home_before_a_scan_has_no_rows_and_no_series() {
    let home = Home::default();

    assert!(home.rows.is_empty());
    assert_eq!(home.series(), None);
    assert_eq!(home.first_tile(), 0);
}

#[test]
fn the_focused_series_is_the_current_item_of_the_focused_row() {
    let mut home = Home {
        rows: vec![row_of(&[5, 6, 7], 2, 0), row_of(&[9, 4], 1, 0)],
        focused: 0,
    };
    assert_eq!(home.series(), Some(7));

    home.focused = 1;
    assert_eq!(home.series(), Some(4));
}

#[test]
fn a_row_whose_current_tile_is_past_its_items_has_no_focused_series() {
    let home = Home {
        rows: vec![row_of(&[3, 4], 2, 0)],
        focused: 0,
    };

    assert_eq!(home.series(), None);
}

#[test]
fn the_first_tile_is_the_first_of_the_focused_row() {
    let mut home = Home {
        rows: vec![row_of(&[0, 1, 2], 0, 1), row_of(&[0, 1, 2], 0, 2)],
        focused: 0,
    };
    assert_eq!(home.first_tile(), 1);

    home.focused = 1;
    assert_eq!(home.first_tile(), 2);
}

#[test]
fn focusing_a_tile_sets_the_current_tile_of_the_focused_row_alone() {
    let mut home = two_rows_the_second_focused();

    home.focus_tile(2);

    assert_eq!(home.rows[0].current, 0);
    assert_eq!(home.rows[1].current, 2);
}

#[test]
fn left_and_right_move_the_current_tile_of_the_focused_row_alone() {
    let mut app = three_series(2);
    app.browse.home = two_rows_the_second_focused();

    assert_eq!(app.handle(Action::Right), Vec::new());
    assert_eq!(app.selected_series(), Some(0));
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (2, 1)]);

    assert_eq!(app.handle(Action::Left), Vec::new());
    assert_eq!(app.selected_series(), Some(1));
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (1, 1)]);
}

#[test]
fn a_page_moves_the_current_tile_of_the_focused_row_alone() {
    let mut app = three_series(2);
    app.browse.home = two_rows_the_second_focused();

    assert_eq!(app.handle(Action::PageDown), Vec::new());
    assert_eq!(app.selected_series(), Some(0));
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (2, 1)]);

    assert_eq!(app.handle(Action::PageUp), Vec::new());
    assert_eq!(app.selected_series(), Some(2));
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (0, 0)]);
}

#[test]
fn a_tap_selects_the_tile_of_the_focused_row_from_its_first_tile() {
    let mut app = three_series(2);
    app.browse.home = two_rows_the_second_focused();
    app.browse.home.rows[1].first = 1;

    assert_eq!(app.handle(Action::TapTile(1)), Vec::new());

    assert_eq!(app.selected_series(), Some(0));
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (2, 1)]);
}

#[test]
fn a_tap_past_the_items_of_the_focused_row_changes_nothing() {
    let mut app = three_series(4);
    app.browse.home = two_rows_the_second_focused();
    app.browse.home.rows[0].items.push(0);

    assert_eq!(app.handle(Action::TapTile(3)), Vec::new());

    assert_eq!(app.selected_series(), Some(1));
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (1, 0)]);
}

#[test]
fn a_drag_scrolls_the_focused_row_alone_and_ending_it_selects_a_tile_of_that_row() {
    let mut app = three_series(2);
    app.browse.home = two_rows_the_second_focused();

    assert_eq!(app.handle(Action::ScrollTiles(1)), Vec::new());
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (1, 1)]);

    assert_eq!(app.handle(Action::ScrollTiles(-1)), Vec::new());
    assert_eq!(app.handle(Action::Left), Vec::new());
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (0, 0)]);

    assert_eq!(app.handle(Action::ScrollTiles(1)), Vec::new());
    assert_eq!(app.handle(Action::TilesDragEnded), Vec::new());
    assert_eq!(app.selected_series(), Some(1));
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (1, 1)]);
}

#[test]
fn a_new_layout_scrolls_the_focused_row_alone_to_its_current_tile() {
    let mut app = three_series(3);
    app.browse.home = two_rows_the_second_focused();
    app.browse.home.rows[1].current = 2;

    app.set_layout(Layout {
        tiles: 1,
        columns: 1,
        rows: 1,
    });

    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (2, 2)]);
}
