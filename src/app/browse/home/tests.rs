use std::ops::Range;
use std::path::{Path, PathBuf};

use super::*;
use crate::app::browse::{Layout, Zone};
use crate::app::tests::video;
use crate::library::{Roots, Video};
use crate::progress::{Entry, Store};
use crate::shows::{Shelf, ShelfKind};

/// The files below `/media`, scanned, with `tiles` tiles across.
fn scanned(files: &[&str], tiles: usize) -> App {
    let mut app = App::new(Path::new("/media"), None);
    app.finish_scan(files.iter().copied().map(video).collect());
    app.set_layout(Layout {
        tiles,
        columns: 1,
        rows: 1,
    });
    app
}

/// Three series, `A`, `B` and `C`, of two episodes each, scanned, with `tiles` tiles across.
fn three_series(tiles: usize) -> App {
    scanned(
        &[
            "A/A - 01.mkv",
            "A/A - 02.mkv",
            "B/B - 01.mkv",
            "B/B - 02.mkv",
            "C/C - 01.mkv",
            "C/C - 02.mkv",
        ],
        tiles,
    )
}

const THREE_SHELVES: [&str; 12] = [
    "Anime/A/A - 01.mkv",
    "Anime/A/A - 02.mkv",
    "Anime/B/B - 01.mkv",
    "Anime/B/B - 02.mkv",
    "Anime/C/C - 01.mkv",
    "Anime/C/C - 02.mkv",
    "Films/Akira (1988).mkv",
    "Films/Totoro (1988).mkv",
    "TV Shows/D/D - 01.mkv",
    "TV Shows/D/D - 02.mkv",
    "TV Shows/E/E - 01.mkv",
    "TV Shows/E/E - 02.mkv",
];

/// The shelves `Anime` with the series `A`, `B` and `C`, `Films` with the films Akira and Totoro,
/// and `TV Shows` with the series `D` and `E`, scanned, with `tiles` tiles across.
fn three_shelves(tiles: usize) -> App {
    let app = scanned(&THREE_SHELVES, tiles);
    let names: Vec<&str> = app
        .shows()
        .unwrap()
        .shelves
        .iter()
        .map(|shelf| shelf.name.as_str())
        .collect();
    assert_eq!(names, ["Anime", "Films", "TV Shows"]);
    app
}

fn row_of(items: &[usize], current: usize, first: usize) -> Row {
    Row {
        id: RowId::Shelf(0),
        items: items.to_vec(),
        current,
        first,
        wraps: false,
    }
}

/// The rows of `three_series`, held in reverse by a second row, the second focused.
fn two_rows_the_second_focused() -> Home {
    Home {
        rows: vec![row_of(&[0, 1, 2], 0, 0), row_of(&[2, 1, 0], 1, 0)],
        focused: 1,
        ..Home::default()
    }
}

fn current_and_first_of_each_row(app: &App) -> Vec<(usize, usize)> {
    let rows = &app.browse.home.rows;
    rows.iter().map(|row| (row.current, row.first)).collect()
}

