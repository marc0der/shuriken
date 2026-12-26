//! The end of a vertical drag of the home screen's page: when the focus stays, which line it moves
//! to and which tile of that line (`specs/026-home-screen.md, FR-11`).

use super::support::*;
use super::*;

/// `three_shelves` with two tiles across and `METRICS` but for its `area`: the rows lie at 0, 113
/// and 226, and their tiles, each 100 high, start 10 below those.
fn three_rows_in_an_area_of(area: f32) -> App {
    let mut app = three_shelves(2);
    app.set_home_metrics(Metrics { area, ..METRICS });
    assert_eq!(row_tops(&app), [0.0, 113.0, 226.0]);
    app
}

/// The focused row and the series of its current tile.
fn focus_of(app: &App) -> (usize, Option<usize>) {
    (app.browse.home.focused, app.selected_series())
}

/// Drags the page by `by` lines and lets go.
fn drag_page(app: &mut App, by: i32) {
    press(app, &[Action::ScrollPage(by), Action::PageDragEnded]);
}

#[test]
fn a_drag_that_ends_with_the_focused_line_whole_in_the_rows_area_moves_nothing() {
    let mut app = three_rows_in_an_area_of(900.0);
    press(&mut app, &[Action::Down]);
    assert_eq!((scroll(&app), focus_of(&app)), (113.0, (1, Some(3))));

    drag_page(&mut app, -1);

    assert_eq!((scroll(&app), focus_of(&app)), (0.0, (1, Some(3))));
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0); 3]);
}

#[test]
fn a_line_that_ends_on_the_bottom_edge_of_the_rows_area_shows_whole_and_one_that_ends_below_does_not()
 {
    let focused_after_a_drag_in = |area| {
        let mut app = three_rows_in_an_area_of(area);
        press(&mut app, &[Action::Down]);
        drag_page(&mut app, -1);
        focus_of(&app)
    };

    assert_eq!(focused_after_a_drag_in(223.0), (1, Some(3)));
    assert_eq!(focused_after_a_drag_in(222.0), (0, Some(0)));
}

#[test]
fn a_drag_that_cuts_the_focused_line_at_the_top_focuses_the_first_line_from_the_top_that_shows_whole()
 {
    let mut app = three_rows_in_an_area_of(900.0);

    drag_page(&mut app, 1);
    assert_eq!((scroll(&app), focus_of(&app)), (113.0, (1, Some(3))));

    drag_page(&mut app, 1);
    assert_eq!((scroll(&app), focus_of(&app)), (226.0, (2, Some(5))));
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0); 3]);
}

#[test]
fn a_drag_that_cuts_the_focused_line_at_the_bottom_focuses_the_first_line_that_shows_whole() {
    let mut app = three_rows_in_an_area_of(150.0);
    press(&mut app, &[Action::Down]);
    assert_eq!(focus_of(&app), (1, Some(3)));

    drag_page(&mut app, -1);

    assert_eq!((scroll(&app), focus_of(&app)), (0.0, (0, Some(0))));
}

#[test]
fn where_no_line_shows_whole_the_focus_goes_to_the_line_with_most_of_its_height_in_the_area() {
    let mut app = three_rows_in_an_area_of(60.0);

    drag_page(&mut app, 1);

    assert_eq!((scroll(&app), focus_of(&app)), (113.0, (1, Some(3))));
}

#[test]
fn where_no_line_shows_whole_the_focus_stays_on_the_line_that_shows_most_of_its_height() {
    let mut app = three_rows_in_an_area_of(60.0);
    press(&mut app, &[Action::Down]);
    assert_eq!(focus_of(&app), (1, Some(3)));

    press(&mut app, &[Action::PageDragEnded]);

    assert_eq!((scroll(&app), focus_of(&app)), (113.0, (1, Some(3))));
}

/// `two_roots(10, 2)` with `tiles` tiles across and `METRICS` but for an area of 150: the first
/// row's tiles lie at 10 to 110 and the second's at 123 to 223, so a page at 0 cuts the second.
fn a_long_row_above_a_short_one(tiles: usize) -> App {
    let mut app = two_roots(10, 2);
    app.set_layout(Layout {
        tiles,
        columns: 1,
        rows: 1,
    });
    app.set_home_metrics(Metrics {
        area: 150.0,
        ..METRICS
    });
    assert_eq!(row_tops(&app), [0.0, 113.0]);
    app
}

