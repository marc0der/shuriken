//! A tap or a long press on a tile of the home screen, and the taps that a tap which opened or left
//! a series page makes void (`specs/026-home-screen.md, FR-11`, `FR-15`).

use std::time::Duration;

use super::support::*;
use super::*;
use crate::app::Command;
use crate::progress::Mark;

/// `THREE_SHELVES` with a second season for the series `A`, two tiles across.
const WITH_TWO_SEASONS: [&str; 14] = [
    "Anime/A/Season 1/A - 01.mkv",
    "Anime/A/Season 1/A - 02.mkv",
    "Anime/A/Season 2/A - 01.mkv",
    "Anime/A/Season 2/A - 02.mkv",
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

fn tick_at(app: &mut App, millis: u64) {
    let _ = app.tick(Duration::from_millis(millis));
}

/// The zone, selected series, page key and focused tiles, which a touch that reaches no tile must
/// leave as they were.
fn state_of(app: &App) -> String {
    let focused = focused_tiles_by_id(app);
    let (zone, series, page) = (app.zone(), app.selected_series(), app.page_key());
    format!("{zone:?} {series:?} {page} {focused:?}")
}

fn plays(commands: &[Command], file: &str, from: Option<u32>) -> bool {
    matches!(commands, [Command::Play(path, start)] if path.ends_with(file) && *start == from)
}

/// `WITH_TWO_SEASONS`, scanned, with the focus on its first tile.
fn two_seasons_of_a() -> App {
    let app = scanned_over(
        App::new(Path::new("/media"), None),
        &WITH_TWO_SEASONS,
        2,
        &[],
    );
    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    app
}

#[test]
fn a_tap_on_a_series_tile_of_a_shelf_row_focuses_it_and_opens_its_page() {
    let mut app = three_shelves(2);
    let page = app.page_key();

    assert_eq!(app.handle(Action::TapHomeTile(0, 1)), Vec::new());

    assert_eq!(app.selected_series(), Some(1));
    assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(0)));
    assert_ne!(app.page_key(), page);
    assert!(app.page_open());
}

#[test]
fn a_tap_on_a_tile_of_another_row_focuses_that_row_and_acts_there() {
    let mut app = three_shelves(2);

    press(&mut app, &[Action::TapHomeTile(2, 1)]);

    assert_eq!(app.selected_series(), Some(6));
    assert!(app.page_open());
    press(&mut app, &[Action::Back]);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(2), "E".to_owned())]
    );
    assert_eq!(current_and_first_of_each_row(&app)[2].0, 1);
}

#[test]
fn a_tap_counts_its_tile_from_the_first_tile_that_the_row_shows() {
    let mut app = three_shelves(2);
    press(&mut app, &[Action::Right, Action::Right]);
    assert_eq!(app.home().rows[0].first, 1);

    press(&mut app, &[Action::TapHomeTile(0, 0)]);

    assert_eq!(app.selected_series(), Some(1));
    assert!(app.page_open());
}

#[test]
fn a_tap_counts_its_tile_from_the_first_line_that_the_shelf_grid_shows() {
    let mut app = one_shelf(8, 3);
    app.set_home_metrics(Metrics {
        area: 100.0,
        ..METRICS
    });
    press(&mut app, &[Action::Right, Action::Down]);
    assert_eq!(app.home().rows[0].first, 3);

    press(&mut app, &[Action::TapHomeTile(0, 2)]);

    assert_eq!(app.selected_series(), Some(5));
    assert!(app.page_open());
}

#[test]
fn a_tap_on_a_tile_of_another_row_scrolls_the_page_to_its_line_as_a_control_would() {
    let mut by_touch = three_shelves(2);
    let mut by_control = three_shelves(2);
    let metrics = Metrics {
        area: 250.0,
        ..METRICS
    };
    by_touch.set_home_metrics(metrics);
    by_control.set_home_metrics(metrics);

    let _ = by_touch.handle(Action::TapHomeTile(1, 0));
    press(&mut by_control, &[Action::Down]);

    assert_eq!(by_touch.home().scroll, by_control.home().scroll);
    assert_eq!(by_touch.home().scroll, 113.0);
}

#[test]
fn a_tap_on_a_film_tile_plays_the_film_and_keeps_its_tile_focused() {
    let mut app = three_shelves(2);

    let commands = app.handle(Action::TapHomeTile(1, 0));

    assert!(plays(&commands, "Akira (1988).mkv", None), "{commands:?}");
    assert_eq!(app.screen(), crate::app::Screen::Playing);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(1), "Akira".to_owned())]
    );
    assert!(!app.page_open());
}

