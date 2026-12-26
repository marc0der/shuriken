//! The home screen after a scan: the Continue watching row and the tile that has the focus
//! (`specs/026-home-screen.md, FR-8`).

use super::support::*;
use super::*;
use crate::app::QuitChoice;

/// The series `A`, `B` and `C` of two episodes each, which fill one root.
const THREE_SERIES: [&str; 6] = [
    "A/A - 01.mkv",
    "A/A - 02.mkv",
    "B/B - 01.mkv",
    "B/B - 02.mkv",
    "C/C - 01.mkv",
    "C/C - 02.mkv",
];

/// An app over an empty root and `/media`, so that the first shelf is empty.
fn over_an_empty_root_then_media() -> App {
    let roots = Roots {
        folders: vec![PathBuf::from("/empty"), PathBuf::from("/media")],
        unreadable: Vec::new(),
    };
    App::with_roots(&roots, None)
}

#[test]
fn a_scan_without_progress_adds_no_continue_watching_row_and_focuses_the_first_shelf() {
    let app = three_shelves_after(&[]);

    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    assert_eq!(app.selected_series(), Some(0));
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "A".to_owned())]
    );
}

#[test]
fn a_scan_with_progress_puts_continue_watching_first_newest_played_first() {
    let app = three_shelves_after(&[
        (B_1, played_at(5)),
        (TOTORO, unfinished_at(7)),
        (E_1, played_at(9)),
    ]);

    assert_eq!(
        row_ids(&app),
        [
            RowId::Continue,
            RowId::Shelf(0),
            RowId::Shelf(1),
            RowId::Shelf(2)
        ]
    );
    assert_eq!(
        items_of_each_row(&app),
        [
            vec![6, TOTORO_INDEX, 1],
            vec![0, 1, 2],
            vec![3, 4],
            vec![5, 6]
        ]
    );
}

#[test]
fn a_scan_with_progress_gives_continue_watching_its_heading_and_leaves_the_others_theirs() {
    let app = three_shelves_after(&[(B_1, played_at(5))]);

    let headings: Vec<String> = app.home().rows.into_iter().map(|row| row.heading).collect();

    assert_eq!(
        headings,
        ["Continue watching", "Anime", "Films", "TV Shows"]
    );
}

#[test]
fn a_scan_with_progress_focuses_the_first_tile_of_continue_watching_alone() {
    let app = three_shelves_after(&[
        (B_1, played_at(5)),
        (TOTORO, unfinished_at(7)),
        (E_1, played_at(9)),
    ]);

    assert_eq!(app.selected_series(), Some(6));
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "E".to_owned())]
    );
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0); 4]);
}

#[test]
fn a_scan_whose_progress_leaves_nothing_to_continue_adds_no_row_and_focuses_the_first_shelf() {
    let last_episode_watched = Entry {
        watched: true,
        ..played_at(9)
    };
    let app = three_shelves_after(&[(TOTORO, played_at(7)), (E_2, last_episode_watched)]);

    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "A".to_owned())]
    );
}

#[test]
fn a_scan_of_one_shelf_with_progress_keeps_the_grid_below_continue_watching() {
    let files: Vec<String> = (0..8)
        .flat_map(|series| {
            (1..=2).map(move |episode| format!("S{series:02}/S{series:02} - {episode:02}.mkv"))
        })
        .collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();

    let app = scanned_over(
        App::new(Path::new("/media"), None),
        &files,
        3,
        &[("S05/S05 - 02.mkv", played_at(9))],
    );

    assert_eq!(row_ids(&app), [RowId::Continue, RowId::Shelf(0)]);
    let wraps: Vec<bool> = app.home().rows.iter().map(|row| row.wraps).collect();
    assert_eq!(wraps, [false, true]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "S05".to_owned())]
    );
}

#[test]
fn a_scan_that_leaves_the_first_shelf_empty_focuses_the_first_tile_of_the_first_shelf_with_items() {
    let app = scanned_over(over_an_empty_root_then_media(), &THREE_SERIES, 2, &[]);

    assert_eq!(app.browse.home.focused, 1);
    assert_eq!(app.selected_series(), Some(0));
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(1), "A".to_owned())]
    );
}