#[test]
fn a_scan_of_one_shelf_gives_home_one_row_of_its_series_on_its_first_tile() {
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
fn a_scan_gives_home_a_row_for_each_shelf_in_shelf_order_with_the_focus_on_the_first() {
    let app = three_shelves(2);

    let home = &app.browse.home;
    let rows: Vec<_> = home
        .rows
        .iter()
        .map(|row| (row.id, row.items.clone(), row.current, row.first))
        .collect();
    assert_eq!(home.focused, 0);
    assert_eq!(
        rows,
        [
            (RowId::Shelf(0), vec![0, 1, 2], 0, 0),
            (RowId::Shelf(1), vec![3, 4], 0, 0),
            (RowId::Shelf(2), vec![5, 6], 0, 0),
        ]
    );
}

fn shelf_of(items: Range<usize>) -> Shelf {
    Shelf {
        name: String::new(),
        items,
        kind: ShelfKind::Series,
    }
}

#[test]
fn home_focuses_the_first_tile_of_the_first_shelf_that_has_tiles() {
    let home = Home::of_shelves(&[shelf_of(0..0), shelf_of(0..2), shelf_of(2..3)]);

    assert_eq!(home.focused, 1);
    assert_eq!(home.series(), Some(0));
}

#[test]
fn home_of_shelves_without_tiles_focuses_the_first_row_and_no_series() {
    let home = Home::of_shelves(&[shelf_of(0..0), shelf_of(0..0)]);

    assert_eq!((home.rows.len(), home.focused), (2, 0));
    assert_eq!(home.series(), None);
}

#[test]
fn a_scan_focuses_the_row_and_tile_of_the_most_recently_played_series() {
    let played_at = |stamp| Entry {
        last_played: Some(stamp),
        ..Entry::default()
    };
    let mut store = Store::default();
    *store.entry_mut("TV Shows/E/E - 01.mkv") = played_at(5);
    *store.entry_mut("Films/Totoro (1988).mkv") = played_at(9);
    let mut app = App::new(Path::new("/media"), None);
    app.set_layout(Layout {
        tiles: 1,
        columns: 1,
        rows: 1,
    });
    app.set_progress(store);

    app.finish_scan(THREE_SHELVES.map(video).to_vec());

    assert_eq!(app.selected_name(), "Totoro");
    assert_eq!(app.browse.home.focused, 1);
    assert_eq!(
        current_and_first_of_each_row(&app),
        [(0, 0), (1, 1), (0, 0)]
    );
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
    assert_eq!(home.first_tile(2), 0);
}

#[test]
fn the_focused_series_is_the_current_item_of_the_focused_row() {
    let mut home = Home {
        rows: vec![row_of(&[5, 6, 7], 2, 0), row_of(&[9, 4], 1, 0)],
        focused: 0,
        ..Home::default()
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
        ..Home::default()
    };

    assert_eq!(home.series(), None);
}

#[test]
fn the_first_tile_is_the_first_of_the_focused_row() {
    let mut home = Home {
        rows: vec![row_of(&[0, 1, 2], 0, 1), row_of(&[0, 1, 2], 0, 2)],
        focused: 0,
        ..Home::default()
    };
    assert_eq!(home.first_tile(2), 1);

    home.focused = 1;
    assert_eq!(home.first_tile(2), 2);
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

#[test]
fn down_and_up_move_between_rows_and_stop_on_the_first_and_last_row() {
    for (up, down) in [
        (Action::Up, Action::Down),
        (Action::MoveUp, Action::MoveDown),
    ] {
        let mut app = three_shelves(2);

        for (action, row, series) in [
            (up, 0, 0),
            (down, 1, 3),
            (down, 2, 5),
            (down, 2, 5),
            (up, 1, 3),
            (up, 0, 0),
            (up, 0, 0),
        ] {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            assert_eq!(
                (app.browse.home.focused, app.selected_series()),
                (row, Some(series)),
                "{action:?}"
            );
        }
    }
}

#[test]
fn up_and_down_pass_over_shelves_without_tiles_and_stop_on_the_outer_rows_with_tiles() {
    let mut app = three_shelves(1);
    app.browse.home = Home::of_shelves(&[
        shelf_of(0..0),
        shelf_of(0..3),
        shelf_of(3..3),
        shelf_of(3..5),
        shelf_of(5..5),
    ]);

    for (action, row, name) in [
        (Action::Up, 1, "A"),
        (Action::Down, 3, "Akira"),
        (Action::Down, 3, "Akira"),
        (Action::Up, 1, "A"),
    ] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        assert_eq!(
            (app.browse.home.focused, app.selected_name()),
            (row, name),
            "{action:?}"
        );
    }
}

#[test]
fn each_row_keeps_its_current_tile_and_first_tile_while_the_focus_moves_between_rows() {
    let mut app = three_shelves(2);
    for action in [
        Action::Right,
        Action::Right,
        Action::Down,
        Action::Right,
        Action::Down,
    ] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
    }
    assert_eq!(
        current_and_first_of_each_row(&app),
        [(2, 1), (1, 0), (0, 0)]
    );
    assert_eq!(app.selected_name(), "D");

    for (action, name) in [
        (Action::Up, "Totoro"),
        (Action::Up, "C"),
        (Action::Down, "Totoro"),
        (Action::Down, "D"),
    ] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        assert_eq!(app.selected_name(), name, "{action:?}");
    }
    assert_eq!(
        current_and_first_of_each_row(&app),
        [(2, 1), (1, 0), (0, 0)]
    );
}

#[test]
fn left_right_and_the_pages_stay_inside_the_focused_row() {
    let mut app = three_shelves(2);
    assert_eq!(app.handle(Action::Down), Vec::new());

    for (action, series) in [
        (Action::Right, 4),
        (Action::Right, 4),
        (Action::PageDown, 4),
        (Action::Left, 3),
        (Action::Left, 3),
        (Action::PageUp, 3),
    ] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        assert_eq!(
            (app.browse.home.focused, app.selected_series()),
            (1, Some(series)),
            "{action:?}"
        );
    }
}

#[test]
fn the_tiles_are_those_of_the_focused_row_from_its_first_tile() {
    let mut app = three_shelves(2);
    let names_and_focus = |app: &App| -> Vec<(String, bool)> {
        app.tiles()
            .into_iter()
            .map(|tile| (tile.name, tile.focused))
            .collect()
    };
    let tile = |name: &str, focused| (name.to_owned(), focused);
    assert_eq!(names_and_focus(&app), [tile("A", true), tile("B", false)]);

    for action in [Action::Right, Action::Right] {
        let _ = app.handle(action);
    }
    assert_eq!(names_and_focus(&app), [tile("B", false), tile("C", true)]);

    let _ = app.handle(Action::Down);
    assert_eq!(
        names_and_focus(&app),
        [tile("Akira", true), tile("Totoro", false)]
    );

    let _ = app.handle(Action::Up);
    assert_eq!(names_and_focus(&app), [tile("B", false), tile("C", true)]);
}

