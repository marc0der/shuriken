//! The steady grid of `specs/015-steady-grid.md`, also on the way back to next up of
//! `specs/020-back-to-next-up.md`: halfway through `focus-duration` after a change, read from the
//! element tree.

use std::path::Path;

use shuriken::app::{Action, App};
use shuriken::library::Video;
use shuriken::progress::Store;
use shuriken::ui::{self, AppWindow, BrowseModels, Theme};
use slint::ComponentHandle;
use xtask::profiles::{PROFILES, profile};

use crate::harness;
use crate::layout::{intersect, near, same_rect};
use crate::progress::Seed;
use crate::screens::{
    self, State, TestLibrary, focus_duration, press, select_series, series_index,
};
use crate::tree::{ElementTree, Node, Rect};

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

/// The parts of the browse screen that the grid area never overlaps (`specs/015-steady-grid.md`,
/// FR-4).
const OUTSIDE_THE_GRID_AREA: [&str; 6] = [
    "::series-tile",
    "::name",
    "::series-meta",
    "::season-pill",
    "::error-banner",
    "::hint-row",
];

/// Whether `node` is the grid area's item that cuts the cards it holds.
fn is_grid_area_clip(node: &Node) -> bool {
    node.name.ends_with("::grid-area") && node.clips
}

/// The grid area of `tree`.
fn grid_area(tree: &ElementTree) -> &Node {
    tree.nodes
        .iter()
        .find(|node| is_grid_area_clip(node))
        .expect("a grid area cuts the cards")
}

/// Asserts that every episode card of `tree` lies in the grid area, which cuts it, and that the
/// grid area overlaps no visible part of `OUTSIDE_THE_GRID_AREA`.
fn assert_cards_in_grid_area(tree: &ElementTree, at: &str) {
    for card in tree.named("::episode-card") {
        assert!(
            tree.ancestors(card).any(is_grid_area_clip),
            "{at}: {} at {:?} lies in no grid area that cuts it",
            card.name,
            card.rect
        );
    }
    let area = grid_area(tree);
    for name in OUTSIDE_THE_GRID_AREA {
        for node in tree.named(name).filter(|node| node.visible) {
            assert!(
                !intersect(area.rect, node.rect),
                "{at}: the grid area at {:?} overlaps {} at {:?}",
                area.rect,
                node.name,
                node.rect
            );
        }
    }
}

/// The element trees of `window` halfway through `Theme.focus-duration` after `change` acts on
/// `app` and `ui::sync` shows it, and once every animation has finished. Asserts that midway every
/// card lies in the grid area, which overlaps nothing outside it.
fn midway_and_settled(
    window: &AppWindow,
    app: &mut App,
    models: &BrowseModels,
    at: &str,
    change: impl FnOnce(&mut App),
) -> (ElementTree, ElementTree) {
    // Reading the tree evaluates every animated property, so the change animates from it.
    let _ = ElementTree::read(window);
    change(app);
    ui::sync(window, app, models);
    harness::advance_animations(focus_duration(window) / 2);
    let midway = ElementTree::read(window);
    assert_cards_in_grid_area(&midway, &format!("{at}, midway"));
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
    let (midway, settled) = midway_and_settled(window, app, models, at, change);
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

/// The card of One Piece's next up, E09, once `one_piece_seed` has watched the eight episodes
/// before it.
const ONE_PIECE_NEXT_UP: usize = 8;

/// The episodes of the series called `name`, which exist only as scan results: the count of each
/// season's episodes in `seasons`, the first season first.
fn series_videos(root: &Path, name: &str, seasons: &[u32]) -> Vec<Video> {
    (1..)
        .zip(seasons)
        .flat_map(|(season, &episodes)| {
            (1..=episodes).map(move |episode| {
                let path = root.join(format!(
                    "{name}/Season {season}/{name} - S{season:02}E{episode:02}.mkv"
                ));
                Video::new(root, path, 1_400_000_000)
            })
        })
        .collect()
}

/// `POKEMON_HORIZONS`' episodes.
fn horizons(root: &Path) -> Vec<Video> {
    series_videos(root, POKEMON_HORIZONS, &HORIZONS_SEASONS)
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

/// Selects the series called `name`, shows it in `window` and finishes every animation, so that
/// the next change starts from that series' grid at rest.
fn show_series(window: &AppWindow, app: &mut App, models: &BrowseModels, name: &str) {
    select_series(app, name);
    ui::sync(window, app, models);
    harness::finish_animations();
}

/// The rect of each episode card of `tree`, in tree order.
fn card_rects(tree: &ElementTree) -> Vec<Rect> {
    tree.named("::episode-card").map(|node| node.rect).collect()
}

/// The `y` of each episode card of `tree`, in tree order.
fn card_tops(tree: &ElementTree) -> Vec<f32> {
    tree.named("::episode-card")
        .map(|node| node.rect.y)
        .collect()
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "debt: a named helper that turns a count or index into f32 and says how it rounds"
)]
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
                midway_and_settled(&window, &mut app, &models, &at, |app| press(app, &[action]));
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

/// `library` and `POKEMON_HORIZONS` scanned at tv-1080, with `POKEMON` played last, so that it is
/// selected on its last season and its pill line is scrolled.
fn browse_pokemon_on_its_last_season(library: &TestLibrary) -> (App, AppWindow, BrowseModels) {
    let tv_1080 = profile("tv-1080").unwrap();
    let mut videos = library.videos.clone();
    videos.extend(horizons(&library.folder));
    let store = horizons_seed(&videos).watched("S11E01").store;
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.set_progress(store);
        app.finish_scan(videos);
    });
    (app, window, models)
}

