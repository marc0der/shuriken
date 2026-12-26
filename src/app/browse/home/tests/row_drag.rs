//! A sideways drag of a row of the home screen: how far it scrolls, where the focus lands when it
//! ends, and when the row scrolls back (`specs/026-home-screen.md, FR-11`).

use super::support::*;
use super::*;

/// Two roots with five series in the first and four in the second, two tiles across: two rows of
/// which both scroll sideways, the first focused on its first tile.
fn two_scrolling_rows() -> App {
    let app = two_roots(5, 4);
    assert_eq!(
        items_of_each_row(&app),
        [vec![0, 1, 2, 3, 4], vec![5, 6, 7, 8]]
    );
    app
}

/// `two_roots(10, 2)` with `tiles` tiles across, the first row focused on its first tile.
fn a_long_row_with_tiles_across(tiles: usize) -> App {
    let mut app = two_roots(10, 2);
    app.set_layout(Layout {
        tiles,
        columns: 1,
        rows: 1,
    });
    app
}

/// The page scroll and the current and first tile of each row of `app`.
fn drag_state_of(app: &App) -> (f32, Vec<(usize, usize)>) {
    (app.browse.home.scroll, current_and_first_of_each_row(app))
}

#[test]
fn a_drag_scrolls_the_row_and_keeps_the_focus_and_the_page_where_they_are() {
    let mut app = two_scrolling_rows();
    app.browse.home.scroll = 12.0;

    assert_eq!(app.handle(Action::ScrollRow(0, 1)), Vec::new());

    assert_eq!(app.home().rows[0].first, 1);
    assert_eq!(drag_state_of(&app), (12.0, vec![(0, 1), (0, 0)]));
    assert_eq!(app.zone(), Some(Zone::Series));
    assert_eq!(app.selected_series(), Some(0));
}

#[test]
fn a_drag_stops_on_the_first_tile_and_on_a_full_last_page() {
    let mut app = two_scrolling_rows();
    let first_after = |app: &mut App, by: i32| {
        press(app, &[Action::ScrollRow(0, by)]);
        app.browse.home.rows[0].first
    };

    assert_eq!(first_after(&mut app, 2), 2);
    assert_eq!(first_after(&mut app, 5), 3);
    assert_eq!(first_after(&mut app, i32::MAX), 3);
    assert_eq!(first_after(&mut app, -2), 1);
    assert_eq!(first_after(&mut app, i32::MIN), 0);
    assert_eq!(app.selected_series(), Some(0));
}

#[test]
fn a_drag_does_not_scroll_a_row_whose_tiles_all_show() {
    let mut app = three_shelves(2);
    assert_eq!(app.browse.home.rows[1].items.len(), 2);

    press(
        &mut app,
        &[Action::ScrollRow(1, 1), Action::ScrollRow(1, -1)],
    );

    assert_eq!(current_and_first_of_each_row(&app), [(0, 0); 3]);
}

#[test]
fn a_drag_leaves_a_wrapping_row_as_it_is() {
    let mut app = one_shelf(8, 3);
    press(&mut app, &[Action::Right, Action::Down]);
    let before = (app.selected_series(), app.first_tile());
    assert_eq!(before, (Some(4), 3));
    let rows = current_and_first_of_each_row(&app);

    press(
        &mut app,
        &[Action::ScrollRow(0, 2), Action::RowDragEnded(0)],
    );

    assert_eq!((app.selected_series(), app.first_tile()), before);
    assert_eq!(current_and_first_of_each_row(&app), rows);
}

#[test]
fn a_drag_of_a_row_without_the_focus_scrolls_it_and_leaves_the_focus_in_its_row() {
    let mut app = two_scrolling_rows();
    press(&mut app, &[Action::Down]);
    assert_eq!(app.selected_series(), Some(5));

    press(&mut app, &[Action::ScrollRow(0, 2)]);
    assert_eq!(current_and_first_of_each_row(&app), [(0, 2), (0, 0)]);
    assert_eq!(app.selected_series(), Some(5));

    press(&mut app, &[Action::RowDragEnded(0)]);
    assert_eq!(current_and_first_of_each_row(&app), [(0, 2), (0, 0)]);
    assert_eq!(app.selected_series(), Some(5));
    assert_eq!(app.zone(), Some(Zone::Series));
}

#[test]
fn a_drag_scrolls_the_row_that_it_names_alone() {
    let mut app = two_scrolling_rows();
    press(&mut app, &[Action::Down]);

    press(&mut app, &[Action::ScrollRow(1, 1)]);

    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (0, 1)]);
}