#[test]
fn a_scan_that_finishes_under_the_quit_dialog_leaves_it_open_and_cancel_focuses_the_first_tile() {
    let mut app = App::new(Path::new("/media"), None);
    app.set_layout(Layout {
        tiles: 2,
        columns: 1,
        rows: 1,
    });
    assert_eq!(app.handle(Action::Back), Vec::new());

    app.finish_scan(THREE_SHELVES.map(video).to_vec());

    assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel));
    assert_eq!(focused_tiles_by_id(&app), []);
    assert_eq!(app.handle(Action::Back), Vec::new());
    assert_eq!(app.quit_dialog(), None);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "A".to_owned())]
    );
}

#[test]
fn continue_watching_comes_before_an_empty_first_shelf_and_has_the_focus() {
    let app = scanned_over(
        over_an_empty_root_then_media(),
        &THREE_SERIES,
        2,
        &[("B/B - 01.mkv", played_at(5))],
    );

    assert_eq!(
        row_ids(&app),
        [RowId::Continue, RowId::Shelf(0), RowId::Shelf(1)]
    );
    assert_eq!(app.browse.home.focused, 0);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "B".to_owned())]
    );
}

#[test]
fn the_page_starts_at_the_top_when_continue_watching_has_the_focus_and_places_the_rows_below_it() {
    let mut app = App::new(Path::new("/media"), None);
    app.set_home_metrics(Metrics {
        area: 50.0,
        ..METRICS
    });

    let app = scanned_over(app, &THREE_SHELVES, 2, &[(B_1, played_at(5))]);

    assert_eq!(scroll(&app), 0.0);
    assert_eq!(row_tops(&app), [0.0, 113.0, 226.0, 339.0]);
}

#[test]
fn the_page_shows_an_empty_first_shelf_while_the_first_row_with_tiles_fits_the_area() {
    let mut app = over_an_empty_root_then_media();
    app.set_home_metrics(METRICS);

    let app = scanned_over(app, &THREE_SERIES, 2, &[]);

    assert_eq!(row_tops(&app), [0.0, 33.0]);
    assert_eq!(scroll(&app), 0.0);
}

#[test]
fn the_page_scrolls_back_to_the_top_when_continue_watching_takes_the_focus_below_an_empty_shelf() {
    let mut app = over_an_empty_root_then_media();
    app.set_home_metrics(Metrics {
        area: 100.0,
        ..METRICS
    });

    let app = scanned_over(app, &THREE_SERIES, 2, &[("B/B - 01.mkv", played_at(5))]);

    assert_eq!(scroll(&app), 0.0);
    assert_eq!(row_tops(&app), [0.0, 113.0, 146.0]);
}

#[test]
fn the_page_scrolls_to_the_first_row_with_tiles_when_it_does_not_fit_below_an_empty_shelf() {
    let mut app = over_an_empty_root_then_media();
    app.set_home_metrics(Metrics {
        area: 100.0,
        ..METRICS
    });

    let app = scanned_over(app, &THREE_SERIES, 2, &[]);

    assert_eq!(scroll(&app), 33.0);
}

#[test]
fn working_the_row_out_again_replaces_it_and_never_holds_two() {
    let mut app = three_shelves_after(&[(B_1, played_at(5))]);
    assert_eq!(items_of_each_row(&app)[0], [1]);

    app.set_progress(store_of(&[(E_1, played_at(9)), (AKIRA, unfinished_at(2))]));
    app.show_home();

    assert_eq!(row_ids(&app)[..2], [RowId::Continue, RowId::Shelf(0)]);
    assert_eq!(items_of_each_row(&app)[0], [6, AKIRA_INDEX]);
    assert_eq!(row_ids(&app).len(), 4);

    app.set_progress(Store::default());
    app.show_home();

    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
}