#[test]
fn a_tap_and_a_drag_act_on_the_tiles_of_the_focused_row_alone() {
    let mut app = three_shelves(1);
    assert_eq!(app.handle(Action::Down), Vec::new());

    assert_eq!(app.handle(Action::ScrollTiles(1)), Vec::new());
    assert_eq!(app.handle(Action::TilesDragEnded), Vec::new());
    assert_eq!(app.selected_name(), "Totoro");
    assert_eq!(
        current_and_first_of_each_row(&app),
        [(0, 0), (1, 1), (0, 0)]
    );

    assert_eq!(app.handle(Action::ScrollTiles(-1)), Vec::new());
    assert_eq!(app.handle(Action::TapTile(0)), Vec::new());
    assert_eq!(app.selected_name(), "Akira");
    assert_eq!(
        current_and_first_of_each_row(&app),
        [(0, 0), (0, 0), (0, 0)]
    );
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// Each row of `app.home()` as its id, its heading and the names of its tiles.
fn rows_as_names(app: &App) -> Vec<(RowId, String, Vec<String>)> {
    app.home()
        .rows
        .into_iter()
        .map(|row| {
            let names = row.tiles.into_iter().map(|tile| tile.name).collect();
            (row.id, row.heading, names)
        })
        .collect()
}

/// The `(row, name)` of every focused tile of `app.home()`.
fn focused_tiles(app: &App) -> Vec<(usize, String)> {
    let home = app.home();
    home.rows
        .into_iter()
        .enumerate()
        .flat_map(|(row, view)| {
            view.tiles
                .into_iter()
                .filter(|tile| tile.focused)
                .map(move |tile| (row, tile.name))
        })
        .collect()
}

#[test]
fn home_gives_a_row_for_each_shelf_in_shelf_order_under_the_name_of_its_shelf() {
    let app = three_shelves(3);

    assert_eq!(
        rows_as_names(&app),
        [
            (RowId::Shelf(0), "Anime".to_owned(), owned(&["A", "B", "C"])),
            (
                RowId::Shelf(1),
                "Films".to_owned(),
                owned(&["Akira", "Totoro"])
            ),
            (RowId::Shelf(2), "TV Shows".to_owned(), owned(&["D", "E"])),
        ]
    );
}

#[test]
fn a_row_of_home_shows_layout_tiles_tiles_from_its_own_first_tile() {
    let mut app = three_shelves(2);
    for action in [Action::Right, Action::Right] {
        let _ = app.handle(action);
    }
    let _ = app.handle(Action::Down);

    let shown: Vec<_> = app
        .home()
        .rows
        .into_iter()
        .map(|row| (row.first, row.tiles.len()))
        .collect();
    assert_eq!(shown, [(1, 2), (0, 2), (0, 2)]);
    let anime: Vec<_> = rows_as_names(&app).remove(0).2;
    assert_eq!(anime, ["B", "C"]);
}

#[test]
fn the_tiles_of_a_row_of_home_are_built_as_the_tiles_of_the_focused_row_are() {
    let mut app = three_shelves(2);

    for action in [None, Some(Action::Down), Some(Action::Right)] {
        if let Some(action) = action {
            let _ = app.handle(action);
        }
        let home = app.home();
        assert_eq!(home.rows[app.browse.home.focused].tiles, app.tiles());
    }
    let films = &app.home().rows[1];
    assert!(films.tiles.iter().all(|tile| tile.film));
    assert!(app.home().rows[0].tiles.iter().all(|tile| !tile.film));
}

#[test]
fn only_the_current_tile_of_the_focused_row_of_home_is_focused() {
    let mut app = three_shelves(3);
    assert_eq!(focused_tiles(&app), [(0, "A".to_owned())]);

    for (action, focused) in [
        (Action::Right, (0, "B")),
        (Action::Down, (1, "Akira")),
        (Action::Right, (1, "Totoro")),
        (Action::Down, (2, "D")),
        (Action::Up, (1, "Totoro")),
        (Action::Up, (0, "B")),
    ] {
        let _ = app.handle(action);
        assert_eq!(
            focused_tiles(&app),
            [(focused.0, focused.1.to_owned())],
            "{action:?}"
        );
    }
}

#[test]
fn no_tile_of_home_is_focused_while_the_quit_dialog_shows() {
    let mut app = three_shelves(3);

    let _ = app.handle(Action::Back);

    assert!(app.quit_dialog().is_some());
    assert!(focused_tiles(&app).is_empty());
    assert_eq!(rows_as_names(&app).len(), 3);
}

#[test]
fn no_tile_of_home_is_focused_while_a_series_page_is_open() {
    let mut app = three_shelves(3);

    let _ = app.handle(Action::Confirm);

    assert_eq!(app.browse.zone, Some(Zone::Grid));
    assert!(focused_tiles(&app).is_empty());
    assert_eq!(rows_as_names(&app).len(), 3);
}

#[test]
fn a_continue_row_has_its_own_heading_and_focus_while_its_twin_tile_has_none() {
    let mut app = three_series(2);
    app.browse.home = Home {
        rows: vec![
            Row {
                id: RowId::Continue,
                items: vec![2, 0],
                current: 0,
                first: 0,
                wraps: false,
            },
            Row {
                id: RowId::Shelf(0),
                items: vec![0, 1, 2],
                current: 2,
                first: 1,
                wraps: false,
            },
        ],
        focused: 1,
        ..Home::default()
    };

    assert_eq!(
        rows_as_names(&app),
        [
            (
                RowId::Continue,
                "Continue watching".to_owned(),
                owned(&["C", "A"])
            ),
            (RowId::Shelf(0), "media".to_owned(), owned(&["B", "C"])),
        ]
    );
    assert_eq!(focused_tiles(&app), [(1, "C".to_owned())]);

    app.browse.home.focused = 0;
    assert_eq!(focused_tiles(&app), [(0, "C".to_owned())]);
}

#[test]
fn home_has_no_rows_before_a_scan_and_for_a_library_without_videos() {
    let mut app = App::new(Path::new("/media"), None);
    assert!(app.home().rows.is_empty());

    app.finish_scan(Vec::new());

    assert!(app.home().rows.is_empty());
}

#[test]
fn a_row_of_home_has_no_message_no_lines_and_the_page_no_scroll_before_the_window_measures() {
    let app = three_shelves(2);

    let home = app.home();

    assert_eq!(home.scroll, 0.0);
    for row in home.rows {
        assert_eq!(row.message, "");
        assert!(!row.wraps);
    }
}

const METRICS: Metrics = Metrics {
    area: 900.0,
    heading: 10.0,
    tile: 100.0,
    message: 20.0,
    row_gap: 3.0,
    line_gap: 7.0,
};

fn row_tops(app: &App) -> Vec<f32> {
    app.home().rows.iter().map(|row| row.top).collect()
}

#[test]
fn the_rows_of_home_lie_on_the_top_of_the_page_until_the_window_measures_its_lengths() {
    let app = three_shelves(2);

    assert_eq!(row_tops(&app), [0.0, 0.0, 0.0]);
}

#[test]
fn home_places_each_row_below_the_rows_above_it_by_the_lengths_the_window_measured() {
    let mut app = three_shelves(2);

    app.set_home_metrics(METRICS);

    assert_eq!(row_tops(&app), [0.0, 113.0, 226.0]);
}

#[test]
fn home_places_an_empty_shelf_by_the_height_of_its_message() {
    let mut app = three_shelves(2);
    app.browse.home = Home::of_shelves(&[shelf_of(0..3), shelf_of(3..3), shelf_of(3..5)]);

    app.set_home_metrics(METRICS);

    assert_eq!(row_tops(&app), [0.0, 113.0, 146.0]);
}

#[test]
fn taking_other_lengths_places_the_rows_again() {
    let mut app = three_shelves(2);
    app.set_home_metrics(METRICS);

    app.set_home_metrics(Metrics {
        tile: 50.0,
        row_gap: 8.0,
        ..METRICS
    });

    assert_eq!(row_tops(&app), [0.0, 68.0, 136.0]);
}

#[test]
fn a_scan_keeps_the_lengths_the_window_measured_before_it() {
    let mut app = App::new(Path::new("/media"), None);
    app.set_home_metrics(METRICS);

    app.finish_scan(THREE_SHELVES.map(video).to_vec());

    assert_eq!(row_tops(&app), [0.0, 113.0, 226.0]);
}

#[test]
fn the_tops_of_rows_do_not_move_with_the_focus() {
    let mut app = three_shelves(2);
    app.set_home_metrics(METRICS);

    for action in [Action::Down, Action::Down, Action::Right, Action::Up] {
        let _ = app.handle(action);
        assert_eq!(row_tops(&app), [0.0, 113.0, 226.0], "{action:?}");
    }
}

fn scroll(app: &App) -> f32 {
    app.home().scroll
}

#[test]
fn home_scrolls_the_page_to_the_top_of_each_row_that_the_focus_reaches_the_last_row_too() {
    let mut app = three_shelves(2);
    app.set_home_metrics(METRICS);
    assert_eq!(scroll(&app), 0.0);

    for (action, scroll_to) in [
        (Action::Down, 113.0),
        (Action::Down, 226.0),
        (Action::Down, 226.0),
        (Action::Up, 113.0),
        (Action::Up, 0.0),
        (Action::Up, 0.0),
    ] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        assert_eq!(scroll(&app), scroll_to, "{action:?}");
    }
}