#[test]
fn ut21_a_new_series_shows_its_pill_line_at_once() {
    let library = screens::test_library();
    let (mut app, window, models) = browse_pokemon_on_its_last_season(&library);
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

#[test]
fn a_pill_move_within_one_series_slides_the_pill_line() {
    let library = screens::test_library();
    let (mut app, window, models) = browse_pokemon_on_its_last_season(&library);
    assert_eq!(app.selected_name(), POKEMON);
    press(&mut app, &[Action::Down]);
    ui::sync(&window, &app, &models);
    harness::finish_animations();
    let start_x = pill_line_x(&ElementTree::read(&window));

    let at = format!("Left in {POKEMON}'s pills at tv-1080");
    let (midway, settled) = midway_and_settled(&window, &mut app, &models, &at, |app| {
        press(app, &[Action::Left])
    });
    assert_eq!(app.selected_name(), POKEMON, "{at}");
    let (midway_x, settled_x) = (pill_line_x(&midway), pill_line_x(&settled));
    assert!(
        !near(settled_x, start_x),
        "{at}: the pill line stays at {start_x}"
    );
    assert!(
        midway_x > start_x.min(settled_x) && midway_x < start_x.max(settled_x),
        "{at}: the pill line starts at {midway_x} midway, not between {start_x} and {settled_x}"
    );
}

#[test]
fn each_series_row_cause_shows_the_new_season_at_once() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.set_progress(one_piece_seed(&library.videos));
        app.finish_scan(library.videos.clone());
    });
    let one_piece = series_index(&app, ONE_PIECE);
    let tiles = usize::try_from(window.get_tiles_visible()).unwrap();
    let series_name = |app: &App, index: usize| app.shows().unwrap().series[index].name.clone();
    let page_before = series_name(&app, one_piece - tiles);
    let page_after = series_name(&app, one_piece + tiles);

    let causes: [(&str, NamedChange); 5] = [
        (
            &page_before,
            ("PageDown", |app| press(app, &[Action::PageDown])),
        ),
        (&page_after, ("PageUp", |app| press(app, &[Action::PageUp]))),
        (
            NEON_GENESIS_EVANGELION,
            ("MoveRight", |app| press(app, &[Action::MoveRight])),
        ),
        (
            "Paprika (2006)",
            ("MoveLeft", |app| press(app, &[Action::MoveLeft])),
        ),
        (
            "86 Eighty-Six",
            ("the end of a drag along the series row", |app| {
                let drag_to = series_index(app, ONE_PIECE) - 2;
                let by = i32::try_from(drag_to).unwrap() - i32::try_from(app.first_tile()).unwrap();
                press(app, &[Action::ScrollTiles(by)]);
                assert_eq!(app.first_tile(), drag_to, "the drag stops short");
                press(app, &[Action::TilesDragEnded]);
            }),
        ),
    ];
    for (from, (cause, change)) in causes {
        show_series(&window, &mut app, &models, from);
        let at = format!("{cause} from {from} at tv-1080");
        assert_ne!(app.first_row(), 2, "{at}: the grid already shows row 2");
        assert_shows_at_once(&window, &mut app, &models, &at, change);
        assert_eq!(app.selected_name(), ONE_PIECE, "{at}");
        assert_eq!(app.first_row(), 2, "{at}");
    }
}