#[test]
fn working_the_row_out_again_focuses_the_first_tile_of_continue_watching_and_scrolls_it_back() {
    let mut app = three_shelves_after(&[
        (B_1, played_at(5)),
        (TOTORO, unfinished_at(7)),
        (E_1, played_at(9)),
    ]);
    press(&mut app, &[Action::Right, Action::Right]);
    assert_eq!(current_and_first_of_each_row(&app)[0], (2, 1));

    app.show_home();

    assert_eq!(current_and_first_of_each_row(&app), [(0, 0); 4]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "E".to_owned())]
    );
}

#[test]
fn working_the_row_out_again_without_items_focuses_the_first_shelf_again() {
    let mut app = three_shelves_after(&[]);
    press(&mut app, &[Action::Down, Action::Right]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(1), "Totoro".to_owned())]
    );

    app.show_home();

    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "A".to_owned())]
    );
}

/// The `(row, watched, bar)` of every tile named `name` that `app.home()` hands.
fn tiles_named(app: &App, name: &str) -> Vec<(RowId, bool, Option<f32>)> {
    let rows = app.home().rows;
    rows.into_iter()
        .flat_map(|row| {
            let id = row.id;
            let named = row.tiles.into_iter().filter(|tile| tile.name == name);
            named
                .map(move |tile| (id, tile.watched, tile.progress))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn a_mark_on_a_film_tile_of_continue_watching_changes_its_twin_and_no_row() {
    let mut app = three_shelves_after(&[(TOTORO, unfinished_at(7))]);
    let rows_before = items_of_each_row(&app);
    assert_eq!(
        tiles_named(&app, "Totoro"),
        [
            (RowId::Continue, false, Some(0.25)),
            (RowId::Shelf(1), false, Some(0.25)),
        ]
    );

    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);

    assert_eq!(
        tiles_named(&app, "Totoro"),
        [
            (RowId::Continue, true, Some(1.0)),
            (RowId::Shelf(1), true, Some(1.0)),
        ]
    );
    assert_eq!(items_of_each_row(&app), rows_before);
    assert_eq!(row_ids(&app).len(), 4);
}

#[test]
fn a_mark_on_a_film_tile_of_its_shelf_changes_its_twin_in_continue_watching_and_no_row() {
    let mut app = three_shelves_after(&[(TOTORO, unfinished_at(7))]);
    let rows_before = items_of_each_row(&app);
    press(&mut app, &[Action::Down, Action::Down, Action::Right]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(1), "Totoro".to_owned())]
    );

    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);

    assert_eq!(
        tiles_named(&app, "Totoro"),
        [
            (RowId::Continue, true, Some(1.0)),
            (RowId::Shelf(1), true, Some(1.0)),
        ]
    );
    assert_eq!(items_of_each_row(&app), rows_before);
}

#[test]
fn a_mark_on_an_episode_changes_the_label_of_both_tiles_of_its_series_and_no_row() {
    let mut app = three_shelves_after(&[(B_1, played_at(5))]);
    let rows_before = items_of_each_row(&app);
    let labels = |app: &App| -> Vec<(RowId, String)> {
        let rows = app.home().rows;
        let tiles = rows.into_iter().flat_map(|row| {
            let id = row.id;
            let named = row.tiles.into_iter().filter(|tile| tile.name == "B");
            named.map(move |tile| (id, tile.meta)).collect::<Vec<_>>()
        });
        tiles.collect()
    };
    assert_eq!(
        labels(&app),
        [
            (RowId::Continue, "S1, E1".to_owned()),
            (RowId::Shelf(0), "S1, E1".to_owned())
        ]
    );
    press(&mut app, &[Action::Down, Action::Right, Action::Confirm]);
    assert_eq!(app.card(), Some(0));

    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);

    assert_eq!(
        labels(&app),
        [
            (RowId::Continue, "S1, E2".to_owned()),
            (RowId::Shelf(0), "S1, E2".to_owned())
        ]
    );
    assert_eq!(items_of_each_row(&app), rows_before);
}