#[test]
fn the_page_keeps_its_scroll_while_the_focus_moves_along_its_row() {
    let mut app = three_shelves(1);
    app.set_home_metrics(METRICS);
    let _ = app.handle(Action::Down);

    for action in [
        Action::Right,
        Action::PageDown,
        Action::Left,
        Action::PageUp,
    ] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        assert_eq!(scroll(&app), 113.0, "{action:?}");
    }
}

#[test]
fn taking_lengths_scrolls_the_page_to_the_focused_row_again() {
    let mut app = three_shelves(2);
    let _ = app.handle(Action::Down);
    let _ = app.handle(Action::Down);
    assert_eq!(scroll(&app), 0.0);

    app.set_home_metrics(METRICS);
    assert_eq!(scroll(&app), 226.0);

    app.set_home_metrics(Metrics {
        tile: 50.0,
        row_gap: 8.0,
        ..METRICS
    });
    assert_eq!(scroll(&app), 136.0);
}

#[test]
fn a_scan_scrolls_the_page_to_the_row_that_it_focuses() {
    let mut store = Store::default();
    store.entry_mut("Films/Totoro (1988).mkv").last_played = Some(9);
    let mut app = App::new(Path::new("/media"), None);
    app.set_home_metrics(METRICS);
    app.set_progress(store);

    app.finish_scan(THREE_SHELVES.map(video).to_vec());

    assert_eq!(app.browse.home.focused, 1);
    assert_eq!(scroll(&app), 113.0);
}

#[test]
fn a_scan_keeps_the_page_at_the_top_when_it_focuses_the_first_row() {
    let mut app = App::new(Path::new("/media"), None);
    app.set_home_metrics(METRICS);

    app.finish_scan(THREE_SHELVES.map(video).to_vec());

    assert_eq!(scroll(&app), 0.0);
}

/// Two empty shelves, then a shelf of the series `A` and `B`, then one of `C`, in an app with
/// `METRICS` but for its `area`.
fn tiles_below_two_empty_shelves(area: f32) -> App {
    let mut app = three_series(2);
    app.browse.home = Home::of_shelves(&[
        shelf_of(0..0),
        shelf_of(0..0),
        shelf_of(0..2),
        shelf_of(2..3),
    ]);
    app.set_home_metrics(Metrics { area, ..METRICS });
    app
}

#[test]
fn the_page_shows_the_empty_rows_above_the_first_row_with_tiles_while_that_row_fits_the_area() {
    let mut app = tiles_below_two_empty_shelves(176.0);
    assert_eq!(app.browse.home.focused, 2);
    assert_eq!(scroll(&app), 0.0);

    app.set_home_metrics(Metrics {
        area: 175.0,
        ..METRICS
    });
    assert_eq!(scroll(&app), 66.0);
}

