//! The steady grid of `specs/015-steady-grid.md`: halfway through `focus-duration` after a change,
//! read from the element tree.

use std::path::Path;
use std::time::Duration;

use shuriken::app::{Action, App};
use shuriken::library::Video;
use shuriken::progress::Store;
use shuriken::ui::{self, AppWindow, BrowseModels, Theme};
use slint::ComponentHandle;
use xtask::profiles::{PROFILES, profile};

use crate::harness;
use crate::progress::Seed;
use crate::screens::{self, press, select_series, series_index};
use crate::tree::ElementTree;

const ONE_PIECE: &str = "One Piece";
const NEON_GENESIS_EVANGELION: &str = "Neon Genesis Evangelion";
const POKEMON: &str = "Pokémon";
/// A series that exists in this module only, sorted just after `POKEMON`
/// (`specs/015-steady-grid.md`, UI tests).
const POKEMON_HORIZONS: &str = "Pokémon Horizons";
/// The number of episodes of each of `POKEMON_HORIZONS`' seasons, the first season first.
const HORIZONS_SEASONS: [u32; 3] = [9, 2, 2];

/// The parts of the browse screen that a season change shows in their places at once
/// (`specs/015-steady-grid.md`, UT-19).
const SHOWN_AT_ONCE: [&str; 5] = [
    "::episode-card",
    "::name",
    "::series-meta",
    "::season-pill",
    "::pill-line",
];

/// The element trees of `window` halfway through `Theme.focus-duration` after `change` acts on
/// `app` and `ui::sync` shows it, and once every animation has finished.
fn midway_and_settled(
    window: &AppWindow,
    app: &mut App,
    models: &BrowseModels,
    change: impl FnOnce(&mut App),
) -> (ElementTree, ElementTree) {
    // Reading the tree evaluates every animated property, so the change animates from it.
    let _ = ElementTree::read(window);
    change(app);
    ui::sync(window, app, models);
    let focus_duration = window.global::<Theme>().get_focus_duration();
    harness::advance_animations(Duration::from_millis(focus_duration.unsigned_abs() / 2));
    let midway = ElementTree::read(window);
    harness::finish_animations();
    let settled = ElementTree::read(window);
    (midway, settled)
}

/// Asserts that halfway through `Theme.focus-duration` after `change`, every part of
/// `SHOWN_AT_ONCE` is in its final place.
fn assert_shows_at_once(
    window: &AppWindow,
    app: &mut App,
    models: &BrowseModels,
    at: &str,
    change: impl FnOnce(&mut App),
) {
    let (midway, settled) = midway_and_settled(window, app, models, change);
    assert!(
        settled.named("::episode-card").next().is_some(),
        "{at}: no card shows"
    );
    for name in SHOWN_AT_ONCE {
        let rects = |tree: &ElementTree| tree.named(name).map(|node| node.rect).collect::<Vec<_>>();
        assert_eq!(
            rects(&midway),
            rects(&settled),
            "{at}: {name} is not in its final place midway"
        );
    }
}

/// What the store holds once One Piece's first eight episodes are watched, so that its grid opens
/// on next up's row, below the first row its neighbours open on.
fn one_piece_seed(videos: &[Video]) -> Store {
    (1..=8)
        .fold(Seed::new(videos), |seed, episode| {
            seed.watched(&format!("{ONE_PIECE} - S01E{episode:02}"))
        })
        .store
}

/// `POKEMON_HORIZONS`' episodes, which exist only as scan results.
fn horizons(root: &Path) -> Vec<Video> {
    let mut size = 600_000_000;
    let mut videos = Vec::new();
    for (season, episodes) in (1..).zip(HORIZONS_SEASONS) {
        for episode in 1..=episodes {
            let path = root.join(format!(
                "{POKEMON_HORIZONS}/Season {season}/{POKEMON_HORIZONS} - S{season:02}E{episode:02}.mkv"
            ));
            videos.push(Video::new(root, path, size));
            size += 7_000_000;
        }
    }
    videos
}

/// A seed with `POKEMON_HORIZONS`' first eight episodes watched, so that its grid opens on next
/// up's row, the third.
fn horizons_seed(videos: &[Video]) -> Seed<'_> {
    (1..=8).fold(Seed::new(videos), |seed, episode| {
        seed.watched(&format!("Horizons - S01E{episode:02}"))
    })
}

/// The left edge of the pill line `tree` shows.
fn pill_line_x(tree: &ElementTree) -> f32 {
    tree.named("::pill-line")
        .next()
        .expect("a pill line shows")
        .rect
        .x
}

/// A change to `App`, and what the failure messages call it.
type NamedChange = (&'static str, fn(&mut App));

/// Taps the tile of the series called `name`, which the series row shows.
fn tap_tile_of(app: &mut App, name: &str) {
    let offset = series_index(app, name) - app.first_tile();
    press(app, &[Action::TapTile(offset)]);
}

/// The `y` of each episode card of `tree`, in tree order.
fn card_tops(tree: &ElementTree) -> Vec<f32> {
    tree.named("::episode-card")
        .map(|node| node.rect.y)
        .collect()
}

#[test]
fn ut20_a_scroll_within_a_season_slides_the_cards() {
    let library = screens::test_library();
    for profile in PROFILES {
        let mut app = App::new(&library.folder, Some(library.home.path()));
        let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
            app.finish_scan(library.videos.clone());
            select_series(app, "One Piece");
            press(app, &[Action::Confirm]);
        });
        for _ in 1..window.get_grid_rows() {
            press(&mut app, &[Action::Down]);
        }
        let theme = window.global::<Theme>();
        let row_pitch = theme.get_card_height() + theme.get_tile_gap();

        for action in [Action::Down, Action::PageDown, Action::PageUp] {
            let at = format!("{action:?} at {}", profile.name);
            let row_before = app.first_row();
            let (midway, settled) =
                midway_and_settled(&window, &mut app, &models, |app| press(app, &[action]));
            let rows_scrolled = app.first_row() as f32 - row_before as f32;
            assert_ne!(rows_scrolled, 0.0, "{at}: the grid does not scroll");
            let distance = rows_scrolled * row_pitch;

            let (midway_tops, settled_tops) = (card_tops(&midway), card_tops(&settled));
            assert!(!settled_tops.is_empty(), "{at}: no card shows");
            assert_eq!(midway_tops.len(), settled_tops.len(), "{at}");
            for (card, (midway_y, settled_y)) in midway_tops.iter().zip(&settled_tops).enumerate() {
                let share_left = (midway_y - settled_y) / distance;
                assert!(
                    share_left > 0.0 && share_left < 1.0,
                    "{at}: card {card} is {share_left} of the {distance} px scroll from its \
                     place midway, not between its old and new places"
                );
            }
        }
    }
}

