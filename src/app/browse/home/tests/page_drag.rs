//! A vertical drag of the home screen's page: where it stops, what it leaves alone and when the
//! page scrolls back (`specs/026-home-screen.md, FR-11`).

use super::support::*;
use super::*;

/// `three_shelves` with `METRICS`, whose rows lie at 0, 113 and 226: the places of the page.
fn three_placed_rows() -> App {
    let mut app = three_shelves(2);
    app.set_home_metrics(METRICS);
    assert_eq!(row_tops(&app), [0.0, 113.0, 226.0]);
    app
}

/// The shelf grid of the series `S00` to `S07`, three across, placed by `METRICS` in a rows area
/// shorter than a line: its lines lie at 0, 117 and 224.
fn three_lines_in_a_short_area() -> App {
    let mut app = one_shelf(8, 3);
    app.set_home_metrics(Metrics {
        area: 100.0,
        ..METRICS
    });
    app
}

/// What a drag of the page leaves alone: the zone, the focused row and tile, and the current and
/// first tile of every row.
#[derive(Debug, PartialEq)]
struct LeftAlone {
    zone: Option<Zone>,
    focused_row: usize,
    series: Option<usize>,
    rows: Vec<(usize, usize)>,
}

fn left_alone_by_a_page_drag(app: &App) -> LeftAlone {
    LeftAlone {
        zone: app.zone(),
        focused_row: app.browse.home.focused,
        series: app.selected_series(),
        rows: current_and_first_of_each_row(app),
    }
}

/// The page scroll after each of `drags`, each a count of lines.
fn scroll_after_each(app: &mut App, drags: &[i32]) -> Vec<f32> {
    drags
        .iter()
        .map(|&by| {
            press(app, &[Action::ScrollPage(by)]);
            scroll(app)
        })
        .collect()
}

#[test]
fn a_drag_moves_the_page_to_the_place_of_the_next_row_and_leaves_the_focus_and_rows_alone() {
    let mut app = three_placed_rows();
    let before = left_alone_by_a_page_drag(&app);

    assert_eq!(app.handle(Action::ScrollPage(1)), Vec::new());
    assert_eq!(scroll(&app), 113.0);
    assert_eq!(left_alone_by_a_page_drag(&app), before);

    assert_eq!(app.handle(Action::ScrollPage(1)), Vec::new());
    assert_eq!(scroll(&app), 226.0);
    assert_eq!(left_alone_by_a_page_drag(&app), before);
    assert_eq!(before.series, Some(0));
}

#[test]
fn a_drag_of_several_lines_moves_that_many_places_in_either_direction() {
    let mut app = three_placed_rows();

    let scrolls = scroll_after_each(&mut app, &[2, -1, -1, 2, 0]);

    assert_eq!(scrolls, [226.0, 113.0, 0.0, 226.0, 226.0]);
}

#[test]
fn a_drag_stops_on_the_place_of_the_first_row_and_on_that_of_the_last() {
    let mut app = three_placed_rows();

    let down = scroll_after_each(&mut app, &[1, 5, i32::MAX, 1]);
    let up = scroll_after_each(&mut app, &[-1, -5, i32::MIN, -1]);

    assert_eq!(down, [113.0, 226.0, 226.0, 226.0]);
    assert_eq!(up, [113.0, 0.0, 0.0, 0.0]);
    assert_eq!(app.selected_series(), Some(0));
}

#[test]
fn a_drag_starts_from_the_place_of_the_page_and_not_from_the_focused_row() {
    let mut app = three_placed_rows();
    press(&mut app, &[Action::Down]);
    assert_eq!((scroll(&app), app.selected_series()), (113.0, Some(3)));

    let scrolls = scroll_after_each(&mut app, &[1, -2, 1]);

    assert_eq!(scrolls, [226.0, 0.0, 113.0]);
    assert_eq!(app.browse.home.focused, 1);
    assert_eq!(app.selected_series(), Some(3));
}

