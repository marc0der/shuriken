//! The steady grid of `specs/015-steady-grid.md`, also on the way back to next up of
//! `specs/020-back-to-next-up.md`: halfway through `focus-duration` after a change, read from the
//! element tree.

use std::path::Path;

use shuriken::app::{Action, App};
use shuriken::library::Video;
use shuriken::progress::Store;
use shuriken::ui::{self, AppWindow, BrowseModels, Theme};
use slint::ComponentHandle;
use xtask::profiles::{PROFILES, Profile, profile};

use crate::harness;
use crate::layout::{intersect, near};
use crate::progress::Seed;
use crate::screens::{
    self, ATTACK_ON_TITAN, State, TestLibrary, focus_duration, press, select_series,
};
use crate::tree::{ElementTree, Node, Rect};

const ONE_PIECE: &str = "One Piece";
const POKEMON: &str = "Pokémon";
/// A series that exists in this module only, sorted just after `POKEMON`
/// (`specs/015-steady-grid.md`, UI tests).
const POKEMON_HORIZONS: &str = "Pokémon Horizons";
/// The number of episodes of each of `POKEMON_HORIZONS`' seasons, the first season first.
const HORIZONS_SEASONS: [u32; 3] = [40, 2, 2];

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

/// Shows `app` in `window` and lets every animation finish, as the frames between two inputs do.
fn settle(window: &AppWindow, app: &App, models: &BrowseModels) {
    ui::sync(window, app, models);
    harness::finish_animations();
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

/// The episodes of the series called `name` in `folder`, scanned from `root`, which exist only as
/// scan results: the count of each season's episodes in `seasons`, the first season first.
fn series_videos(root: &Path, folder: &Path, name: &str, seasons: &[u32]) -> Vec<Video> {
    (1..)
        .zip(seasons)
        .flat_map(|(season, &episodes)| {
            (1..=episodes).map(move |episode| {
                let path = folder.join(format!(
                    "{name}/Season {season}/{name} - S{season:02}E{episode:02}.mkv"
                ));
                Video::new(root, path, 1_400_000_000)
            })
        })
        .collect()
}

/// `POKEMON_HORIZONS`' episodes, in the anime folder of `library`.
fn horizons(library: &TestLibrary) -> Vec<Video> {
    series_videos(
        &library.folder,
        &library.anime,
        POKEMON_HORIZONS,
        &HORIZONS_SEASONS,
    )
}

/// A seed with `POKEMON_HORIZONS`' first thirty episodes watched, so that its page opens on next
/// up's row, below the first and above the last page.
fn horizons_seed(videos: &[Video]) -> Seed<'_> {
    (1..=30).fold(Seed::new(videos), |seed, episode| {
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

/// Focuses the pill of the selected season by a tap, which leaves the grid scrolled to next up's
/// row where A and Up would move the focus into the grid first.
fn tap_the_selected_pill(app: &mut App) {
    let season = app.selected_season().expect("a season is selected");
    press(app, &[Action::TapSeason(season)]);
}

/// A change to `App`, and what the failure messages call it.
type NamedChange = (&'static str, fn(&mut App));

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

/// `videos` scanned at `profile` with `store` as the watch progress and the home screen on the
/// series called `name`.
fn browse_series(
    library: &TestLibrary,
    videos: &[Video],
    store: &Store,
    profile: &Profile,
    name: &str,
) -> (App, AppWindow, BrowseModels) {
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
        app.set_progress(store.clone());
        app.finish_scan(videos.to_vec());
        select_series(app, name);
    });
    (app, window, models)
}

#[test]
fn ut40_a_on_a_series_shows_its_page_at_once() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (mut app, window, models) = browse_series(
            &library,
            &library.videos,
            &Store::default(),
            profile,
            ATTACK_ON_TITAN,
        );

        let at = format!("A on {ATTACK_ON_TITAN} at {}", profile.name);
        assert_shows_at_once(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Confirm])
        });
        assert!(app.page_open(), "{at}");
    }
}