#[test]
fn each_pill_cause_shows_the_new_season_at_once() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let mut videos = library.videos.clone();
    videos.extend(horizons(&library.folder));
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.set_progress(horizons_seed(&videos).store);
        app.finish_scan(videos.clone());
    });
    assert_eq!(app.selected_name(), POKEMON_HORIZONS);
    press(&mut app, &[Action::Down]);
    ui::sync(&window, &app, &models);
    harness::finish_animations();

    let causes: [NamedChange; 5] = [
        ("Right", |app| press(app, &[Action::Right])),
        ("Left", |app| press(app, &[Action::Left])),
        ("MoveRight", |app| press(app, &[Action::MoveRight])),
        ("MoveLeft", |app| press(app, &[Action::MoveLeft])),
        ("a tap on the second pill", |app| {
            press(app, &[Action::TapSeason(1)])
        }),
    ];
    for (cause, change) in causes {
        let season_before = app.selected_season();
        let row_before = app.first_row();
        let at = format!("{cause} in {POKEMON_HORIZONS}' pills at tv-1080");
        assert_shows_at_once(&window, &mut app, &models, &at, change);
        assert_ne!(
            app.selected_season(),
            season_before,
            "{at}: the season stays"
        );
        assert_ne!(
            app.first_row(),
            row_before,
            "{at}: the grid opens on the row it showed"
        );
    }
}

#[test]
fn the_grid_area_spans_the_top_row_to_the_hint_bar_or_banner() {
    let library = screens::test_library();
    for profile in PROFILES {
        for state in [State::Series, State::LongSeason, State::Failed] {
            let at = format!("the {} state at {}", state.name(), profile.name);
            let (window, _) = screens::draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let area = grid_area(&tree).rect;
            let top_card = tree
                .named("::episode-card")
                .next()
                .unwrap_or_else(|| panic!("{at}: no card shows"));
            let headroom = window.global::<Theme>().get_tile_gap() / 2.0;
            let banner = tree.named("::error-banner").find(|node| node.visible);
            assert_eq!(
                banner.is_some(),
                state == State::Failed,
                "{at}: the error banner shows only after a failure"
            );
            let hint_row = tree
                .named("::hint-row")
                .next()
                .unwrap_or_else(|| panic!("{at}: no hint row shows"));
            let bottom = banner.unwrap_or(hint_row).rect.y;

            assert!(
                near(area.y, top_card.rect.y - headroom),
                "{at}: the grid area starts at {}, not half a tile gap ({headroom}) above the \
                 top row at {}",
                area.y,
                top_card.rect.y
            );
            assert!(
                near(area.y + area.height, bottom),
                "{at}: the grid area ends at {}, not at the top of the banner or hint row at \
                 {bottom}",
                area.y + area.height
            );
        }
    }
}

#[test]
fn a_finished_scan_shows_its_grid_at_once() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |_| {});
    assert!(
        app.shows().is_none(),
        "the scan has finished before the check"
    );

    let at = "a finished scan at tv-1080";
    assert_shows_at_once(&window, &mut app, &models, at, |app| {
        app.set_progress(one_piece_seed(&library.videos));
        app.finish_scan(library.videos.clone());
    });
    assert_eq!(app.selected_name(), ONE_PIECE, "{at}");
    assert_eq!(app.first_row(), 2, "{at}");
}