#[test]
fn a_drag_through_the_shelf_grid_moves_a_line_at_a_time_and_hands_the_tiles_that_show() {
    let mut app = three_lines_in_a_short_area();
    let shown = |app: &App| {
        let row = app.home().rows.remove(0);
        let names: Vec<String> = row.tiles.into_iter().map(|tile| tile.name).collect();
        (row.first, names)
    };
    let names = |range: Range<usize>| -> Vec<String> {
        range.map(|series| format!("S{series:02}")).collect()
    };
    assert_eq!(shown(&app), (0, names(0..3)));

    let scrolls = scroll_after_each(&mut app, &[1]);
    assert_eq!((scrolls, shown(&app)), (vec![117.0], (3, names(3..6))));

    let scrolls = scroll_after_each(&mut app, &[1, 1]);
    assert_eq!(
        (scrolls, shown(&app)),
        (vec![224.0, 224.0], (6, names(6..8)))
    );

    let scrolls = scroll_after_each(&mut app, &[-2]);
    assert_eq!((scrolls, shown(&app)), (vec![0.0], (0, names(0..3))));
    assert_eq!(app.selected_series(), Some(0));
}

#[test]
fn a_drag_passes_over_an_empty_shelf_and_stops_on_no_place_of_it() {
    let mut app = three_shelves(2);
    app.browse.home = Home::of_shelves(&[shelf_of(0..3), shelf_of(3..3), shelf_of(3..5)]);
    app.set_home_metrics(METRICS);
    assert_eq!(row_tops(&app), [0.0, 113.0, 146.0]);

    let scrolls = scroll_after_each(&mut app, &[1, 1, -1, -1]);

    assert_eq!(scrolls, [146.0, 146.0, 0.0, 0.0]);
}

#[test]
fn a_drag_goes_no_higher_than_the_first_row_that_has_tiles_shows_the_empty_rows_above_it() {
    let mut app = tiles_below_two_empty_shelves(176.0);
    assert_eq!(scroll(&app), 0.0);
    let fits = scroll_after_each(&mut app, &[-1, 1, -1, -3]);

    let mut app = tiles_below_two_empty_shelves(175.0);
    assert_eq!(scroll(&app), 66.0);
    let does_not_fit = scroll_after_each(&mut app, &[-1, 1, -1, -3]);

    assert_eq!(fits, [0.0, 179.0, 0.0, 0.0]);
    assert_eq!(does_not_fit, [66.0, 179.0, 66.0, 66.0]);
}

#[test]
fn a_drag_rests_the_page_on_the_continue_watching_row_too() {
    let mut app = three_shelves_after(&[(A_1, unfinished_at(5))]);
    app.set_home_metrics(METRICS);
    assert_eq!(row_ids(&app)[0], RowId::Continue);
    assert_eq!(row_tops(&app), [0.0, 113.0, 226.0, 339.0]);

    let scrolls = scroll_after_each(&mut app, &[1, 2, 9, -1, -9]);

    assert_eq!(scrolls, [113.0, 339.0, 339.0, 226.0, 0.0]);
}

#[test]
fn a_dragged_page_stays_where_the_drag_left_it_while_no_control_moves_the_focus() {
    let mut app = three_placed_rows();
    press(&mut app, &[Action::ScrollPage(2)]);

    press(&mut app, &[Action::ToggleInfo, Action::ToggleWatched]);

    assert_eq!(scroll(&app), 226.0);
    assert_eq!(app.selected_series(), Some(0));
}

/// The page scroll and the focused series after each of `controls`.
fn scroll_and_series_after_each(app: &mut App, controls: &[Action]) -> Vec<(f32, Option<usize>)> {
    controls
        .iter()
        .map(|&control| {
            press(app, &[control]);
            (scroll(app), app.selected_series())
        })
        .collect()
}

#[test]
fn a_control_that_stops_at_a_row_end_leaves_a_dragged_page_where_it_is() {
    let mut on_the_first_tile = three_placed_rows();
    press(&mut on_the_first_tile, &[Action::ScrollPage(2)]);
    let mut on_the_last_tile = three_placed_rows();
    press(
        &mut on_the_last_tile,
        &[Action::PageDown, Action::ScrollPage(2)],
    );
    let mut on_the_first_line = three_lines_in_a_short_area();
    press(&mut on_the_first_line, &[Action::ScrollPage(1)]);

    let first_tile =
        scroll_and_series_after_each(&mut on_the_first_tile, &[Action::Left, Action::PageUp]);
    let last_tile =
        scroll_and_series_after_each(&mut on_the_last_tile, &[Action::Right, Action::PageDown]);
    let first_line = scroll_and_series_after_each(&mut on_the_first_line, &[Action::PageUp]);

    assert_eq!(first_tile, [(226.0, Some(0)); 2]);
    assert_eq!(last_tile, [(226.0, Some(2)); 2]);
    assert_eq!(first_line, [(117.0, Some(0))]);
}