#[test]
fn the_page_leaves_the_empty_rows_above_once_the_focus_moves_below_the_first_row_with_tiles() {
    let mut app = tiles_below_two_empty_shelves(900.0);

    for (action, scroll_to) in [(Action::Down, 179.0), (Action::Up, 0.0)] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        assert_eq!(scroll(&app), scroll_to, "{action:?}");
    }
}

#[test]
fn a_rebuilt_home_scrolls_to_its_focused_row_by_the_lengths_it_kept() {
    let shelves = [shelf_of(0..0), shelf_of(0..3)];
    let home = |area| Home {
        metrics: Metrics { area, ..METRICS },
        ..Home::default()
    };

    assert_eq!(home(900.0).rebuilt(&shelves, 2).scroll, 0.0);
    assert_eq!(home(100.0).rebuilt(&shelves, 2).scroll, 33.0);
}

/// `count` series of two episodes each, `S00` on, the only shelf of the library, scanned with
/// `tiles` tiles across.
fn one_shelf(count: usize, tiles: usize) -> App {
    let files: Vec<String> = (0..count)
        .flat_map(|series| {
            (1..=2).map(move |episode| format!("S{series:02}/S{series:02} - {episode:02}.mkv"))
        })
        .collect();
    scanned(&files.iter().map(String::as_str).collect::<Vec<_>>(), tiles)
}

/// The series that has the focus after each of `actions`.
fn series_after_each(app: &mut App, actions: &[Action]) -> Vec<Option<usize>> {
    actions
        .iter()
        .map(|&action| {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            app.selected_series()
        })
        .collect()
}

fn names_of_tiles(app: &App) -> Vec<String> {
    app.tiles().into_iter().map(|tile| tile.name).collect()
}

#[test]
fn the_row_of_a_library_of_one_shelf_wraps_and_a_scan_of_several_shelves_wraps_no_row() {
    let wraps = |app: &App| -> Vec<bool> { app.home().rows.iter().map(|row| row.wraps).collect() };

    assert_eq!(wraps(&one_shelf(3, 2)), [true]);
    assert_eq!(wraps(&three_shelves(2)), [false, false, false]);
}

/// An app over the roots `/media` and `/other`, scanned with `media` series of two episodes below
/// the first and `other` below the second, with two tiles across.
fn two_roots(media: usize, other: usize) -> App {
    let roots = Roots {
        folders: vec![PathBuf::from("/media"), PathBuf::from("/other")],
        unreadable: Vec::new(),
    };
    let videos_below = |root: &'static str, count: usize| {
        (0..count).flat_map(move |series| {
            (1..=2).map(move |episode| {
                let path = format!("{root}/S{series:02}/S{series:02} - {episode:02}.mkv");
                Video::new(Path::new(root), PathBuf::from(path), 0)
            })
        })
    };
    let mut app = App::with_roots(&roots, None);
    app.set_layout(Layout {
        tiles: 2,
        columns: 1,
        rows: 1,
    });
    app.finish_scan(
        videos_below("/media", media)
            .chain(videos_below("/other", other))
            .collect(),
    );
    app
}

#[test]
fn several_roots_never_wrap_so_down_leaves_the_row_instead_of_moving_a_line() {
    let mut one_with_videos = two_roots(4, 0);
    let mut both_with_videos = two_roots(3, 1);

    for app in [&one_with_videos, &both_with_videos] {
        let wraps: Vec<bool> = app.home().rows.iter().map(|row| row.wraps).collect();
        assert_eq!(wraps, [false, false]);
    }
    assert_eq!(
        series_after_each(&mut one_with_videos, &[Action::Down]),
        [Some(0)]
    );
    assert_eq!(
        series_after_each(&mut both_with_videos, &[Action::Down]),
        [Some(3)]
    );
}

#[test]
fn up_and_down_move_one_line_of_the_only_shelf_in_the_column_and_stop_on_its_first_and_last_line() {
    for (up, down) in [
        (Action::Up, Action::Down),
        (Action::MoveUp, Action::MoveDown),
    ] {
        let mut app = one_shelf(8, 3);

        let after_each =
            series_after_each(&mut app, &[Action::Right, down, down, down, up, up, up]);

        assert_eq!(
            after_each,
            [1, 4, 7, 7, 4, 1, 1].map(Some),
            "{up:?} and {down:?}"
        );
        assert_eq!(app.zone(), Some(Zone::Series));
    }
}

#[test]
fn down_from_a_column_that_the_last_line_lacks_goes_to_its_last_tile() {
    let mut app = one_shelf(8, 3);
    let actions = [
        Action::Right,
        Action::Right,
        Action::Down,
        Action::Down,
        Action::Up,
    ];

    assert_eq!(
        series_after_each(&mut app, &actions),
        [1, 2, 5, 7, 4].map(Some)
    );
}

#[test]
fn left_and_right_flow_across_the_lines_of_the_only_shelf_and_stop_at_its_ends() {
    let mut app = one_shelf(8, 3);
    let rights = [Action::Right; 9];
    let lefts = [Action::Left; 9];

    assert_eq!(
        series_after_each(&mut app, &rights),
        [1, 2, 3, 4, 5, 6, 7, 7, 7].map(Some)
    );
    assert_eq!(
        series_after_each(&mut app, &lefts),
        [6, 5, 4, 3, 2, 1, 0, 0, 0].map(Some)
    );
}

/// The only shelf of 20 series, `S00` to `S19`, three across: seven lines, the last of `S18` and
/// `S19`, placed by `METRICS` with a rows area of `area`.
fn seven_lines_in_an_area_of(area: f32) -> App {
    let mut app = one_shelf(20, 3);
    app.set_home_metrics(Metrics { area, ..METRICS });
    app
}