#[test]
fn a_return_from_playback_shows_the_next_season_at_once() {
    let root = Path::new("/media");
    let tv_1080 = profile("tv-1080").unwrap();
    let mut app = App::new(root, None);
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.finish_scan(series_videos(root, "Series", &[16, 2]));
        press(app, &[Action::Down, Action::Down]);
        press(app, &[Action::Right; 15]);
    });
    assert_eq!(app.selected_season(), Some(0));
    assert!(
        app.first_row() > 0,
        "the last card of season 1 shows on the first row"
    );

    let at = "the end of season 1's last episode at tv-1080";
    assert_shows_at_once(&window, &mut app, &models, at, |app| {
        press(app, &[Action::Confirm]);
        app.set_duration(Some(1440.0));
        let _ = app.playback_started();
        let _ = app.playback_ended();
    });
    assert_eq!(app.selected_season(), Some(1), "{at}");
    assert_eq!(app.first_row(), 0, "{at}");
}

#[test]
fn the_selected_series_tapped_again_keeps_its_grid() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.set_progress(one_piece_seed(&library.videos));
        app.finish_scan(library.videos.clone());
    });
    assert_eq!(app.selected_name(), ONE_PIECE);
    press(&mut app, &[Action::ScrollGrid(1)]);
    ui::sync(&window, &app, &models);
    harness::finish_animations();
    let rects_before = card_rects(&ElementTree::read(&window));

    let at = format!("a tap on the {ONE_PIECE} tile at tv-1080");
    assert_shows_at_once(&window, &mut app, &models, &at, |app| {
        tap_tile_of(app, ONE_PIECE)
    });
    assert_eq!(
        card_rects(&ElementTree::read(&window)),
        rects_before,
        "{at}: the cards move"
    );
    assert_eq!(app.selected_name(), ONE_PIECE, "{at}");
    assert_eq!(app.first_row(), 3, "{at}");
}

/// How far, in rows, a drag scrolls One Piece's grid in the tests of a season change during a
/// slide.
const DRAGGED_ROWS: i32 = 3;

/// Drags the shown grid by `rows`, shows the drag in `window` and advances a quarter of
/// `Theme.focus-duration`. Asserts that the grid's top row is still sliding then.
fn drag_grid_partway(
    window: &AppWindow,
    app: &mut App,
    models: &BrowseModels,
    rows: i32,
    at: &str,
) {
    let row_before = app.first_row();
    let _ = ElementTree::read(window);
    press(app, &[Action::ScrollGrid(rows)]);
    assert_ne!(
        app.first_row(),
        row_before,
        "{at}: the drag scrolls nothing"
    );
    ui::sync(window, app, models);
    harness::advance_animations(focus_duration(window) / 4);
    let tree = ElementTree::read(window);
    let top_card = tree
        .named("::episode-card")
        .next()
        .unwrap_or_else(|| panic!("{at}: no card shows"));
    let headroom = window.global::<Theme>().get_tile_gap() / 2.0;
    let offset = top_card.rect.y - grid_area(&tree).rect.y;
    assert!(
        !near(offset, headroom),
        "{at}: the grid has stopped sliding a quarter of the way through"
    );
}

/// The rect of each episode card of `tree`, in tree order, relative to the grid area's top left.
fn cards_in_grid_area(tree: &ElementTree) -> Vec<Rect> {
    let area = grid_area(tree).rect;
    tree.named("::episode-card")
        .map(|node| Rect {
            x: node.rect.x - area.x,
            y: node.rect.y - area.y,
            ..node.rect
        })
        .collect()
}