#[test]
fn a_drag_end_focuses_the_left_one_of_the_middle_tiles_when_the_focus_left_the_row() {
    let cases: [(usize, i32, usize); 4] = [(4, 5, 6), (3, 4, 5), (2, 3, 3), (5, 4, 6)];
    for (tiles, by, series) in cases {
        let mut app = a_long_row_with_tiles_across(tiles);
        press(&mut app, &[Action::ScrollRow(0, by)]);
        let first = app.browse.home.rows[0].first;

        assert_eq!(app.handle(Action::RowDragEnded(0)), Vec::new());

        assert_eq!(app.selected_series(), Some(series), "{tiles} tiles");
        assert_eq!(app.zone(), Some(Zone::Series), "{tiles} tiles");
        let rows = current_and_first_of_each_row(&app);
        assert_eq!(rows, [(series, first), (0, 0)], "{tiles} tiles");
    }
}

#[test]
fn a_drag_end_focuses_a_tile_of_the_row_when_the_focus_left_it_on_the_right() {
    let mut app = a_long_row_with_tiles_across(4);
    press(
        &mut app,
        &[Action::PageDown, Action::PageDown, Action::PageDown],
    );
    assert_eq!(app.selected_series(), Some(9));

    press(
        &mut app,
        &[Action::ScrollRow(0, -6), Action::RowDragEnded(0)],
    );

    assert_eq!(app.selected_series(), Some(1));
    assert_eq!(app.browse.home.rows[0].first, 0);
}

#[test]
fn a_drag_end_selects_the_new_series_with_no_season_or_card() {
    let mut app = a_long_row_with_tiles_across(2);

    press(
        &mut app,
        &[Action::ScrollRow(0, 3), Action::RowDragEnded(0)],
    );

    assert_eq!(app.selected_series(), Some(3));
    assert_eq!((app.selected_season(), app.card()), (None, None));
}

#[test]
fn a_drag_end_leaves_the_page_where_a_drag_left_it() {
    let mut app = a_long_row_with_tiles_across(2);
    press(&mut app, &[Action::ScrollRow(0, 3)]);
    app.browse.home.scroll = 12.0;

    press(&mut app, &[Action::RowDragEnded(0)]);

    assert_eq!(app.selected_series(), Some(3));
    assert_eq!(app.browse.home.scroll, 12.0);
}

#[test]
fn a_drag_end_with_the_focused_tile_still_shown_keeps_the_focus_whichever_tile_it_is() {
    let cases: [(usize, &[i32], usize, usize); 3] =
        [(2, &[1], 2, 1), (1, &[1], 1, 1), (5, &[2, -2], 5, 2)];
    for (moves, drags, series, first) in cases {
        let mut app = a_long_row_with_tiles_across(4);
        press(&mut app, &vec![Action::Right; moves]);
        for &by in drags {
            press(&mut app, &[Action::ScrollRow(0, by)]);
        }
        let shown = app.browse.home.rows[0].first..app.browse.home.rows[0].first + 4;
        assert_eq!(shown.start, first, "{moves} moves");
        assert!(shown.contains(&series), "{moves} moves");

        press(&mut app, &[Action::RowDragEnded(0)]);

        assert_eq!(app.selected_series(), Some(series), "{moves} moves");
        assert_eq!(app.browse.home.rows[0].first, first, "{moves} moves");
    }
}

#[test]
fn a_drag_end_of_a_row_without_the_focus_moves_nothing() {
    let mut app = two_scrolling_rows();
    press(&mut app, &[Action::Down, Action::ScrollRow(0, 3)]);
    let before = drag_state_of(&app);

    press(&mut app, &[Action::RowDragEnded(0)]);

    assert_eq!(drag_state_of(&app), before);
    assert_eq!(app.selected_series(), Some(5));
}

#[test]
fn a_drag_end_moves_the_focus_only_when_the_row_that_was_dragged_has_it() {
    let mut app = two_scrolling_rows();
    press(&mut app, &[Action::Down]);
    app.browse.home.rows[1].first = 2;
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (0, 2)]);

    press(&mut app, &[Action::RowDragEnded(0)]);
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (0, 2)]);

    press(&mut app, &[Action::RowDragEnded(1)]);
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (2, 2)]);
}