#[test]
fn a_tap_on_a_series_tile_of_continue_watching_plays_its_next_up_and_opens_no_page() {
    let mut app = three_shelves_after(&[(A_1, unfinished_at(5)), (B_1, unfinished_at(9))]);
    assert_eq!(items_of_each_row(&app)[0], [1, 0]);
    let page = app.page_key();

    let commands = app.handle(Action::TapHomeTile(0, 1));

    assert!(plays(&commands, "A - 01.mkv", Some(295)), "{commands:?}");
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "A".to_owned())]
    );
    assert_eq!(app.page_key(), page);
    assert!(!app.page_open());
}

#[test]
fn a_tap_on_a_film_tile_of_continue_watching_plays_the_film_from_its_saved_position() {
    let mut app = three_shelves_after(&[(TOTORO, unfinished_at(7))]);
    assert_eq!(items_of_each_row(&app)[0], [TOTORO_INDEX]);

    let commands = app.handle(Action::TapHomeTile(0, 0));

    assert!(
        plays(&commands, "Totoro (1988).mkv", Some(295)),
        "{commands:?}"
    );
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "Totoro".to_owned())]
    );
}

#[test]
fn a_tap_on_no_tile_changes_nothing() {
    let mut app = two_roots(3, 0);
    assert!(app.home().rows[1].tiles.is_empty());
    let before = state_of(&app);

    for action in [
        Action::TapHomeTile(1, 0),
        Action::TapHomeTile(2, 0),
        Action::TapHomeTile(0, 2),
        Action::TapHomeTile(usize::MAX, usize::MAX),
        Action::LongPressTile(1, 0),
        Action::LongPressTile(0, 2),
    ] {
        assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        assert_eq!(state_of(&app), before, "{action:?}");
    }
}

#[test]
fn a_tap_before_a_scan_found_videos_changes_nothing() {
    let mut app = App::new(Path::new("/media"), None);

    assert_eq!(app.handle(Action::TapHomeTile(0, 0)), Vec::new());
    assert_eq!(app.handle(Action::LongPressTile(0, 0)), Vec::new());

    assert_eq!((app.zone(), app.selected_series()), (None, None));
}

#[test]
fn a_tap_on_a_tile_while_a_series_page_shows_reaches_no_tile() {
    let mut app = three_shelves(2);
    press(&mut app, &[Action::Confirm]);
    let before = state_of(&app);
    assert!(app.page_open());

    assert_eq!(app.handle(Action::TapHomeTile(0, 1)), Vec::new());
    assert_eq!(app.handle(Action::LongPressTile(1, 0)), Vec::new());

    assert_eq!(state_of(&app), before);
}

#[test]
fn a_long_press_on_a_film_tile_marks_it_watched_then_new_again_and_focuses_it() {
    let mut app = three_shelves(2);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(0), "A".to_owned())]
    );

    let marked = app.handle(Action::LongPressTile(1, 1));

    assert_eq!(
        marked,
        [
            Command::SaveProgress,
            Command::ProgressMarked(Mark::Watched)
        ]
    );
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(1), "Totoro".to_owned())]
    );
    assert!(app.home().rows[1].tiles[1].watched);
    assert_eq!((app.zone(), app.page_open()), (Some(Zone::Series), false));

    let cleared = app.handle(Action::LongPressTile(1, 1));

    assert_eq!(
        cleared,
        [
            Command::SaveProgress,
            Command::ProgressMarked(Mark::Unwatched)
        ]
    );
    assert!(!app.home().rows[1].tiles[1].watched);
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Shelf(1), "Totoro".to_owned())]
    );
}

#[test]
fn a_long_press_on_a_film_tile_of_continue_watching_marks_it_and_keeps_it_in_the_row() {
    let mut app = three_shelves_after(&[(AKIRA, unfinished_at(9)), (TOTORO, unfinished_at(7))]);

    let marked = app.handle(Action::LongPressTile(0, 1));

    assert_eq!(
        marked,
        [
            Command::SaveProgress,
            Command::ProgressMarked(Mark::Watched)
        ]
    );
    assert_eq!(
        focused_tiles_by_id(&app),
        [(RowId::Continue, "Totoro".to_owned())]
    );
    assert_eq!(items_of_each_row(&app)[0], [AKIRA_INDEX, TOTORO_INDEX]);
}

#[test]
fn a_long_press_moves_the_focus_without_scrolling_the_page_where_a_control_would() {
    let metrics = Metrics {
        area: 250.0,
        ..METRICS
    };
    let mut by_touch = three_shelves(2);
    by_touch.set_home_metrics(metrics);
    let mut by_control = three_shelves(2);
    by_control.set_home_metrics(metrics);
    assert_eq!(by_touch.home().scroll, 0.0);

    let _ = by_touch.handle(Action::LongPressTile(1, 0));
    press(&mut by_control, &[Action::Down]);

    assert_eq!(by_touch.selected_series(), by_control.selected_series());
    assert_eq!(by_touch.home().scroll, 0.0);
    assert_eq!(by_control.home().scroll, 113.0);
}

