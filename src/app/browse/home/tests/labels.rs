//! The labels of the tiles of a series on the home screen
//! (`specs/026-home-screen.md, FR-25` and `specs/026-home-screen.md, FR-26`).

use super::support::*;
use super::*;

/// The `(row, meta, watched)` of every tile named `name` that `app.home()` hands.
fn labels_named(app: &App, name: &str) -> Vec<(RowId, String, bool)> {
    let rows = app.home().rows;
    rows.into_iter()
        .flat_map(|row| {
            let id = row.id;
            let named = row.tiles.into_iter().filter(|tile| tile.name == name);
            named
                .map(move |tile| (id, tile.meta, tile.watched))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn a_mark_on_an_episode_changes_its_continue_watching_label_alone() {
    let mut app = three_shelves_after(&[(B_1, played_at(5))]);
    let rows_before = items_of_each_row(&app);
    assert_eq!(
        labels_named(&app, "B"),
        [
            (RowId::Continue, "S1, E1".to_owned(), false),
            (RowId::Shelf(0), "2 episodes".to_owned(), false)
        ]
    );
    press(&mut app, &[Action::Down, Action::Right, Action::Confirm]);
    assert_eq!(app.card(), Some(0));

    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);

    assert_eq!(
        labels_named(&app, "B"),
        [
            (RowId::Continue, "S1, E2".to_owned(), false),
            (RowId::Shelf(0), "2 episodes".to_owned(), false)
        ]
    );
    assert_eq!(items_of_each_row(&app), rows_before);
}

#[test]
fn a_fully_watched_series_with_a_next_up_shows_it_and_not_watched_in_continue_watching() {
    let watched = |stamp| Entry {
        watched: true,
        ..played_at(stamp)
    };
    let app = three_shelves_after(&[(E_2, watched(1)), (E_1, watched(5))]);

    assert_eq!(
        labels_named(&app, "E").first(),
        Some(&(RowId::Continue, "S1, E2".to_owned(), false))
    );
}

#[test]
fn a_series_under_way_shows_its_short_meta_in_the_shelf_grid() {
    let mut app = scanned_over(
        App::new(Path::new("/media"), None),
        &THREE_SERIES,
        2,
        &[("B/B - 01.mkv", played_at(9))],
    );
    app.set_home_metrics(METRICS);

    let wraps: Vec<(RowId, bool)> = app.home().rows.iter().map(|r| (r.id, r.wraps)).collect();
    assert_eq!(wraps, [(RowId::Continue, false), (RowId::Shelf(0), true)]);
    assert_eq!(
        labels_named(&app, "B"),
        [
            (RowId::Continue, "S1, E1".to_owned(), false),
            (RowId::Shelf(0), "2 episodes".to_owned(), false)
        ]
    );
}

#[test]
fn a_fully_watched_series_shows_watched_on_its_shelf_alone() {
    let app = three_shelves_after(&[(A_1, watched_at(1)), (A_2, watched_at(2))]);

    assert_eq!(
        labels_named(&app, "A"),
        [(RowId::Shelf(0), "Watched".to_owned(), true)]
    );
}

#[test]
fn a_wrapped_series_with_an_unwatched_episode_shows_its_short_meta() {
    let app = three_shelves_after(&[(A_2, watched_at(3))]);

    assert_eq!(
        labels_named(&app, "A"),
        [(RowId::Shelf(0), "2 episodes".to_owned(), false)]
    );
}

#[test]
fn a_rewatch_stopped_partway_shows_its_short_meta_on_its_shelf() {
    let stopped_partway = Entry {
        watched: true,
        ..unfinished_at(9)
    };
    let app = three_shelves_after(&[(A_2, watched_at(2)), (A_1, stopped_partway)]);

    assert_eq!(
        labels_named(&app, "A"),
        [
            (RowId::Continue, "S1, E1".to_owned(), false),
            (RowId::Shelf(0), "2 episodes".to_owned(), false)
        ]
    );
}

#[test]
fn a_rewatch_past_an_early_episode_keeps_watched_on_its_shelf() {
    let app = three_shelves_after(&[(A_2, watched_at(1)), (A_1, watched_at(5))]);

    assert_eq!(
        labels_named(&app, "A"),
        [
            (RowId::Continue, "S1, E2".to_owned(), false),
            (RowId::Shelf(0), "Watched".to_owned(), true)
        ]
    );
}

#[test]
fn a_mark_that_completes_a_series_shows_watched_on_its_shelf_after_back() {
    let mut app = three_shelves_after(&[(A_1, watched_at(5))]);
    press(&mut app, &[Action::Down, Action::Confirm]);

    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);
    press(&mut app, &[Action::Back]);

    assert_eq!(row_ids(&app), THREE_SHELF_IDS);
    assert_eq!(
        labels_named(&app, "A"),
        [(RowId::Shelf(0), "Watched".to_owned(), true)]
    );
}

#[test]
fn an_unmark_in_a_watched_series_shows_its_short_meta_on_its_shelf_after_back() {
    let mut app = three_shelves_after(&[(A_1, watched_at(1)), (A_2, watched_at(2))]);
    press(&mut app, &[Action::Confirm]);

    assert_eq!(app.handle(Action::ToggleWatched).len(), 2);
    press(&mut app, &[Action::Back]);

    assert_eq!(
        labels_named(&app, "A"),
        [(RowId::Shelf(0), "2 episodes".to_owned(), false)]
    );
}