/// A rows area that holds two whole lines of `METRICS` and the gap between them.
const TWO_LINES: f32 = 207.0;

#[test]
fn a_page_of_the_only_shelf_moves_as_many_lines_as_fit_the_rows_area_in_the_column() {
    let mut app = seven_lines_in_an_area_of(TWO_LINES);
    let (down, up) = (Action::PageDown, Action::PageUp);

    let after_each = series_after_each(&mut app, &[Action::Right, down, down, down, down]);
    assert_eq!(after_each, [1, 7, 13, 19, 19].map(Some));

    let after_each = series_after_each(&mut app, &[up, up, up, up]);
    assert_eq!(after_each, [13, 7, 1, 1].map(Some));
}

#[test]
fn a_page_down_to_a_last_line_that_lacks_the_column_lands_on_its_last_tile() {
    let mut app = seven_lines_in_an_area_of(TWO_LINES);
    let (right, down) = (Action::Right, Action::PageDown);

    let after_each = series_after_each(&mut app, &[right, right, down, down, down, down]);

    assert_eq!(after_each, [1, 2, 8, 14, 19, 19].map(Some));
    assert_eq!(series_after_each(&mut app, &[Action::PageUp]), [Some(13)]);
}

#[test]
fn a_page_that_would_pass_the_first_or_last_line_stops_on_it_in_the_same_column() {
    let mut app = seven_lines_in_an_area_of(TWO_LINES);
    let (line_down, page_down) = (Action::Down, Action::PageDown);

    let after_each = series_after_each(&mut app, &[line_down, Action::PageUp]);
    assert_eq!(after_each, [3, 0].map(Some));

    let actions = [line_down; 5].into_iter().chain([page_down, page_down]);
    let after_each = series_after_each(&mut app, &actions.collect::<Vec<_>>());
    assert_eq!(after_each, [3, 6, 9, 12, 15, 18, 18].map(Some));
}

#[test]
fn a_page_of_the_only_shelf_holds_at_least_one_line_and_at_most_every_line_of_the_rows_area() {
    let cases = [
        ("unmeasured", one_shelf(20, 3), [4, 7]),
        ("a line cut", seven_lines_in_an_area_of(50.0), [4, 7]),
        ("every line", seven_lines_in_an_area_of(900.0), [19, 19]),
    ];

    for (label, mut app, [first, second]) in cases {
        let actions = [Action::Right, Action::PageDown, Action::PageDown];

        let after_each = series_after_each(&mut app, &actions);

        assert_eq!(after_each, [1, first, second].map(Some), "{label}");
    }
}

#[test]
fn a_page_of_the_only_shelf_scrolls_the_page_to_the_line_that_it_lands_on() {
    let mut app = seven_lines_in_an_area_of(TWO_LINES);
    let mut scrolls = Vec::new();

    for action in [
        Action::PageDown,
        Action::PageDown,
        Action::PageUp,
        Action::PageUp,
    ] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        scrolls.push(scroll(&app));
    }

    assert_eq!(scrolls, [10.0 + 214.0, 10.0 + 428.0, 10.0 + 214.0, 0.0]);
}

#[test]
fn a_page_of_a_row_that_does_not_wrap_is_a_line_of_tiles_whatever_the_area_holds() {
    let mut app = two_roots(8, 1);
    app.set_home_metrics(METRICS);
    let (down, up) = (Action::PageDown, Action::PageUp);

    let after_each = series_after_each(&mut app, &[down, down, down, down, down, up]);

    assert_eq!(after_each, [2, 4, 6, 7, 7, 5].map(Some));
}

#[test]
fn the_only_shelf_hands_its_focused_line_as_its_tiles_and_its_first_tile() {
    let mut app = one_shelf(8, 3);
    app.set_home_metrics(Metrics {
        area: 100.0,
        ..METRICS
    });
    let line_of_the_focus = |app: &App| {
        let focused = app.tiles().iter().position(|tile| tile.focused);
        let row = app.home().rows.remove(0);
        (names_of_tiles(app), focused, app.first_tile(), row.first)
    };
    assert_eq!(
        line_of_the_focus(&app),
        (owned(&["S00", "S01", "S02"]), Some(0), 0, 0)
    );

    let _ = series_after_each(&mut app, &[Action::Right, Action::Down]);
    assert_eq!(
        line_of_the_focus(&app),
        (owned(&["S03", "S04", "S05"]), Some(1), 3, 3)
    );

    let _ = series_after_each(&mut app, &[Action::Down]);
    assert_eq!(
        line_of_the_focus(&app),
        (owned(&["S06", "S07"]), Some(1), 6, 6)
    );
    assert_eq!(rows_as_names(&app)[0].2, ["S06", "S07"]);
}

#[test]
fn a_new_width_cuts_the_lines_of_the_only_shelf_again_around_the_focused_tile() {
    let mut app = one_shelf(8, 3);
    let _ = series_after_each(&mut app, &[Action::Right, Action::Down]);
    assert_eq!(app.selected_series(), Some(4));
    let layout = |tiles| Layout {
        tiles,
        columns: 1,
        rows: 1,
    };

    app.set_layout(layout(2));
    assert_eq!(
        (app.first_tile(), names_of_tiles(&app)),
        (4, owned(&["S04", "S05"]))
    );

    app.set_layout(layout(4));
    assert_eq!(
        (app.first_tile(), names_of_tiles(&app)),
        (4, owned(&["S04", "S05", "S06", "S07"]))
    );
    assert_eq!(app.selected_series(), Some(4));
}