#[test]
fn a_row_keeps_its_current_tile_when_it_shows_and_the_drag_focuses_it() {
    let mut app = a_long_row_above_a_short_one(4);
    press(&mut app, &[Action::Right, Action::Right, Action::Right]);
    assert_eq!(current_and_first_of_each_row(&app)[0], (3, 0));
    press(&mut app, &[Action::Down]);
    assert_eq!(focus_of(&app), (1, Some(10)));

    drag_page(&mut app, -1);

    assert_eq!((scroll(&app), focus_of(&app)), (0.0, (0, Some(3))));
    assert_eq!(current_and_first_of_each_row(&app), [(3, 0), (0, 0)]);
}

#[test]
fn a_row_focuses_the_left_one_of_the_middle_tiles_it_shows_when_its_current_tile_does_not_show() {
    let middle_after_a_drag_of_the_row_with = |tiles| {
        let mut app = a_long_row_above_a_short_one(tiles);
        press(&mut app, &[Action::Down, Action::ScrollRow(0, 4)]);
        assert_eq!(current_and_first_of_each_row(&app), [(0, 4), (0, 0)]);

        drag_page(&mut app, -1);

        assert_eq!((scroll(&app), app.browse.home.focused), (0.0, 0));
        assert_eq!(current_and_first_of_each_row(&app)[1], (0, 0));
        app.selected_series()
    };

    assert_eq!(middle_after_a_drag_of_the_row_with(2), Some(4));
    assert_eq!(middle_after_a_drag_of_the_row_with(3), Some(5));
    assert_eq!(middle_after_a_drag_of_the_row_with(4), Some(5));
    assert_eq!(middle_after_a_drag_of_the_row_with(5), Some(6));
}

/// The only shelf of 20 series, three across, in a rows area of two lines: seven lines whose
/// tiles start at 10, 117, 224 and on, each 107 below the last.
fn seven_lines_of_three() -> App {
    let app = seven_lines_in_an_area_of(TWO_LINES);
    assert!(app.browse.home.rows[0].wraps);
    assert_eq!(scroll(&app), 0.0);
    app
}

#[test]
fn a_drag_in_the_shelf_grid_focuses_the_tile_of_the_focused_column_on_the_first_whole_line() {
    let mut app = seven_lines_of_three();
    press(&mut app, &[Action::Right]);
    assert_eq!(focus_of(&app), (0, Some(1)));

    drag_page(&mut app, 2);

    assert_eq!((scroll(&app), focus_of(&app)), (224.0, (0, Some(7))));
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "S07".to_string())]
    );
}

#[test]
fn a_drag_to_the_last_line_of_the_shelf_grid_focuses_its_last_tile_when_it_lacks_the_column() {
    let mut app = seven_lines_of_three();
    press(&mut app, &[Action::Right, Action::Right]);
    assert_eq!(focus_of(&app), (0, Some(2)));

    drag_page(&mut app, i32::MAX);

    assert_eq!((scroll(&app), focus_of(&app)), (652.0, (0, Some(19))));
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "S19".to_string())]
    );
}

#[test]
fn a_drag_in_the_shelf_grid_that_ends_on_its_focused_line_leaves_the_focus() {
    let mut app = seven_lines_of_three();
    press(&mut app, &[Action::Down, Action::Right]);
    assert_eq!((scroll(&app), focus_of(&app)), (117.0, (0, Some(4))));

    drag_page(&mut app, 0);
    assert_eq!((scroll(&app), focus_of(&app)), (117.0, (0, Some(4))));

    drag_page(&mut app, 1);
    assert_eq!((scroll(&app), focus_of(&app)), (224.0, (0, Some(7))));
}

/// The only shelf of five series, two across, below a Continue watching row of the first
/// `under_way` of them, with the first played last, in `METRICS`: the rows lie at 0 and 113.
fn continue_row_above_the_shelf_grid(under_way: usize) -> App {
    let files: Vec<String> = (0..5)
        .flat_map(|series| {
            (1..=2).map(move |episode| format!("S{series:02}/S{series:02} - {episode:02}.mkv"))
        })
        .collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let keys: Vec<String> = (0..under_way)
        .map(|series| format!("S{series:02}/S{series:02} - 01.mkv"))
        .collect();
    let progress: Vec<(&str, Entry)> = keys
        .iter()
        .zip(5..)
        .map(|(key, stamp)| (key.as_str(), unfinished_at(stamp)))
        .collect();
    let mut app = scanned_over(App::new(Path::new("/media"), None), &files, 2, &progress);
    app.set_home_metrics(METRICS);
    assert_eq!(row_ids(&app), [RowId::Continue, RowId::Shelf(0)]);
    assert_eq!(row_tops(&app), [0.0, 113.0]);
    app
}