#[test]
fn a_season_change_stops_a_slide_to_another_row() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.finish_scan(library.videos.clone());
        select_series(app, ONE_PIECE);
    });
    let at = format!("Right during a slide down {ONE_PIECE}'s grid at tv-1080");
    drag_grid_partway(&window, &mut app, &models, DRAGGED_ROWS, &at);
    let slide_row = app.first_row();

    assert_shows_at_once(&window, &mut app, &models, &at, |app| {
        press(app, &[Action::Right])
    });
    assert_ne!(app.selected_name(), ONE_PIECE, "{at}");
    assert_ne!(
        app.first_row(),
        slide_row,
        "{at}: the new season opens on the row the slide went to"
    );
}

#[test]
fn a_season_change_stops_a_slide_to_the_same_row() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.finish_scan(library.videos.clone());
        select_series(app, ONE_PIECE);
    });
    press(&mut app, &[Action::ScrollGrid(DRAGGED_ROWS)]);
    ui::sync(&window, &app, &models);
    harness::finish_animations();
    let at = format!("Right during a slide up {ONE_PIECE}'s grid at tv-1080");
    drag_grid_partway(&window, &mut app, &models, -DRAGGED_ROWS, &at);
    let slide_row = app.first_row();

    assert_shows_at_once(&window, &mut app, &models, &at, |app| {
        press(app, &[Action::Right])
    });
    assert_ne!(app.selected_name(), ONE_PIECE, "{at}");
    assert_eq!(
        app.first_row(),
        slide_row,
        "{at}: the new season opens on another row than the slide went to"
    );
}

#[test]
fn a_sync_without_a_grid_change_lets_the_slide_end_on_time() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.finish_scan(library.videos.clone());
        select_series(app, ONE_PIECE);
    });
    let at = format!("a second sync during a slide down {ONE_PIECE}'s grid at tv-1080");
    drag_grid_partway(&window, &mut app, &models, DRAGGED_ROWS, &at);

    ui::sync(&window, &app, &models);
    let slide = focus_duration(&window);
    harness::advance_animations(slide - slide / 4);
    let on_time = card_rects(&ElementTree::read(&window));
    harness::finish_animations();
    let settled = card_rects(&ElementTree::read(&window));
    assert!(!settled.is_empty(), "{at}: no card shows");
    assert_eq!(
        on_time, settled,
        "{at}: the cards still slide once focus-duration has passed since the drag"
    );
}

#[test]
fn a_season_change_during_the_page_scroll_keeps_the_cards_in_place() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.set_progress(one_piece_seed(&library.videos));
        app.finish_scan(library.videos.clone());
        press(app, &[Action::Confirm]);
    });
    assert_eq!(app.selected_name(), ONE_PIECE);
    // Reading the tree evaluates the page scroll, so Back animates it from the grid's layout.
    let _ = ElementTree::read(&window);
    press(&mut app, &[Action::Back]);
    ui::sync(&window, &app, &models);
    harness::advance_animations(focus_duration(&window) / 4);

    let at = format!("Right from {ONE_PIECE} during the page scroll at tv-1080");
    let row_before = app.first_row();
    let (midway, settled) = midway_and_settled(&window, &mut app, &models, &at, |app| {
        press(app, &[Action::Right])
    });
    assert_ne!(app.selected_name(), ONE_PIECE, "{at}");
    assert_ne!(
        app.first_row(),
        row_before,
        "{at}: the grid opens on the row it showed"
    );
    assert_cards_in_place_as_the_page_scrolls(&midway, &settled, &at);
}

/// Asserts that midway every card is in its final place within the grid area, while the grid
/// area is still on its way with the page scroll between 005's layouts
/// (`specs/015-steady-grid.md`, Errors and edge cases).
fn assert_cards_in_place_as_the_page_scrolls(
    midway: &ElementTree,
    settled: &ElementTree,
    at: &str,
) {
    assert!(
        settled.named("::episode-card").next().is_some(),
        "{at}: no card shows"
    );
    let midway_cards = cards_in_grid_area(midway);
    let settled_cards = cards_in_grid_area(settled);
    assert_eq!(midway_cards.len(), settled_cards.len(), "{at}");
    for (card, (midway_rect, settled_rect)) in midway_cards.iter().zip(&settled_cards).enumerate() {
        assert!(
            same_rect(*midway_rect, *settled_rect),
            "{at}: card {card} is at {midway_rect:?} in the grid area midway, not at \
             {settled_rect:?}"
        );
    }
    let (midway_top, settled_top) = (grid_area(midway).rect.y, grid_area(settled).rect.y);
    assert!(
        !near(midway_top, settled_top),
        "{at}: the grid area is at its final top {settled_top} midway, so the page scroll \
         has stopped"
    );
}