#[test]
fn a_tap_reaches_a_tile_of_the_focused_line_of_the_only_shelf() {
    let mut app = one_shelf(8, 3);
    let _ = series_after_each(&mut app, &[Action::Right, Action::Down]);

    let taps = [Action::TapTile(2), Action::TapTile(0)];
    assert_eq!(series_after_each(&mut app, &taps), [5, 3].map(Some));

    let _ = series_after_each(&mut app, &[Action::Down, Action::Down]);
    assert_eq!(app.selected_series(), Some(6));
    let taps = [Action::TapTile(1), Action::TapTile(2)];
    assert_eq!(series_after_each(&mut app, &taps), [7, 7].map(Some));
}

#[test]
fn a_sideways_drag_leaves_the_focus_and_the_line_of_the_only_shelf_where_they_are() {
    let mut app = one_shelf(8, 3);
    let _ = series_after_each(&mut app, &[Action::Right, Action::Down]);

    let after_the_drag = series_after_each(&mut app, &[Action::ScrollTiles(-2)]);
    assert_eq!((after_the_drag, app.first_tile()), (vec![Some(4)], 3));

    let after_its_end = series_after_each(&mut app, &[Action::TilesDragEnded]);
    assert_eq!((after_its_end, app.first_tile()), (vec![Some(4)], 3));
}

#[test]
fn up_from_the_first_line_and_down_from_the_last_line_of_a_wrapping_row_go_to_the_next_row_with_tiles()
 {
    let mut app = one_shelf(8, 3);
    let wrapping = Row {
        wraps: true,
        ..row_of(&[0, 1, 2, 3, 4, 5, 6, 7], 4, 0)
    };
    app.browse.home = Home {
        rows: vec![
            row_of(&[5, 6], 1, 0),
            wrapping,
            row_of(&[], 0, 0),
            row_of(&[3, 2], 0, 0),
        ],
        focused: 1,
        ..Home::default()
    };
    let actions = [
        Action::Up,
        Action::Up,
        Action::Up,
        Action::Down,
        Action::Down,
        Action::Down,
        Action::Down,
        Action::Down,
        Action::Up,
    ];
    let places: Vec<(usize, Option<usize>)> = actions
        .iter()
        .map(|&action| {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            (app.browse.home.focused, app.selected_series())
        })
        .collect();

    assert_eq!(
        places,
        [
            (1, Some(1)),
            (0, Some(6)),
            (0, Some(6)),
            (1, Some(1)),
            (1, Some(4)),
            (1, Some(7)),
            (3, Some(3)),
            (3, Some(3)),
            (1, Some(7)),
        ]
    );
}

/// The series `S00` to `S07` as the shelf grid of `tiles` tiles across, below a row of `S05` and
/// `S06` and above a row of `S03` and `S02`, the grid focused on `S00`, placed by `METRICS`.
fn grid_between_two_rows(tiles: usize) -> App {
    let mut app = one_shelf(8, tiles);
    app.browse.home = Home {
        rows: vec![
            row_of(&[5, 6], 0, 0),
            Row {
                wraps: true,
                ..row_of(&[0, 1, 2, 3, 4, 5, 6, 7], 0, 0)
            },
            row_of(&[3, 2], 0, 0),
        ],
        focused: 1,
        ..Home::default()
    };
    app.set_home_metrics(METRICS);
    app
}

#[test]
fn home_places_each_row_below_every_line_of_the_shelf_grid_above_it() {
    let app = grid_between_two_rows(3);

    assert_eq!(row_tops(&app), [0.0, 113.0, 113.0 + 327.0]);
}

#[test]
fn home_places_the_rows_again_when_a_new_width_changes_the_lines_of_the_shelf_grid() {
    let mut app = grid_between_two_rows(3);

    app.set_layout(Layout {
        tiles: 2,
        columns: 1,
        rows: 1,
    });

    assert_eq!(
        row_tops(&app),
        [0.0, 113.0, 113.0 + 10.0 + 400.0 + 21.0 + 3.0]
    );
}

#[test]
fn home_scrolls_the_page_to_the_line_of_the_focus_in_the_shelf_grid_and_to_the_row_on_its_first() {
    let mut app = grid_between_two_rows(3);
    assert_eq!(scroll(&app), 113.0);

    for (action, scroll_to) in [
        (Action::Down, 230.0),
        (Action::Down, 337.0),
        (Action::Down, 113.0 + 327.0),
        (Action::Up, 337.0),
        (Action::Up, 230.0),
        (Action::Up, 113.0),
        (Action::Up, 0.0),
    ] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        assert_eq!(scroll(&app), scroll_to, "{action:?}");
    }
}

#[test]
fn the_page_follows_each_move_that_crosses_a_line_of_the_shelf_grid_and_no_other() {
    let mut app = grid_between_two_rows(3);
    let moves = [
        (Action::Right, 113.0),
        (Action::Right, 113.0),
        (Action::Right, 230.0),
        (Action::PageDown, 337.0),
        (Action::PageUp, 113.0),
        (Action::Left, 113.0),
        (Action::Down, 230.0),
        (Action::TapTile(2), 230.0),
        (Action::TapTile(0), 230.0),
    ];

    for (action, scroll_to) in moves {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        assert_eq!(scroll(&app), scroll_to, "{action:?}");
    }
}