#[test]
fn ut40_a_on_a_series_after_leaving_a_page_a_page_down_shows_its_page_at_once() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (mut app, window, models) = browse_series(
            &library,
            &library.videos,
            &Store::default(),
            profile,
            ONE_PIECE,
        );
        press(&mut app, &[Action::Confirm, Action::PageDown]);
        assert_ne!(app.first_row(), 0, "at {}", profile.name);
        settle(&window, &app, &models);
        press(&mut app, &[Action::Back]);
        select_series(&mut app, ATTACK_ON_TITAN);
        settle(&window, &app, &models);

        let at = format!(
            "A on {ATTACK_ON_TITAN} after {ONE_PIECE}'s page a page down at {}",
            profile.name
        );
        assert_shows_at_once(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Confirm])
        });
        assert_eq!(app.first_row(), 0, "{at}");
    }
}

#[test]
fn ut40_a_on_a_series_with_next_up_in_a_late_season_shows_its_pill_line_at_once() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (mut app, window, models) = browse_pokemon_on_its_last_season(&library, profile);
        assert_eq!(app.selected_name(), POKEMON, "at {}", profile.name);

        let at = format!("A on {POKEMON} at {}", profile.name);
        assert_shows_at_once(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Confirm])
        });
        assert_eq!(app.selected_season(), Some(11), "{at}");
        assert_pill_line_scrolled(&window, &at);
    }
}

#[test]
fn ut40_a_on_a_series_after_leaving_a_page_on_a_late_pill_shows_its_page_at_once() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (mut app, window, models) = browse_pokemon_on_its_last_season(&library, profile);
        press(&mut app, &[Action::Confirm, Action::Up]);
        assert_eq!(app.selected_season(), Some(11), "at {}", profile.name);
        settle(&window, &app, &models);
        press(&mut app, &[Action::Back]);
        select_series(&mut app, ATTACK_ON_TITAN);
        settle(&window, &app, &models);

        let at = format!(
            "A on {ATTACK_ON_TITAN} after {POKEMON}'s page on its last pill at {}",
            profile.name
        );
        assert_shows_at_once(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Confirm])
        });
        assert_eq!(app.selected_season(), Some(0), "{at}");
        let page_x = window.global::<Theme>().get_page_x();
        let line_x = pill_line_x(&ElementTree::read(&window));
        assert!(
            near(line_x, page_x),
            "{at}: the pill line at {line_x} is not at the page margin at {page_x}"
        );
    }
}

#[test]
fn ut40_a_pill_move_shows_the_grid_at_once() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (mut app, window, models) = browse_series(
            &library,
            &library.videos,
            &Store::default(),
            profile,
            ATTACK_ON_TITAN,
        );
        press(&mut app, &[Action::Confirm, Action::Up]);
        assert_eq!(app.selected_season(), Some(0), "at {}", profile.name);
        settle(&window, &app, &models);

        let at = format!("Right in {ATTACK_ON_TITAN}'s pills at {}", profile.name);
        assert_shows_at_once(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Right])
        });
        assert_eq!(app.selected_season(), Some(1), "{at}");
    }
}

#[test]
fn a_pill_move_off_next_up_s_row_shows_the_grid_at_once() {
    let library = screens::test_library();
    let mut videos = library.videos.clone();
    videos.extend(horizons(&library));
    let store = horizons_seed(&videos).store;
    for profile in PROFILES {
        let (mut app, window, models) =
            browse_series(&library, &videos, &store, profile, POKEMON_HORIZONS);
        press(&mut app, &[Action::Confirm]);
        assert_ne!(app.first_row(), 0, "at {}", profile.name);

        tap_the_selected_pill(&mut app);
        settle(&window, &app, &models);
        let at = format!("Right in {POKEMON_HORIZONS}' pills at {}", profile.name);
        assert_shows_at_once(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Right])
        });
        assert_eq!(app.first_row(), 0, "{at}");
    }
}