#[test]
fn a_dragged_row_without_the_focus_scrolls_back_when_a_control_moves_the_focus_into_it() {
    let mut app = two_scrolling_rows();
    press(&mut app, &[Action::Down, Action::ScrollRow(0, 2)]);
    assert_eq!(current_and_first_of_each_row(&app), [(0, 2), (0, 0)]);

    press(&mut app, &[Action::Up]);

    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (0, 0)]);
    assert_eq!(app.selected_series(), Some(0));
}

#[test]
fn a_dragged_row_without_the_focus_stays_dragged_while_controls_move_the_focus_elsewhere() {
    let mut app = two_scrolling_rows();
    press(&mut app, &[Action::Down, Action::ScrollRow(0, 2)]);

    press(
        &mut app,
        &[
            Action::Right,
            Action::PageDown,
            Action::Left,
            Action::ToggleInfo,
        ],
    );

    assert_eq!(current_and_first_of_each_row(&app), [(0, 2), (2, 2)]);
}

#[test]
fn a_dragged_focused_row_scrolls_back_only_as_far_as_the_next_move_shows_its_current_tile() {
    let mut app = two_scrolling_rows();
    press(&mut app, &[Action::ScrollRow(0, 3)]);
    assert_eq!(current_and_first_of_each_row(&app), [(0, 3), (0, 0)]);

    press(&mut app, &[Action::Right]);

    assert_eq!(current_and_first_of_each_row(&app), [(1, 1), (0, 0)]);
    assert_eq!(app.selected_series(), Some(1));
}

#[test]
fn a_dragged_focused_row_keeps_its_place_until_a_move_leaves_its_current_tile_out_of_view() {
    let mut app = two_scrolling_rows();
    press(&mut app, &[Action::Right, Action::ScrollRow(0, 1)]);
    assert_eq!(current_and_first_of_each_row(&app), [(1, 1), (0, 0)]);

    press(&mut app, &[Action::Right]);
    assert_eq!(current_and_first_of_each_row(&app), [(2, 1), (0, 0)]);

    press(&mut app, &[Action::Left, Action::Left]);
    assert_eq!(current_and_first_of_each_row(&app), [(0, 0), (0, 0)]);
}

#[test]
fn drags_of_an_empty_row_and_of_rows_that_do_not_exist_change_nothing() {
    let mut app = two_roots(5, 0);
    assert!(app.home().rows[1].tiles.is_empty());
    let before = drag_state_of(&app);

    for action in [
        Action::ScrollRow(1, 3),
        Action::RowDragEnded(1),
        Action::ScrollRow(2, 3),
        Action::RowDragEnded(2),
        Action::ScrollRow(usize::MAX, 3),
        Action::RowDragEnded(usize::MAX),
    ] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        assert_eq!(drag_state_of(&app), before, "{action:?}");
    }
}

#[test]
fn drags_while_a_series_page_shows_change_nothing() {
    let mut app = a_long_row_with_tiles_across(2);
    press(&mut app, &[Action::Confirm]);
    assert!(app.page_open());
    let before = (drag_state_of(&app), app.zone(), app.selected_series());

    press(
        &mut app,
        &[Action::ScrollRow(0, 3), Action::RowDragEnded(0)],
    );

    assert_eq!(
        (drag_state_of(&app), app.zone(), app.selected_series()),
        before
    );
}

#[test]
fn drags_while_the_quit_dialog_shows_change_nothing() {
    let mut app = a_long_row_with_tiles_across(2);
    press(&mut app, &[Action::Back]);
    assert!(app.quit_dialog().is_some());
    let before = drag_state_of(&app);

    press(
        &mut app,
        &[Action::ScrollRow(0, 3), Action::RowDragEnded(0)],
    );

    assert_eq!(drag_state_of(&app), before);
    assert!(app.quit_dialog().is_some());
}

#[test]
fn drags_while_playing_change_nothing() {
    let mut app = three_shelves(2);
    press(&mut app, &[Action::Down]);
    play_the_focused_tile(&mut app);
    let before = drag_state_of(&app);
    assert_eq!(before.1, [(0, 0); 3]);

    press(
        &mut app,
        &[Action::ScrollRow(0, 3), Action::RowDragEnded(0)],
    );

    assert_eq!(drag_state_of(&app), before);
    assert_eq!(app.screen(), crate::app::Screen::Playing);
}

#[test]
fn drags_without_any_video_change_nothing() {
    let mut app = scanned(&[], 2);
    assert_eq!(app.zone(), None);

    press(
        &mut app,
        &[Action::ScrollRow(0, 3), Action::RowDragEnded(0)],
    );

    assert_eq!(app.zone(), None);
    assert_eq!(app.selected_series(), None);
}