#[test]
fn ut19_a_series_row_move_shows_the_grid_at_once() {
    let library = screens::test_library();
    let changes: [NamedChange; 5] = [
        ("Right", |app| press(app, &[Action::Right])),
        ("Right", |app| press(app, &[Action::Right])),
        ("Left", |app| press(app, &[Action::Left])),
        ("Left", |app| press(app, &[Action::Left])),
        ("a tap on the One Piece tile", |app| {
            tap_tile_of(app, ONE_PIECE)
        }),
    ];
    for profile in PROFILES {
        let mut app = App::new(&library.folder, Some(library.home.path()));
        let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
            app.set_progress(one_piece_seed(&library.videos));
            app.finish_scan(library.videos.clone());
            select_series(app, NEON_GENESIS_EVANGELION);
        });

        for (change_name, change) in changes {
            let from = app.selected_name().to_owned();
            let row_before = app.first_row();
            let at = format!("{change_name} from {from} at {}", profile.name);
            assert_shows_at_once(&window, &mut app, &models, &at, change);
            assert_ne!(
                app.first_row(),
                row_before,
                "{at}: the grid opens on the row it showed"
            );
        }
    }
}

#[test]
fn ut19_a_move_between_pills_and_no_pills_shows_the_grid_at_once() {
    let library = screens::test_library();
    let changes: [NamedChange; 4] = [
        ("Right", |app| press(app, &[Action::Right])),
        ("Right", |app| press(app, &[Action::Right])),
        ("Left", |app| press(app, &[Action::Left])),
        ("Left", |app| press(app, &[Action::Left])),
    ];
    for profile in PROFILES {
        let mut app = App::new(&library.folder, Some(library.home.path()));
        let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
            app.finish_scan(library.videos.clone());
            select_series(app, "Perfect Blue (1997)");
        });

        for (change_name, change) in changes {
            let from = app.selected_name().to_owned();
            let had_pills = !app.pills().is_empty();
            let at = format!("{change_name} from {from} at {}", profile.name);
            assert_shows_at_once(&window, &mut app, &models, &at, change);
            assert_ne!(
                !app.pills().is_empty(),
                had_pills,
                "{at}: the pills neither came nor went"
            );
        }
    }
}

#[test]
fn ut19_a_pill_move_shows_the_grid_at_once() {
    let library = screens::test_library();
    let mut videos = library.videos.clone();
    videos.extend(horizons(&library.folder));
    for profile in PROFILES {
        let mut app = App::new(&library.folder, Some(library.home.path()));
        let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
            app.set_progress(horizons_seed(&videos).store);
            app.finish_scan(videos.clone());
        });
        assert_eq!(app.selected_name(), POKEMON_HORIZONS, "at {}", profile.name);
        assert_eq!(app.first_row(), 2, "at {}", profile.name);

        press(&mut app, &[Action::Down]);
        ui::sync(&window, &app, &models);
        harness::finish_animations();
        let at = format!("Right in {POKEMON_HORIZONS}' pills at {}", profile.name);
        assert_shows_at_once(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Right])
        });
        assert_eq!(app.first_row(), 0, "{at}");
    }
}

#[test]
fn ut21_a_new_series_shows_its_pill_line_at_once() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let mut videos = library.videos.clone();
    videos.extend(horizons(&library.folder));
    let store = horizons_seed(&videos).watched("S11E01").store;
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.set_progress(store);
        app.finish_scan(videos);
    });
    let page_x = window.global::<Theme>().get_page_x();
    assert_eq!(app.selected_name(), POKEMON);
    let scrolled_x = pill_line_x(&ElementTree::read(&window));
    assert!(
        scrolled_x < page_x,
        "{POKEMON}'s pill line starts at {scrolled_x}, not scrolled left of {page_x}"
    );

    let at = format!("Right from {POKEMON} at tv-1080");
    assert_shows_at_once(&window, &mut app, &models, &at, |app| {
        press(app, &[Action::Right])
    });
    assert_eq!(app.selected_name(), POKEMON_HORIZONS, "{at}");
    assert_eq!(app.first_row(), 2, "{at}");

    let at = format!("Left from {POKEMON_HORIZONS} at tv-1080");
    assert_shows_at_once(&window, &mut app, &models, &at, |app| {
        press(app, &[Action::Left])
    });
    assert_eq!(app.selected_name(), POKEMON, "{at}");
    let back_x = pill_line_x(&ElementTree::read(&window));
    assert!(
        back_x < page_x,
        "{at}: {POKEMON}'s pill line starts at {back_x}, not scrolled left of {page_x}"
    );
}