#[test]
fn a_page_reopened_in_one_frame_shows_its_grid_at_once() {
    let library = screens::test_library();
    let mut videos = library.videos.clone();
    videos.extend(horizons(&library));
    let store = horizons_seed(&videos).store;
    for profile in PROFILES {
        let (mut app, window, models) =
            browse_series(&library, &videos, &store, profile, POKEMON_HORIZONS);
        press(&mut app, &[Action::Confirm]);
        let next_up_row = app.first_row();
        assert_ne!(next_up_row, 0, "at {}", profile.name);
        for _ in 0..next_up_row {
            press(&mut app, &[Action::PageUp]);
        }
        assert_eq!(app.first_row(), 0, "at {}", profile.name);
        settle(&window, &app, &models);

        let at = format!("Back and A on {POKEMON_HORIZONS} at {}", profile.name);
        assert_shows_at_once(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Back, Action::Confirm])
        });
        assert_eq!(app.first_row(), next_up_row, "{at}");
    }
}

#[test]
fn a_page_reopened_in_one_frame_shows_its_pill_line_at_once() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (mut app, window, models) = browse_pokemon_on_its_last_season(&library, profile);
        press(&mut app, &[Action::Confirm, Action::Up]);
        press(&mut app, &[Action::Left; 11]);
        assert_eq!(app.selected_season(), Some(0), "at {}", profile.name);
        settle(&window, &app, &models);

        let at = format!("Back and A on {POKEMON} at {}", profile.name);
        assert_shows_at_once(&window, &mut app, &models, &at, |app| {
            press(app, &[Action::Back, Action::Confirm])
        });
        assert_eq!(app.selected_season(), Some(11), "{at}");
        assert_pill_line_scrolled(&window, &at);
    }
}

/// `library` and `POKEMON_HORIZONS` scanned at `profile`, with `POKEMON` played last and focused
/// on its shelf row, so that its next up lies in its last season, where its page opens with its
/// pill line scrolled.
fn browse_pokemon_on_its_last_season(
    library: &TestLibrary,
    profile: &Profile,
) -> (App, AppWindow, BrowseModels) {
    let mut videos = library.videos.clone();
    videos.extend(horizons(library));
    let store = horizons_seed(&videos).watched("S11E01").store;
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
        app.set_progress(store);
        app.finish_scan(videos);
        select_series(app, POKEMON);
    });
    (app, window, models)
}

/// Asserts that the pill line of `window` is scrolled left to show its selected pill; `at` names
/// the render.
fn assert_pill_line_scrolled(window: &AppWindow, at: &str) {
    let page_x = window.global::<Theme>().get_page_x();
    let line_x = pill_line_x(&ElementTree::read(window));
    assert!(
        line_x < page_x && !near(line_x, page_x),
        "{at}: the pill line at {line_x} is not scrolled left of the page margin at {page_x}"
    );
}

#[test]
fn a_pill_move_within_one_series_slides_the_pill_line() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let (mut app, window, models) = browse_pokemon_on_its_last_season(&library, tv_1080);
    assert_eq!(app.selected_name(), POKEMON);
    press(&mut app, &[Action::Confirm, Action::Up]);
    settle(&window, &app, &models);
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
fn each_pill_cause_shows_the_new_season_at_once() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let mut videos = library.videos.clone();
    videos.extend(horizons(&library));
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.set_progress(horizons_seed(&videos).store);
        app.finish_scan(videos.clone());
        select_series(app, POKEMON_HORIZONS);
    });
    assert_eq!(app.selected_name(), POKEMON_HORIZONS);
    press(&mut app, &[Action::Confirm]);
    tap_the_selected_pill(&mut app);
    settle(&window, &app, &models);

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