#[test]
fn taking_other_lengths_scrolls_the_page_to_the_focused_line_of_the_shelf_grid_again() {
    let mut app = grid_between_two_rows(3);
    let _ = series_after_each(&mut app, &[Action::Down, Action::Down]);
    assert_eq!(scroll(&app), 337.0);

    app.set_home_metrics(Metrics {
        tile: 50.0,
        line_gap: 2.0,
        ..METRICS
    });

    assert_eq!(scroll(&app), 63.0 + 10.0 + 2.0 * 52.0);
}

#[test]
fn a_new_width_scrolls_the_page_to_the_line_that_the_focused_tile_is_on_by_then() {
    let mut app = grid_between_two_rows(3);
    let _ = series_after_each(&mut app, &[Action::Down, Action::Down, Action::Right]);
    assert_eq!((app.selected_series(), scroll(&app)), (Some(7), 337.0));

    app.set_layout(Layout {
        tiles: 2,
        columns: 1,
        rows: 1,
    });
    assert_eq!(scroll(&app), 113.0 + 10.0 + 3.0 * 107.0);

    app.set_layout(Layout {
        tiles: 8,
        columns: 1,
        rows: 1,
    });
    assert_eq!(scroll(&app), 113.0);
}

#[test]
fn a_scan_scrolls_the_page_to_the_line_of_the_series_played_last_in_the_shelf_grid() {
    let mut store = Store::default();
    store.entry_mut("S05/S05 - 02.mkv").last_played = Some(9);
    let mut app = App::new(Path::new("/media"), None);
    app.set_layout(Layout {
        tiles: 3,
        columns: 1,
        rows: 1,
    });
    app.set_home_metrics(METRICS);
    app.set_progress(store);
    let files: Vec<String> = (0..8)
        .flat_map(|series| {
            (1..=2).map(move |episode| format!("S{series:02}/S{series:02} - {episode:02}.mkv"))
        })
        .collect();

    app.finish_scan(files.iter().map(|file| video(file)).collect());

    assert_eq!(app.selected_series(), Some(5));
    assert_eq!(scroll(&app), 10.0 + 107.0);
}

/// The names of the tiles of the shelf grid that `app.home()` hands, with the position of the
/// first, and the names of the focused ones.
fn grid_tiles(app: &App) -> (usize, Vec<String>, Vec<String>) {
    let row = app.home().rows.remove(0);
    let focused = row.tiles.iter().filter(|tile| tile.focused);
    let focused = focused.map(|tile| tile.name.clone()).collect();
    let names = row.tiles.into_iter().map(|tile| tile.name).collect();
    (row.first, names, focused)
}

#[test]
fn the_shelf_grid_hands_the_lines_from_the_first_that_shows_to_the_one_the_area_cuts() {
    let mut app = one_shelf(8, 3);
    app.set_home_metrics(Metrics {
        area: 220.0,
        ..METRICS
    });
    let each = [
        (
            None,
            (0, &["S00", "S01", "S02", "S03", "S04", "S05"][..], "S00"),
        ),
        (
            Some(Action::Down),
            (3, &["S03", "S04", "S05", "S06", "S07"], "S03"),
        ),
        (Some(Action::Down), (6, &["S06", "S07"], "S06")),
        (
            Some(Action::Up),
            (3, &["S03", "S04", "S05", "S06", "S07"], "S03"),
        ),
        (
            Some(Action::Up),
            (0, &["S00", "S01", "S02", "S03", "S04", "S05"], "S00"),
        ),
    ];

    for (action, (first, names, focused)) in each {
        if let Some(action) = action {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        }
        let expected = (first, owned(names), owned(&[focused]));
        assert_eq!(grid_tiles(&app), expected, "{action:?}");
    }
}

#[test]
fn a_line_that_starts_below_the_rows_area_is_not_handed_and_one_that_it_cuts_is() {
    let mut app = one_shelf(8, 3);
    let handed = |app: &mut App, area| {
        app.set_home_metrics(Metrics { area, ..METRICS });
        grid_tiles(app).1.len()
    };

    assert_eq!(handed(&mut app, 100.0), 3);
    assert_eq!(handed(&mut app, 117.0), 3);
    assert_eq!(handed(&mut app, 118.0), 6);
}

#[test]
fn a_shelf_grid_below_the_focused_row_hands_the_lines_that_start_within_the_area() {
    let mut app = grid_between_two_rows(3);
    let _ = series_after_each(&mut app, &[Action::Up]);
    assert_eq!(scroll(&app), 0.0);
    let grid_after = |app: &mut App, area| {
        app.set_home_metrics(Metrics { area, ..METRICS });
        let row = app.home().rows.remove(1);
        (
            row.first,
            row.tiles.len(),
            row.tiles.iter().any(|tile| tile.focused),
        )
    };

    assert_eq!(grid_after(&mut app, 123.0), (0, 0, false));
    assert_eq!(grid_after(&mut app, 124.0), (0, 3, false));
    assert_eq!(grid_after(&mut app, 231.0), (0, 6, false));
    assert_eq!(grid_after(&mut app, 900.0), (0, 8, false));
}

#[test]
fn the_shelf_grid_hands_no_tile_until_the_window_measures_its_lengths() {
    let app = one_shelf(8, 3);

    assert_eq!(grid_tiles(&app), (0, Vec::new(), Vec::new()));
}

#[test]
fn a_row_that_does_not_wrap_hands_its_tiles_whatever_the_area_shows() {
    let mut app = three_shelves(2);
    let handed = |app: &App| rows_as_names(app).remove(0).2;
    assert_eq!(handed(&app), ["A", "B"]);

    app.set_home_metrics(Metrics {
        area: 1.0,
        ..METRICS
    });

    assert_eq!(handed(&app), ["A", "B"]);
}