#[test]
fn a_long_press_on_a_series_tile_changes_nothing() {
    let mut app = three_shelves(2);
    let before = state_of(&app);

    assert_eq!(app.handle(Action::LongPressTile(2, 1)), Vec::new());

    assert_eq!(state_of(&app), before);
}

#[test]
fn a_long_press_while_the_quit_dialog_shows_marks_nothing() {
    let mut app = three_shelves(2);
    press(&mut app, &[Action::Back]);
    assert!(app.quit_dialog().is_some());

    assert_eq!(app.handle(Action::LongPressTile(1, 0)), Vec::new());

    assert!(!app.home().rows[1].tiles[0].watched);
    assert_eq!(app.browse.home.focused, 0);
    assert_eq!(app.selected_series(), Some(0));
}

#[test]
fn a_card_tap_within_the_window_of_a_tap_that_opened_a_page_plays_nothing() {
    let mut app = three_shelves(2);
    tick_at(&mut app, 1_000);
    press(&mut app, &[Action::TapHomeTile(0, 0)]);
    assert!(app.page_open());

    tick_at(&mut app, 1_300);
    assert_eq!(app.handle(Action::TapCard(0, 0)), Vec::new());
    assert_eq!(app.screen(), crate::app::Screen::Browse);

    tick_at(&mut app, 1_301);
    let commands = app.handle(Action::TapCard(0, 0));
    assert!(plays(&commands, "A - 01.mkv", None), "{commands:?}");
}

#[test]
fn a_series_name_tap_within_the_window_of_a_tap_that_opened_a_page_leaves_nothing() {
    let mut app = three_shelves(2);
    tick_at(&mut app, 1_000);
    press(&mut app, &[Action::TapHomeTile(0, 0)]);

    tick_at(&mut app, 1_300);
    press(&mut app, &[Action::TapSeriesName]);
    assert!(app.page_open());

    tick_at(&mut app, 1_301);
    press(&mut app, &[Action::TapSeriesName]);
    assert!(!app.page_open());
}

#[test]
fn a_pill_tap_within_the_window_of_a_tap_that_opened_a_page_selects_nothing() {
    let mut app = two_seasons_of_a();
    tick_at(&mut app, 1_000);
    press(&mut app, &[Action::TapHomeTile(0, 0)]);
    assert_eq!(app.selected_season(), Some(0));

    tick_at(&mut app, 1_300);
    press(&mut app, &[Action::TapSeason(1)]);
    assert_eq!(
        (app.selected_season(), app.zone()),
        (Some(0), Some(Zone::Grid))
    );

    tick_at(&mut app, 1_301);
    press(&mut app, &[Action::TapSeason(1)]);
    assert_eq!(
        (app.selected_season(), app.zone()),
        (Some(1), Some(Zone::Seasons))
    );
}

#[test]
fn a_tile_tap_within_the_window_of_a_series_name_tap_that_left_a_page_does_nothing() {
    let mut app = three_shelves(2);
    press(&mut app, &[Action::Confirm]);
    tick_at(&mut app, 1_000);
    press(&mut app, &[Action::TapSeriesName]);
    assert!(!app.page_open());
    let before = state_of(&app);

    tick_at(&mut app, 1_300);
    press(&mut app, &[Action::TapHomeTile(0, 1)]);
    assert_eq!(state_of(&app), before);

    tick_at(&mut app, 1_301);
    press(&mut app, &[Action::TapHomeTile(0, 1)]);
    assert_eq!(app.selected_series(), Some(1));
    assert!(app.page_open());
}

#[test]
fn a_page_that_a_control_opened_or_left_starts_no_window() {
    let mut opened = three_shelves(2);
    tick_at(&mut opened, 1_000);
    press(&mut opened, &[Action::Confirm]);
    let commands = opened.handle(Action::TapCard(0, 0));
    assert!(plays(&commands, "A - 01.mkv", None), "{commands:?}");

    let mut left = three_shelves(2);
    tick_at(&mut left, 1_000);
    press(&mut left, &[Action::Confirm, Action::Back]);
    press(&mut left, &[Action::TapHomeTile(0, 1)]);
    assert_eq!(left.selected_series(), Some(1));
    assert!(left.page_open());
}

#[test]
fn a_tap_that_opened_no_page_starts_no_window() {
    let mut app = three_shelves(2);
    tick_at(&mut app, 1_000);
    let commands = app.handle(Action::TapHomeTile(1, 0));
    assert!(plays(&commands, "Akira (1988).mkv", None), "{commands:?}");
    let _ = app.playback_started();
    back_at(&mut app, 3_000.0);
    assert_eq!(row_ids(&app)[0], RowId::Continue);

    press(&mut app, &[Action::TapHomeTile(1, 0)]);

    assert_eq!(app.selected_series(), Some(0));
    assert!(app.page_open());
}