/// Asserts that the grid area of `window` starts half a tile gap above the top card row and ends
/// at the top of the error banner, which shows exactly when `banner` is true, else of the hint
/// row; `at` names the render.
fn assert_grid_area_spans_the_top_row_to_the_hint_bar_or_banner(
    window: &AppWindow,
    at: &str,
    banner: bool,
) {
    let tree = ElementTree::read(window);
    let area = grid_area(&tree).rect;
    let top_card = tree
        .named("::episode-card")
        .next()
        .unwrap_or_else(|| panic!("{at}: no card shows"));
    let headroom = window.global::<Theme>().get_tile_gap() / 2.0;
    let error_banner = tree.named("::error-banner").find(|node| node.visible);
    assert_eq!(
        error_banner.is_some(),
        banner,
        "{at}: the error banner shows only after a failure"
    );
    let hint_row = tree
        .named("::hint-row")
        .next()
        .unwrap_or_else(|| panic!("{at}: no hint row shows"));
    let bottom = error_banner.unwrap_or(hint_row).rect.y;

    assert!(
        near(area.y, top_card.rect.y - headroom),
        "{at}: the grid area starts at {}, not half a tile gap ({headroom}) above the top row at \
         {}",
        area.y,
        top_card.rect.y
    );
    assert!(
        near(area.y + area.height, bottom),
        "{at}: the grid area ends at {}, not at the top of the banner or hint row at {bottom}",
        area.y + area.height
    );
}

#[test]
fn the_grid_area_spans_the_top_row_to_the_hint_bar_or_banner() {
    let library = screens::test_library();
    for profile in PROFILES {
        for (state, banner) in [
            (State::SeriesPage, false),
            (State::LongSeason, false),
            (State::Failed, true),
        ] {
            let at = format!("the {} state at {}", state.name(), profile.name);
            let (window, _) = screens::draw(state, &library, profile);
            assert_grid_area_spans_the_top_row_to_the_hint_bar_or_banner(&window, &at, banner);
        }
    }
}

/// `count` as a float, for a count too small to lose any of its precision.
fn as_float(count: impl TryInto<u16>) -> f32 {
    f32::from(count.try_into().unwrap_or(u16::MAX))
}

/// The whole card rows that fit in `window`'s grid area from the top of its first card row, and
/// that top.
fn whole_card_rows_that_fit(window: &AppWindow, tree: &ElementTree) -> (f32, f32) {
    let area = grid_area(tree).rect;
    let theme = window.global::<Theme>();
    let top = area.y + theme.get_tile_gap() / 2.0;
    let pitch = theme.get_card_height() + theme.get_tile_gap();
    let rows = (area.y + area.height - top + theme.get_tile_gap()) / pitch;
    (rows.floor(), top)
}

#[test]
fn the_grid_rows_are_the_whole_card_rows_below_the_grid_top_with_and_without_pills() {
    let library = screens::test_library();
    let with_pills = videos_with_a_second_season_of_one_piece(&library);
    for profile in PROFILES {
        for banner in [false, true] {
            let mut tops = Vec::new();
            let mut counts = Vec::new();
            for (pills, videos) in [(false, &library.videos), (true, &with_pills)] {
                let mut app = App::new(&library.folder, Some(library.home.path()));
                let window = screens::browse(&mut app, profile, |app| {
                    app.finish_scan(videos.clone());
                    select_series(app, ONE_PIECE);
                    press(app, &[Action::Confirm]);
                    if banner {
                        press(app, &[Action::Confirm]);
                        let _ = app.playback_failed("loading failed");
                    }
                });
                let at = format!(
                    "{ONE_PIECE}'s page, pills {pills}, banner {banner}, at {}",
                    profile.name
                );
                let tree = ElementTree::read(&window);
                let (fitting, top) = whole_card_rows_that_fit(&window, &tree);
                let mut drawn_tops: Vec<f32> = tree
                    .named("::episode-card")
                    .filter(|node| node.visible)
                    .map(|node| node.rect.y)
                    .collect();
                drawn_tops.dedup_by(|a, b| near(*a, *b));

                assert!(fitting >= 1.0, "{at}: no whole card row fits");
                assert_eq!(as_float(window.get_grid_rows()), fitting, "{at}");
                assert_eq!(as_float(drawn_tops.len()), fitting, "{at}: the rows drawn");
                let theme = window.global::<Theme>();
                tops.push((top, theme.get_pill_height() + theme.get_tile_gap()));
                counts.push(fitting);
            }
            let [(without, _), (with, pill_line)] = tops[..] else {
                unreachable!("one top for each of the two series");
            };
            assert!(
                near(with - without, pill_line),
                "at {}, the pill line pushes the grid down by {} and not by {pill_line}",
                profile.name,
                with - without
            );
            assert!(
                counts[1] <= counts[0],
                "at {}, the pill line leaves room for more card rows, {counts:?}",
                profile.name
            );
        }
    }
}