#[test]
fn ut30_back_from_another_season_shows_next_up_s_season_at_once() {
    let library = screens::test_library();
    let mut videos = library.videos.clone();
    videos.extend(horizons(&library.folder));
    for profile in PROFILES {
        let mut app = App::new(&library.folder, Some(library.home.path()));
        let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
            // Next up is E05, on the second row of the first season, with a row after it.
            let store = (1..=4)
                .fold(Seed::new(&videos), |seed, episode| {
                    seed.watched(&format!("Horizons - S01E{episode:02}"))
                })
                .store;
            app.set_progress(store);
            app.finish_scan(videos.clone());
            press(app, &[Action::Down, Action::Right, Action::Down]);
        });
        let at = format!(
            "Back from {POKEMON_HORIZONS}' second season at {}",
            profile.name
        );
        assert_eq!(app.selected_name(), POKEMON_HORIZONS, "{at}");
        assert_eq!(
            (app.selected_season(), app.first_row()),
            (Some(1), 0),
            "{at}"
        );

        let (midway, settled) = midway_and_settled(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Back]);
        });

        assert_eq!(
            app.selected_season(),
            Some(0),
            "{at}: next up's season is not selected"
        );
        assert_eq!(app.first_row(), 1, "{at}: next up's row is not on top");
        assert_cards_in_place_as_the_page_scrolls(&midway, &settled, &at);
    }
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "debt: a named helper that turns a count or index into f32 and says how it rounds"
)]
fn ut30_back_from_rows_below_next_up_slides_the_cards() {
    let library = screens::test_library();
    for profile in PROFILES {
        let mut app = App::new(&library.folder, Some(library.home.path()));
        let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
            app.set_progress(one_piece_seed(&library.videos));
            app.finish_scan(library.videos.clone());
            press(app, &[Action::Confirm]);
            press(app, &[Action::Down; 3]);
        });
        let at = format!(
            "Back from three rows below {ONE_PIECE}'s next up at {}",
            profile.name
        );
        let columns = usize::try_from(window.get_grid_columns()).unwrap();
        let next_up_row = ONE_PIECE_NEXT_UP / columns;
        let row_before = app.first_row();
        assert_eq!(app.selected_name(), ONE_PIECE, "{at}");
        assert_eq!(app.card(), Some(ONE_PIECE_NEXT_UP + 3 * columns), "{at}");
        assert!(
            row_before > next_up_row,
            "{at}: the grid still shows next up's row on top"
        );
        let theme = window.global::<Theme>();
        let row_pitch = theme.get_card_height() + theme.get_tile_gap();

        let (midway, settled) = midway_and_settled(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Back]);
        });

        assert_eq!(
            app.first_row(),
            next_up_row,
            "{at}: next up's row is not on top"
        );
        let distance = (next_up_row as f32 - row_before as f32) * row_pitch;
        let (midway_cards, settled_cards) =
            (cards_in_grid_area(&midway), cards_in_grid_area(&settled));
        assert!(!settled_cards.is_empty(), "{at}: no card shows");
        assert_eq!(midway_cards.len(), settled_cards.len(), "{at}");
        for (card, (midway_rect, settled_rect)) in
            midway_cards.iter().zip(&settled_cards).enumerate()
        {
            let share_left = (midway_rect.y - settled_rect.y) / distance;
            assert!(
                share_left > 0.0 && share_left < 1.0,
                "{at}: card {card} is {share_left} of the {distance} px scroll from its place \
                 in the grid area midway, not between its old and new rows"
            );
        }
    }
}