#[test]
fn a_drag_from_the_continue_watching_row_into_the_shelf_grid_keeps_the_column_the_focus_shows_in() {
    let mut app = continue_row_above_the_shelf_grid(2);
    assert_eq!(items_of_each_row(&app)[0], [1, 0]);
    press(&mut app, &[Action::Right]);
    assert_eq!(focus_of(&app), (0, Some(0)));

    drag_page(&mut app, 1);

    assert_eq!((scroll(&app), focus_of(&app)), (113.0, (1, Some(1))));
    assert_eq!(current_and_first_of_each_row(&app), [(1, 0), (1, 0)]);
}

#[test]
fn a_focused_tile_that_a_row_drag_scrolled_out_of_sight_gives_the_nearest_column_to_the_grid() {
    let focused_after_a_drag_of_the_row = |setup: &[Action]| {
        let mut app = continue_row_above_the_shelf_grid(4);
        assert_eq!(items_of_each_row(&app)[0], [3, 2, 1, 0]);
        press(&mut app, setup);
        drag_page(&mut app, 1);
        focus_of(&app)
    };
    let right = [Action::Right; 3];

    let on_the_right = [&right[..], &[Action::ScrollRow(0, -2)]].concat();
    assert_eq!(focused_after_a_drag_of_the_row(&on_the_right), (1, Some(1)));
    let on_the_left = [Action::ScrollRow(0, 2)];
    assert_eq!(focused_after_a_drag_of_the_row(&on_the_left), (1, Some(0)));
}

#[test]
fn a_drag_passes_over_an_empty_shelf_that_shows_whole_and_focuses_the_row_with_tiles_below_it() {
    let mut app = tiles_below_two_empty_shelves(180.0);
    assert_eq!((scroll(&app), focus_of(&app)), (0.0, (2, Some(0))));
    press(&mut app, &[Action::Down]);
    assert_eq!((scroll(&app), focus_of(&app)), (179.0, (3, Some(2))));

    drag_page(&mut app, -1);

    assert_eq!((scroll(&app), focus_of(&app)), (0.0, (2, Some(0))));
}

#[test]
fn the_page_stays_where_a_drag_left_it_until_a_control_moves_the_focus() {
    let mut app = three_rows_in_an_area_of(900.0);
    drag_page(&mut app, 2);
    assert_eq!((scroll(&app), focus_of(&app)), (226.0, (2, Some(5))));

    press(&mut app, &[Action::ToggleInfo, Action::ToggleWatched]);
    assert_eq!(scroll(&app), 226.0);

    press(&mut app, &[Action::Up]);
    assert_eq!((scroll(&app), focus_of(&app)), (113.0, (1, Some(3))));
}

#[test]
fn a_drag_end_moves_the_focus_without_scrolling_the_page_to_it() {
    let mut app = three_rows_in_an_area_of(900.0);
    app.browse.home.scroll = 100.0;

    press(&mut app, &[Action::PageDragEnded]);

    assert_eq!((scroll(&app), focus_of(&app)), (100.0, (1, Some(3))));
}

#[test]
fn a_drag_end_before_the_window_measures_its_lengths_moves_nothing() {
    let mut app = three_shelves(2);
    press(&mut app, &[Action::Down]);

    drag_page(&mut app, 1);

    assert_eq!((scroll(&app), focus_of(&app)), (0.0, (1, Some(3))));
}

#[test]
fn a_drag_end_while_a_series_page_shows_moves_nothing() {
    let mut app = three_rows_in_an_area_of(900.0);
    press(&mut app, &[Action::ScrollPage(2), Action::Confirm]);
    assert!(app.page_open());
    let before = (focus_of(&app), app.zone(), scroll(&app));

    press(&mut app, &[Action::PageDragEnded]);

    assert_eq!((focus_of(&app), app.zone(), scroll(&app)), before);
    assert_eq!(before.0, (0, Some(0)));
}

#[test]
fn a_drag_end_while_the_quit_dialog_shows_moves_nothing() {
    let mut app = three_rows_in_an_area_of(900.0);
    press(&mut app, &[Action::ScrollPage(2), Action::Back]);
    assert!(app.quit_dialog().is_some());

    press(&mut app, &[Action::PageDragEnded]);

    assert_eq!(focus_of(&app), (0, Some(0)));
    assert!(app.quit_dialog().is_some());
}

#[test]
fn a_drag_end_while_playing_moves_nothing() {
    let mut app = three_rows_in_an_area_of(900.0);
    press(&mut app, &[Action::Down, Action::ScrollPage(1)]);
    assert_eq!((scroll(&app), focus_of(&app)), (226.0, (1, Some(3))));
    play_the_focused_tile(&mut app);

    press(&mut app, &[Action::PageDragEnded]);

    assert_eq!(app.screen(), crate::app::Screen::Playing);
    assert_eq!((scroll(&app), focus_of(&app)), (226.0, (1, Some(3))));
}