#[test]
fn a_return_from_playback_shows_the_next_season_at_once() {
    let root = Path::new("/media");
    let tv_1080 = profile("tv-1080").unwrap();
    let mut app = App::new(root, None);
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.finish_scan(series_videos(root, root, "Series", &[16, 2]));
        press(app, &[Action::Confirm]);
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

/// `library`'s videos and a second season of one episode for `ONE_PIECE`, whose first season is
/// longer than its grid shows, so that its page has two pills.
fn videos_with_a_second_season_of_one_piece(library: &TestLibrary) -> Vec<Video> {
    let mut videos = library.videos.clone();
    videos.extend(series_videos(
        &library.folder,
        &library.anime,
        ONE_PIECE,
        &[0, 1],
    ));
    videos
}

#[test]
fn the_videos_added_to_the_test_library_lie_in_its_anime_folder() {
    let library = screens::test_library_with_a_shelf();

    let horizons = horizons(&library);
    let with_one_piece = videos_with_a_second_season_of_one_piece(&library);
    let added_one_piece = &with_one_piece[library.videos.len()..];

    assert!(!horizons.is_empty());
    assert_eq!(added_one_piece.len(), 1);
    for video in horizons.iter().chain(added_one_piece) {
        screens::assert_in_the_shelf(&library, video);
    }
}

#[test]
fn a_season_change_stops_a_slide_to_another_row() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let videos = videos_with_a_second_season_of_one_piece(&library);
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.finish_scan(videos);
        select_series(app, ONE_PIECE);
        press(app, &[Action::Confirm]);
    });
    let at = format!("a tap on the second pill during a slide down {ONE_PIECE}'s grid at tv-1080");
    drag_grid_partway(&window, &mut app, &models, DRAGGED_ROWS, &at);
    let slide_row = app.first_row();

    assert_shows_at_once(&window, &mut app, &models, &at, |app| {
        press(app, &[Action::TapSeason(1)])
    });
    assert_eq!(app.selected_season(), Some(1), "{at}");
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
    let videos = videos_with_a_second_season_of_one_piece(&library);
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, tv_1080, |app| {
        app.finish_scan(videos);
        select_series(app, ONE_PIECE);
        press(app, &[Action::Confirm]);
    });
    press(&mut app, &[Action::ScrollGrid(DRAGGED_ROWS)]);
    settle(&window, &app, &models);
    let at = format!("a tap on the second pill during a slide up {ONE_PIECE}'s grid at tv-1080");
    drag_grid_partway(&window, &mut app, &models, -DRAGGED_ROWS, &at);
    let slide_row = app.first_row();

    assert_shows_at_once(&window, &mut app, &models, &at, |app| {
        press(app, &[Action::TapSeason(1)])
    });
    assert_eq!(app.selected_season(), Some(1), "{at}");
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
        press(app, &[Action::Confirm]);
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