#[test]
fn the_next_move_of_the_focus_by_a_control_scrolls_a_dragged_page_to_the_focused_line() {
    let cases: [(&[Action], Action, f32); 6] = [
        (&[Action::ScrollPage(2)], Action::Right, 0.0),
        (&[Action::Right, Action::ScrollPage(2)], Action::Left, 0.0),
        (&[Action::ScrollPage(2)], Action::PageDown, 0.0),
        (
            &[Action::PageDown, Action::ScrollPage(2)],
            Action::PageUp,
            0.0,
        ),
        (&[Action::ScrollPage(2)], Action::Down, 113.0),
        (&[Action::Down, Action::ScrollPage(1)], Action::Up, 0.0),
    ];
    for (setup, control, scrolls_to) in cases {
        let mut app = three_placed_rows();
        press(&mut app, setup);
        assert_ne!(scroll(&app), scrolls_to, "{setup:?} then {control:?}");

        press(&mut app, &[control]);

        assert_eq!(scroll(&app), scrolls_to, "{setup:?} then {control:?}");
    }
}

#[test]
fn a_dragged_page_scrolls_back_to_the_focused_row_as_the_focus_moves_down_a_row_again() {
    let mut app = three_placed_rows();
    press(&mut app, &[Action::Down, Action::ScrollPage(-1)]);
    assert_eq!(scroll(&app), 0.0);

    press(&mut app, &[Action::Down]);

    assert_eq!((scroll(&app), app.browse.home.focused), (226.0, 2));
}

#[test]
fn the_focus_move_that_ends_a_row_drag_leaves_a_dragged_page_where_it_is() {
    let mut app = two_roots(10, 2);
    app.set_home_metrics(METRICS);
    press(&mut app, &[Action::ScrollRow(0, 3), Action::ScrollPage(1)]);
    assert_eq!(scroll(&app), 113.0);
    assert_eq!(app.selected_series(), Some(0));

    press(&mut app, &[Action::RowDragEnded(0)]);

    assert_eq!(app.selected_series(), Some(3));
    assert_eq!(app.browse.home.focused, 0);
    assert_eq!(scroll(&app), 113.0);
}

#[test]
fn a_drag_of_the_page_while_a_series_page_shows_changes_nothing() {
    let mut app = three_placed_rows();
    press(&mut app, &[Action::Confirm]);
    assert!(app.page_open());
    let before = (scroll(&app), left_alone_by_a_page_drag(&app));

    press(&mut app, &[Action::ScrollPage(1)]);

    assert_eq!((scroll(&app), left_alone_by_a_page_drag(&app)), before);
}

#[test]
fn a_drag_of_the_page_while_the_quit_dialog_shows_changes_nothing() {
    let mut app = three_placed_rows();
    press(&mut app, &[Action::Back]);
    assert!(app.quit_dialog().is_some());
    let before = left_alone_by_a_page_drag(&app);

    press(&mut app, &[Action::ScrollPage(1)]);

    assert_eq!(scroll(&app), 0.0);
    assert_eq!(left_alone_by_a_page_drag(&app), before);
    assert!(app.quit_dialog().is_some());
}

#[test]
fn a_drag_of_the_page_while_playing_changes_nothing() {
    let mut app = three_placed_rows();
    press(&mut app, &[Action::Down]);
    play_the_focused_tile(&mut app);
    let before = (scroll(&app), left_alone_by_a_page_drag(&app));

    press(&mut app, &[Action::ScrollPage(1)]);

    assert_eq!((scroll(&app), left_alone_by_a_page_drag(&app)), before);
    assert_eq!(app.screen(), crate::app::Screen::Playing);
}

#[test]
fn a_drag_of_the_page_without_any_video_changes_nothing() {
    let mut app = scanned(&[], 2);
    app.set_home_metrics(METRICS);
    assert_eq!(app.zone(), None);

    press(&mut app, &[Action::ScrollPage(1), Action::ScrollPage(-1)]);

    assert_eq!((app.zone(), scroll(&app)), (None, 0.0));
}

#[test]
fn a_drag_of_the_page_before_the_window_measures_its_lengths_leaves_it_at_the_top() {
    let mut app = three_shelves(2);

    let scrolls = scroll_after_each(&mut app, &[1, 2, -1]);

    assert_eq!(scrolls, [0.0, 0.0, 0.0]);
}
