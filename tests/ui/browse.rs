//! The browse screen of `specs/005-browse-screen.md`, drawn from the test library.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use shuriken::app::browse::{QuitChoice, Zone};
use shuriken::app::{Action, App};
use shuriken::library::Video;
use shuriken::ui::{AppWindow, Theme};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize};
use xtask::profiles::{PROFILES, Profile, profile};

use crate::harness;
use crate::layout::{
    Check, FocusGrowth, REFERENCE_HEIGHT, TOLERANCE, assert_layout, check_layout, contains, near,
    scaled_about_centre,
};
use crate::playback::{centre, same_point};
use crate::progress::Seed;
use crate::reference::assert_matches_reference;
use crate::rows::{home_tiles, rows_area};
use crate::screens::{self, State};
use crate::tree::{ElementTree, Node};

/// How far the focused item's shadow reaches on `window`, from its `Theme`, and the area that may
/// cut it: the rows area while the focus is on the home screen, the grid area on the series page
/// (`specs/026-home-screen.md`, Fit rules, and `specs/015-steady-grid.md`, UI tests).
fn focus_growth(window: &AppWindow, app: &App) -> FocusGrowth {
    let theme = window.global::<Theme>();
    let shadow_cut_by = match app.zone() {
        Some(Zone::Series) => "::rows-area",
        _ => "::grid-area",
    };
    FocusGrowth {
        blur: theme.get_focus_shadow_blur(),
        y: theme.get_focus_shadow_y(),
        shadow_cut_by: Some(shadow_cut_by),
    }
}

/// Elements that scrolling may cut: a home row at the bottom edge of the rows area, with its
/// heading, message and tiles, and pills at the ends of the pill line
/// (`specs/026-home-screen.md`, Fit rules, and `specs/005-browse-screen.md`, Fit rules).
const CUT_BY_SCROLLING: [&str; 5] = [
    "::home-row",
    "::home-tile",
    "::row-heading",
    "::row-message",
    "::season-pill",
];

/// The texts that `app`, drawn as `tree`, hands the browse screen that must fit whole
/// (`specs/005-browse-screen.md`, Fit rules): the hint glyphs and labels, the grid position,
/// ` · <n> series` and the wordmark; and the `meta` of every tile that lies whole inside the rows
/// area (`specs/026-home-screen.md`, Fit rules, and `specs/007-watch-progress.md`, Fit rules).
fn must_fit_of(app: &App, tree: &ElementTree) -> Vec<String> {
    app.hints()
        .iter()
        .flat_map(|hint| [hint.glyph, hint.label])
        .map(String::from)
        .chain(app.position())
        .chain(app.header_count())
        .chain(["Shuriken".into()])
        .chain(tile_metas_in_the_rows_area(app, tree))
        .collect()
}

/// The `meta` of each tile of the home rows that lies whole inside the rows area. The area may
/// cut a tile at its bottom edge, and draws none of a row wholly below it, or of any row while a
/// series page shows, so those tiles' metas may be missing.
fn tile_metas_in_the_rows_area(app: &App, tree: &ElementTree) -> Vec<String> {
    let drawn = home_tiles(tree);
    let tiles: Vec<_> = app
        .home()
        .rows
        .into_iter()
        .flat_map(|row| row.tiles)
        .collect();
    assert_eq!(
        drawn.len(),
        tiles.len(),
        "the window draws one home tile for each tile of the core"
    );
    if tiles.is_empty() {
        return Vec::new();
    }
    let area = rows_area(tree).rect;
    drawn
        .into_iter()
        .zip(tiles)
        .filter(|(drawn, _)| drawn.visible && contains(area, drawn.rect))
        .map(|(_, tile)| tile.meta)
        .filter(|meta| !meta.is_empty())
        .collect()
}

/// What the fit rules of the home screen find wrong in `tree`, where the core focuses
/// `focused_tiles` tiles (`specs/026-home-screen.md`, Fit rules): a focused tile that, grown by
/// `focus_scale` alone, does not lie whole inside the rows area, and a check or a bar that does
/// not lie whole inside its tile.
fn home_tile_failures(tree: &ElementTree, focus_scale: f32, focused_tiles: usize) -> Vec<String> {
    let mut failures = Vec::new();
    let grown: Vec<_> = tree
        .named("::home-tile")
        .filter(|tile| tile.visible && tile.scale > 1.0)
        .collect();
    if grown.len() != focused_tiles {
        failures.push(format!(
            "the window grows {} home tiles, the core focuses {focused_tiles}",
            grown.len()
        ));
    }
    if !grown.is_empty() {
        let area = rows_area(tree).rect;
        for tile in grown {
            let focused = scaled_about_centre(tile.rect, focus_scale);
            if !contains(area, focused) {
                failures.push(format!(
                    "the focused tile, grown to {focused:?}, leaves the rows area at {area:?}"
                ));
            }
        }
    }
    for part in ["::tile-check", "::tile-bar"] {
        for node in tree.named(part).filter(|node| node.visible) {
            let tile = tree
                .ancestors(node)
                .find(|ancestor| ancestor.name.ends_with("::home-tile"));
            match tile {
                Some(tile) if contains(tile.rect, node.rect) => {}
                Some(tile) => failures.push(format!(
                    "the {part} at {:?} leaves its tile at {:?}",
                    node.rect, tile.rect
                )),
                None => failures.push(format!("the {part} at {:?} lies in no tile", node.rect)),
            }
        }
    }
    failures
}

/// The drawn texts of `tree` that must fit whole: the names of the pills shown, as a pill cut by
/// scrolling is hidden, and the overlines of the cards shown.
fn must_fit_as_drawn(tree: &ElementTree) -> Vec<String> {
    tree.nodes
        .iter()
        .filter(|node| node.visible)
        .filter(|node| node.name == "Pill::label" || node.name.ends_with("::overline"))
        .filter_map(|node| node.text.clone())
        .filter(|text| !text.is_empty())
        .collect()
}

/// Runs every layout check on `window`, which `app` drew at `profile`, with the fit rules of
/// `specs/005-browse-screen.md`, `specs/026-home-screen.md` and `also_must_fit`, and compares the
/// render with the recorded pixel hash of `name`.
pub(crate) fn check_drawn(
    name: &str,
    window: &AppWindow,
    app: &App,
    profile: &Profile,
    also_must_fit: &[String],
) {
    let image = harness::snapshot(window);
    assert_fits(name, window, app, profile, also_must_fit);
    assert_matches_reference(&image, profile, name);
}

/// Runs the layout checks and the fit rules of `check_drawn` on `window`, which `app` drew at
/// `profile` as the screen `name`.
fn assert_fits(
    name: &str,
    window: &AppWindow,
    app: &App,
    profile: &Profile,
    also_must_fit: &[String],
) {
    harness::assert_no_size_limits(window, profile, name);
    let tree = ElementTree::read(window);

    let drawn = must_fit_as_drawn(&tree);
    let page_open = matches!(app.zone(), Some(Zone::Seasons | Zone::Grid));
    let shown_pill = app
        .pills()
        .into_iter()
        .find(|pill| pill.selected && page_open);
    if let Some(pill) = shown_pill {
        assert!(
            drawn.contains(&pill.name),
            "the {name} state at {} shows no selected pill {:?}: {drawn:?}",
            profile.name,
            pill.name
        );
    }
    let focused_tiles = app
        .home()
        .rows
        .iter()
        .flat_map(|row| &row.tiles)
        .filter(|tile| tile.focused)
        .count();
    let focus_scale = window.global::<Theme>().get_focus_scale();
    let failures = home_tile_failures(&tree, focus_scale, focused_tiles);
    assert!(
        failures.is_empty(),
        "the {name} screen at {} breaks the fit rules of the home screen:\n  {}",
        profile.name,
        failures.join("\n  ")
    );
    let texts: Vec<_> = must_fit_of(app, &tree)
        .into_iter()
        .chain(drawn)
        .chain(also_must_fit.iter().cloned())
        .collect();
    let must_fit: Vec<_> = texts.iter().map(String::as_str).collect();
    assert_layout(
        &tree,
        profile,
        name,
        &must_fit,
        &CUT_BY_SCROLLING,
        focus_growth(window, app),
    );
}

/// Draws `state` at every profile, runs every layout check with the fit rules of
/// `specs/005-browse-screen.md` and `specs/026-home-screen.md`, and compares the render with its
/// recorded pixel hash (`specs/005-browse-screen.md`, UT-1, and `specs/026-home-screen.md`,
/// UT-38).
fn check_state(state: State) {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = screens::draw(state, &library, profile);
        check_drawn(state.name(), &window, &app, profile, &[]);
    }
}

#[test]
fn ut1_seasons() {
    check_state(State::Seasons);
}

#[test]
fn ut1_many_seasons() {
    check_state(State::ManySeasons);
}

#[test]
fn ut1_long_season() {
    check_state(State::LongSeason);
}

#[test]
fn ut1_scanning() {
    check_state(State::Scanning);
}

#[test]
fn ut1_empty() {
    check_state(State::Empty);
}

#[test]
fn ut38_home() {
    check_state(State::Home);
}

#[test]
fn ut38_home_films() {
    check_state(State::HomeFilms);
}

#[test]
fn ut38_home_end() {
    check_state(State::HomeEnd);
}

#[test]
fn ut38_home_empty_shelves() {
    check_state(State::HomeEmptyShelves);
}

#[test]
fn ut38_home_empty_shelves_gives_each_empty_row_its_message() {
    let library = screens::test_library();
    let (_, app) = screens::draw(
        State::HomeEmptyShelves,
        &library,
        profile("tv-1080").unwrap(),
    );

    let rows: Vec<_> = app
        .home()
        .rows
        .into_iter()
        .map(|row| (row.heading, row.message))
        .collect();

    assert_eq!(
        rows,
        [
            ("TV Shows".to_owned(), String::new()),
            (
                "Cartoons".to_owned(),
                "No videos were found in ~/Videos/Cartoons".to_owned()
            ),
            (
                "SD Card".to_owned(),
                "/nonexistent/SD Card: No such file or directory (os error 2)".to_owned()
            ),
        ]
    );
}

#[test]
fn ut38_one_shelf() {
    check_state(State::OneShelf);
}

#[test]
fn ut38_one_shelf_line_2() {
    check_state(State::OneShelfLine2);
}

#[test]
fn ut38_series_page() {
    check_state(State::SeriesPage);
}

#[test]
fn ut38_failed() {
    check_state(State::Failed);
}

#[test]
fn ut38_failed_shows_a_whole_card_row_above_the_error_banner() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, _) = screens::draw(State::Failed, &library, profile);
        let tree = ElementTree::read(&window);
        let at = format!("the failed state at {}", profile.name);

        let banner = tree
            .named("::error-banner")
            .find(|node| node.visible)
            .unwrap_or_else(|| panic!("{at} shows no error banner"));
        let cards: Vec<_> = tree
            .named("::episode-card")
            .filter(|node| node.visible)
            .collect();
        assert!(!cards.is_empty(), "{at} shows no card row above the banner");
        for card in cards {
            assert!(
                card.rect.y + card.rect.height <= banner.rect.y + TOLERANCE,
                "{at}: the card at {:?} reaches the error banner at {:?}",
                card.rect,
                banner.rect
            );
        }
    }
}

/// The texts of the quit dialog that must fit whole (`specs/012-natural-controls.md`, Fit rules).
fn quit_dialog_texts() -> Vec<String> {
    ["Quit Shuriken?", "Cancel", "Quit"]
        .map(String::from)
        .into()
}

/// Draws `state`, which shows the quit dialog, at every profile, runs every layout check with the
/// fit rules of `specs/005-browse-screen.md` and `specs/012-natural-controls.md`, and compares the
/// render with its recorded pixel hash (UT-15).
fn check_quit_state(state: State) {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = screens::draw(state, &library, profile);
        check_drawn(state.name(), &window, &app, profile, &quit_dialog_texts());
    }
}

#[test]
fn ut15_quit_empty() {
    check_quit_state(State::QuitEmpty);
}

#[test]
fn ut38_quit() {
    check_quit_state(State::Quit);
}

#[test]
fn the_rows_area_may_cut_the_shadow_of_the_focused_home_tile_but_the_grid_area_may_not() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let (window, home) = screens::draw(State::Home, &library, tv_1080);
    let (_, page) = screens::draw(State::SeriesPage, &library, tv_1080);
    let mut tree = ElementTree::read(&window);
    let focused = tree
        .named("::home-tile")
        .find(|tile| tile.visible && tile.scale > 1.0)
        .expect("the home screen draws its focused tile");
    let focused_name = focused.name.clone();
    let scaled = scaled_about_centre(focused.rect, focused.scale);
    let area = tree
        .nodes
        .iter_mut()
        .find(|node| node.name.ends_with("::rows-area") && node.clips)
        .expect("the window holds the rows area");
    area.rect.y = scaled.y;
    let cut_tiles = |app: &App| -> Vec<_> {
        check_layout(&tree, &[], &CUT_BY_SCROLLING, focus_growth(&window, app))
            .into_iter()
            .filter(|violation| violation.check == Check::Clipped)
            .filter(|violation| violation.elements.first() == Some(&focused_name))
            .collect()
    };

    assert_eq!(cut_tiles(&home), []);
    assert_eq!(cut_tiles(&page).len(), 1);
}

#[test]
fn a_focused_home_tile_must_lie_whole_inside_the_rows_area_grown_by_the_focus_scale_alone() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let (window, _) = screens::draw(State::Home, &library, tv_1080);
    let focus_scale = window.global::<Theme>().get_focus_scale();
    let tree = ElementTree::read(&window);
    let tile = tree
        .named("::home-tile")
        .find(|tile| tile.visible && tile.scale > 1.0)
        .expect("the home screen draws its focused tile")
        .rect;
    let mut cramped = tree.clone();
    let area = cramped
        .nodes
        .iter_mut()
        .find(|node| node.name.ends_with("::rows-area") && node.clips)
        .expect("the window holds the rows area");
    area.rect = tile;

    let whole = home_tile_failures(&tree, focus_scale, 1);
    assert!(whole.is_empty(), "{whole:?}");
    let failures = home_tile_failures(&cramped, focus_scale, 1);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("leaves the rows area"), "{failures:?}");
}

#[test]
#[should_panic(expected = "breaks the fit rules of the home screen")]
fn a_window_too_short_for_the_focused_tile_fails_the_fit_rules_of_the_home_screen() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let (window, app) = screens::draw(State::Home, &library, tv_1080);
    window
        .window()
        .set_size(PhysicalSize::new(tv_1080.width, tv_1080.height / 4));
    harness::finish_animations();

    assert_fits("short window", &window, &app, tv_1080, &[]);
}

#[test]
fn the_window_must_grow_as_many_home_tiles_as_the_core_focuses() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let (window, app) = screens::draw(State::Home, &library, tv_1080);
    let focus_scale = window.global::<Theme>().get_focus_scale();
    let tree = ElementTree::read(&window);

    let failures = home_tile_failures(&tree, focus_scale, 0);

    assert_eq!(app.zone(), Some(Zone::Series));
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(
        failures[0].contains("grows 1 home tiles, the core focuses 0"),
        "{failures:?}"
    );
}

/// The home screen at `profile` with the `Films` row focused, at the top of the rows area, and
/// Perfect Blue watched, so that its film tile draws a check and a full bar.
fn films_with_a_watched_film(
    library: &screens::TestLibrary,
    profile: &Profile,
) -> (AppWindow, App) {
    let store = Seed::new(&library.videos).watched("Perfect Blue").store;
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = screens::browse(&mut app, profile, |app| {
        app.set_progress(store);
        app.finish_scan(library.videos.clone());
        screens::press(app, &[Action::Down]);
    });
    (window, app)
}

#[test]
fn a_watched_film_tile_draws_its_check_and_bar_whole_inside_its_tile_at_every_profile() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = films_with_a_watched_film(&library, profile);
        let tree = ElementTree::read(&window);
        let at = profile.name;

        assert_eq!(visible_count(&tree, "::tile-check"), 1, "{at}: the checks");
        assert_eq!(visible_count(&tree, "::tile-bar"), 1, "{at}: the bars");
        assert_fits("home-watched-film", &window, &app, profile, &[]);
    }
}

#[test]
fn a_check_or_a_bar_that_leaves_its_tile_breaks_the_fit_rules_of_the_home_screen() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let (window, _) = films_with_a_watched_film(&library, tv_1080);
    let focus_scale = window.global::<Theme>().get_focus_scale();
    let tree = ElementTree::read(&window);
    let window_width = tree.nodes[0].rect.width;

    for part in ["::tile-check", "::tile-bar"] {
        let mut broken = tree.clone();
        let node = broken
            .nodes
            .iter_mut()
            .find(|node| node.visible && node.name.ends_with(part))
            .unwrap_or_else(|| panic!("the home screen draws a {part}"));
        node.rect.x += window_width;

        let failures = home_tile_failures(&broken, focus_scale, 1);

        assert_eq!(failures.len(), 1, "{part}: {failures:?}");
        assert!(failures[0].contains(part), "{part}: {failures:?}");
    }
}

#[test]
fn the_metas_of_the_tiles_that_lie_whole_inside_the_rows_area_must_fit_whole() {
    let library = screens::test_library();
    for (profile_name, films_fit) in [("deck-lcd", true), ("tv-1080", false)] {
        let profile = profile(profile_name).unwrap();
        let (window, app) = screens::draw(State::Home, &library, profile);
        let tree = ElementTree::read(&window);
        let rows = app.home().rows;
        let metas_of = |row: usize| rows[row].tiles.iter().map(|tile| tile.meta.as_str());
        let above: Vec<_> = metas_of(0).chain(metas_of(1)).collect();
        let below: Vec<_> = metas_of(2).filter(|meta| !above.contains(meta)).collect();

        let must_fit = must_fit_of(&app, &tree);

        let holds = |meta: &str| must_fit.iter().any(|text| text == meta);
        assert_eq!(rows.len(), 3);
        assert!(rows[1].tiles.iter().all(|tile| tile.film));
        assert!(!below.is_empty(), "the last row tells its tiles apart");
        for meta in metas_of(0) {
            assert!(holds(meta), "{profile_name}: the focused row's {meta:?}");
        }
        for meta in metas_of(1) {
            assert_eq!(
                holds(meta),
                films_fit,
                "{profile_name}: the film year {meta:?}"
            );
        }
        for meta in below {
            assert!(!holds(meta), "{profile_name}: {meta:?} below the rows area");
        }
    }
}

#[test]
fn no_tile_meta_must_fit_while_a_series_page_covers_the_rows() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let (window, app) = screens::draw(State::SeriesPage, &library, tv_1080);
    let tree = ElementTree::read(&window);
    let rows = app.home().rows;

    let must_fit = must_fit_of(&app, &tree);

    for tile in rows.iter().flat_map(|row| &row.tiles) {
        assert!(
            !must_fit.contains(&tile.meta),
            "the meta {:?} of a tile that no row draws",
            tile.meta
        );
    }
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "debt: a named helper that turns a profile's u32 pixels into f32 and says how it rounds"
)]
fn theme_scale_is_the_logical_window_height_over_800_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (window, _) = screens::draw(State::Scanning, &library, profile);

        let logical_height = profile.height as f32 / profile.scale();
        let scale = window.global::<Theme>().get_scale();
        assert!(
            (scale - logical_height / REFERENCE_HEIGHT).abs() < 1e-4,
            "Theme.scale is {scale} at {}, not {logical_height} / 800",
            profile.name
        );
    }
}

/// The test library scanned and drawn at `profile`: the home screen as a scan leaves it.
pub(crate) fn home_screen(library: &screens::TestLibrary, profile: &Profile) -> (AppWindow, App) {
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = screens::browse(&mut app, profile, |app| {
        app.finish_scan(library.videos.clone());
    });
    (window, app)
}

/// Where the rows area starts in `tree`: `section-gap` below the header.
pub(crate) fn rows_area_top(window: &AppWindow, tree: &ElementTree) -> f32 {
    let header = tree
        .named("::header")
        .next()
        .expect("the window holds the header");
    header.rect.y + header.rect.height + window.global::<Theme>().get_section_gap()
}

/// The height of a home tile of `tree`, the last one so that it is not the focused one.
fn home_tile_height(tree: &ElementTree) -> f32 {
    tree.named("::home-tile")
        .last()
        .expect("the window holds a home tile")
        .rect
        .height
}

/// The height of the one line that the visible text `text` of `tree` takes.
fn text_line_height(tree: &ElementTree, text: &str) -> f32 {
    tree.nodes
        .iter()
        .find(|node| node.visible && node.text.as_deref() == Some(text))
        .and_then(|node| node.natural_size)
        .unwrap_or_else(|| panic!("the window draws {text:?} with a natural size"))
        .height
}

#[test]
fn the_window_measures_the_lengths_of_the_home_screen_by_what_it_draws_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (window, app) = home_screen(&library, profile);
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let metrics = window.get_browse_layout().home;
        let at = profile.name;

        let hint_row = tree
            .named("::hint-row")
            .next()
            .expect("the window holds the hint row");
        let area = hint_row.rect.y - rows_area_top(&window, &tree);
        assert!(
            near(metrics.area, area),
            "{at}: area {metrics:?}, drawn {area}"
        );
        let tile = home_tile_height(&tree);
        assert!(
            near(metrics.tile, tile),
            "{at}: tile {metrics:?}, drawn {tile}"
        );
        assert!(
            near(metrics.row_gap, theme.get_section_gap()),
            "{at}: {metrics:?}"
        );
        assert!(
            near(metrics.line_gap, theme.get_tile_gap()),
            "{at}: {metrics:?}"
        );
        let heading = metrics.heading - theme.get_shelf_heading_gap();
        let control_line = text_line_height(&tree, "Shuriken");
        assert!(
            near(heading, control_line),
            "{at}: a heading of {heading} before its gap, a control line of {control_line}"
        );
        let count = app.header_count().expect("the header counts the series");
        let caption_line = text_line_height(&tree, &count);
        assert!(
            near(metrics.message, caption_line),
            "{at}: a message of {}, a caption line of {caption_line}",
            metrics.message
        );
    }
}

#[test]
fn the_rows_area_ends_above_the_error_banner_while_it_shows_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (window, _) = screens::draw(State::Failed, &library, profile);
        let tree = ElementTree::read(&window);
        let banner = tree
            .named("::error-banner")
            .find(|node| node.visible)
            .expect("the failed state shows the error banner");

        let area = banner.rect.y - rows_area_top(&window, &tree);

        let measured = window.get_browse_layout().home.area;
        assert!(
            near(measured, area),
            "{}: area {measured}, drawn {area}",
            profile.name
        );
    }
}

#[test]
fn home_places_its_second_row_below_the_first_by_the_measured_lengths_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (window, app) = home_screen(&library, profile);
        let metrics = window.get_browse_layout().home;

        let top = app.home().rows[1].top;

        assert!(top > 0.0, "{}: the second row lies at {top}", profile.name);
        let expected = metrics.heading + metrics.tile + metrics.row_gap;
        assert!(
            near(top, expected),
            "{}: the second row lies at {top}, not {expected}",
            profile.name
        );
    }
}

#[test]
fn the_window_holds_the_rows_and_the_scroll_of_the_home_screen_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let mut app = App::new(&library.folder, Some(library.home.path()));
        let window = screens::browse(&mut app, profile, |app| {
            app.finish_scan(library.videos.clone());
            screens::press(app, &[Action::Down]);
        });

        let home = app.home();

        let shown = window.get_rows();
        assert_eq!(shown.row_count(), home.rows.len(), "{}", profile.name);
        assert!(home.rows.len() > 1, "{}", profile.name);
        assert!(home.scroll > 0.0, "{}: the page scrolls", profile.name);
        assert!(
            near(window.get_home_scroll(), home.scroll),
            "{}: the window scrolls {}, the core {}",
            profile.name,
            window.get_home_scroll(),
            home.scroll
        );
        for (index, row) in home.rows.iter().enumerate() {
            let data = shown.row_data(index).expect("the window holds the row");
            let names: Vec<String> = data
                .tiles
                .iter()
                .map(|tile| tile.name.to_string())
                .collect();
            let expected: Vec<String> = row.tiles.iter().map(|tile| tile.name.clone()).collect();
            let at = format!("{}: row {index}", profile.name);
            assert_eq!(data.heading, row.heading.as_str(), "{at}");
            assert_eq!(names, expected, "{at}");
            assert!(!names.is_empty(), "{at}");
            assert_eq!(usize::try_from(data.first).ok(), Some(row.first), "{at}");
            assert!(near(data.top, row.top), "{at}");
            assert_eq!(data.wraps, row.wraps, "{at}");
        }
    }
}

#[test]
fn a_long_media_folder_is_cut_short_and_the_series_count_shows_whole() {
    let tv_1080 = profile("tv-1080").unwrap();
    let folder =
        Path::new("/media").join(["A folder name far too long for the header"; 6].join(" "));
    let video = Video::new(
        &folder,
        folder.join("Series/Season 1/Episode 01.mkv"),
        1_400_000_000,
    );
    let mut app = App::new(&folder, None);
    let window = screens::browse(&mut app, tv_1080, |app| app.finish_scan(vec![video]));
    let tree = ElementTree::read(&window);

    let count = app
        .header_count()
        .expect("the header counts the series after a scan");
    assert_eq!(count, " · 1 series");
    assert_layout(
        &tree,
        tv_1080,
        "long folder",
        &["Shuriken", &count],
        &[],
        focus_growth(&window, &app),
    );
    let folder_text = app.header_folder();
    let folder_node = tree
        .nodes
        .iter()
        .find(|node| node.visible && node.text.as_deref() == Some(folder_text.as_str()))
        .expect("a visible element holds the media folder");
    let natural = folder_node
        .natural_size
        .expect("the media folder has a natural size");
    assert!(
        natural.width > folder_node.rect.width,
        "the media folder is drawn whole: {folder_node:?}"
    );
}

#[test]
fn ut2_no_browse_text_splits_a_word() {
    let library = screens::test_library();
    for profile_name in ["deck-lcd", "tv-1080"] {
        let profile = profile(profile_name).unwrap();
        for state in [State::Home, State::HomeEnd] {
            let (window, app) = screens::draw(state, &library, profile);
            let tree = ElementTree::read(&window);

            let split: Vec<_> = check_layout(&tree, &[], &[], focus_growth(&window, &app))
                .into_iter()
                .filter(|violation| violation.check == Check::SplitWord)
                .collect();
            assert!(
                split.is_empty(),
                "the {} state at {profile_name} splits words: {split:#?}",
                state.name()
            );
        }
    }
}

/// The first visible node of `tree` that holds `text`, leaving out the series page's `::name`,
/// which holds the series' name on one line.
fn shown_in_a_tile_or_card<'a>(tree: &'a ElementTree, text: &str) -> &'a Node {
    tree.nodes
        .iter()
        .find(|node| {
            node.visible && !node.name.ends_with("::name") && node.text.as_deref() == Some(text)
        })
        .unwrap_or_else(|| panic!("no visible tile or card holds {text:?}"))
}

#[test]
fn a_tile_name_wraps_to_three_lines_and_a_card_title_to_two_while_their_words_fit() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let series = "A series name of short words that fills more than three lines of its tile";
    let title = "A title of short words that fills more than two lines of its episode card";
    let word = "Electroencephalographs";
    let videos = [title, word]
        .map(|file_name| library.anime_video(&format!("{series}/{file_name}.mkv"), 1_400_000_000));
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = screens::browse(&mut app, tv_1080, |app| {
        app.finish_scan([library.videos.clone(), videos.into()].concat());
        screens::select_series(app, series);
    });
    let row = ElementTree::read(&window);
    let window = screens::browse(&mut app, tv_1080, |app| {
        screens::press(app, &[Action::Confirm]);
    });
    let page = ElementTree::read(&window);

    let name = shown_in_a_tile_or_card(&row, series);
    let (title, word) = (
        shown_in_a_tile_or_card(&page, title),
        shown_in_a_tile_or_card(&page, word),
    );
    let longest_word = word.longest_word.expect("a text has a longest word");
    let card_width = page.nodes[word.parent.expect("a card title has a parent")]
        .rect
        .width;
    assert!(
        longest_word > word.rect.width && longest_word < card_width,
        "the word does not fall between a card's line and the card: {word:?}"
    );
    assert!(name.wraps, "the tile name does not wrap: {name:?}");
    assert!(title.wraps, "the card title does not wrap: {title:?}");
    assert!(!word.wraps, "the one-word card title wraps: {word:?}");
    let lines = |node: &Node| (node.rect.height / word.rect.height).round();
    assert_eq!(lines(name), 3.0, "the tile name: {name:?}");
    assert_eq!(lines(title), 2.0, "the card title: {title:?}");
}

/// The number of visible items named `suffix` in `tree`.
fn visible_count(tree: &ElementTree, suffix: &str) -> usize {
    tree.named(suffix).filter(|node| node.visible).count()
}

#[test]
fn the_home_rows_and_the_series_page_never_show_together() {
    let library = screens::test_library();
    let page_parts = ["::name", "::series-meta", "::season-pill", "::episode-card"];
    for profile in PROFILES {
        for (state, page_shows) in [
            (State::Home, false),
            (State::Seasons, true),
            (State::SeriesPage, true),
        ] {
            let (window, _) = screens::draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let at = format!("the {} state at {}", state.name(), profile.name);

            assert_eq!(
                visible_count(&tree, "::home-tile") > 0,
                !page_shows,
                "{at}: the home rows"
            );
            for part in page_parts {
                assert_eq!(visible_count(&tree, part) > 0, page_shows, "{at}: {part}");
            }
        }
    }
}

#[test]
fn the_series_page_lays_out_alike_whichever_zone_has_focus() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (pills_window, _) = screens::draw(State::Seasons, &library, profile);
        let (grid_window, _) = screens::draw(State::SeriesPage, &library, profile);
        let (pills, grid) = (
            ElementTree::read(&pills_window),
            ElementTree::read(&grid_window),
        );
        let rect_of = |tree: &ElementTree, suffix: &str| {
            tree.named(suffix)
                .find(|node| node.visible)
                .unwrap_or_else(|| panic!("{} shows no {suffix}", profile.name))
                .rect
        };

        for suffix in ["::name", "::series-meta", "::pill-line", "::grid-area"] {
            assert_eq!(
                rect_of(&pills, suffix),
                rect_of(&grid, suffix),
                "{suffix} at {}",
                profile.name
            );
        }
        let (name, meta, pill_line, grid_area) = (
            rect_of(&grid, "::name"),
            rect_of(&grid, "::series-meta"),
            rect_of(&grid, "::pill-line"),
            rect_of(&grid, "::grid-area"),
        );
        assert!(
            near(name.y + name.height, meta.y) && meta.y + meta.height <= pill_line.y + TOLERANCE,
            "the pill line at {} lies on a line of its own below the name and the meta",
            profile.name
        );
        assert!(
            pill_line.y + pill_line.height <= grid_area.y + TOLERANCE,
            "the grid area at {} starts below the pill line",
            profile.name
        );
    }
}

#[test]
fn the_pill_line_cuts_its_sliding_pills_only_while_no_pill_has_focus() {
    let library = screens::test_library();
    for profile in PROFILES {
        for (state, cuts) in [(State::SeriesPage, true), (State::Seasons, false)] {
            let (window, _) = screens::draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let pill_line = tree
                .named("::pill-line")
                .next()
                .unwrap_or_else(|| panic!("the {} state shows no pill line", state.name()));

            assert_eq!(
                tree.ancestors(pill_line).any(|node| node.clips),
                cuts,
                "the {} state at {}",
                state.name(),
                profile.name
            );
        }
    }
}

/// What the browse screen shows of a state, as its `App` reports it.
#[derive(Debug, PartialEq)]
struct Shown<'a> {
    header: &'a str,
    zone: Option<Zone>,
    series: &'a str,
    season: Option<&'a str>,
    position: Option<&'a str>,
    message: Option<&'a str>,
    error: Option<&'a str>,
    quit_dialog: Option<QuitChoice>,
}

/// The name of the selected season, while a series is selected.
pub(crate) fn season_name(app: &App) -> Option<&str> {
    let series = app.shows()?.series.get(app.selected_series()?)?;
    let season = series.seasons.get(app.selected_season()?)?;
    Some(&season.name)
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "walks the spec's state table row by row"
)]
fn states_match_the_spec_table() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let spec_table = [
        (
            "home",
            Shown {
                header: "~/.cache/shuriken-demo · 24 series · 7 films",
                zone: Some(Zone::Series),
                series: "86 Eighty-Six",
                season: None,
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "home-films",
            Shown {
                header: "~/.cache/shuriken-demo · 24 series · 7 films",
                zone: Some(Zone::Series),
                series: "Akira",
                season: None,
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "home-end",
            Shown {
                header: "~/.cache/shuriken-demo · 24 series · 7 films",
                zone: Some(Zone::Series),
                series: "葬送のフリーレン",
                season: None,
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "home-empty-shelves",
            Shown {
                header: "3 folders · 2 series",
                zone: Some(Zone::Series),
                series: "Severance",
                season: None,
                position: None,
                message: None,
                error: Some("/nonexistent/SD Card: No such file or directory (os error 2)"),
                quit_dialog: None,
            },
        ),
        (
            "one-shelf",
            Shown {
                header: "~/.cache/shuriken-demo/Anime · 22 series",
                zone: Some(Zone::Series),
                series: "86 Eighty-Six",
                season: None,
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "one-shelf-line-2",
            Shown {
                header: "~/.cache/shuriken-demo/Anime · 22 series",
                zone: Some(Zone::Series),
                series: "Dr. Stone",
                season: None,
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "series-page",
            Shown {
                header: "Anime",
                zone: Some(Zone::Grid),
                series: "Attack on Titan",
                season: Some("Season 1"),
                position: Some("1 of 2"),
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "seasons",
            Shown {
                header: "Anime",
                zone: Some(Zone::Seasons),
                series: "Attack on Titan",
                season: Some("Season 1"),
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "many-seasons",
            Shown {
                header: "Anime",
                zone: Some(Zone::Seasons),
                series: "Pokémon",
                season: Some("Season 12"),
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "long-season",
            Shown {
                header: "Anime",
                zone: Some(Zone::Grid),
                series: "One Piece",
                season: Some("Season 1"),
                position: Some("13 of 52"),
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "failed",
            Shown {
                header: "Anime",
                zone: Some(Zone::Grid),
                series: "Attack on Titan",
                season: Some("Season 1"),
                position: Some("1 of 2"),
                message: None,
                error: Some(
                    "Could not play Attack on Titan - S01E01 - To You, in 2000 Years.mkv: \
                     loading failed",
                ),
                quit_dialog: None,
            },
        ),
        (
            "scanning",
            Shown {
                header: "~/.cache/shuriken-demo",
                zone: None,
                series: "",
                season: None,
                position: None,
                message: Some("Scanning ~/.cache/shuriken-demo…"),
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "empty",
            Shown {
                header: "~/.cache/shuriken-demo · 0 series",
                zone: None,
                series: "",
                season: None,
                position: None,
                message: Some("No videos were found in ~/.cache/shuriken-demo"),
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "quit-empty",
            Shown {
                header: "~/.cache/shuriken-demo · 0 series",
                zone: None,
                series: "",
                season: None,
                position: None,
                message: Some("No videos were found in ~/.cache/shuriken-demo"),
                error: None,
                quit_dialog: Some(QuitChoice::Quit),
            },
        ),
        (
            "quit",
            Shown {
                header: "~/.cache/shuriken-demo · 24 series · 7 films",
                zone: Some(Zone::Series),
                series: "86 Eighty-Six",
                season: None,
                position: None,
                message: None,
                error: None,
                quit_dialog: Some(QuitChoice::Cancel),
            },
        ),
    ];
    assert_eq!(
        State::ALL.map(State::name),
        spec_table.each_ref().map(|(name, _)| *name)
    );

    for (state, (name, expected)) in State::ALL.into_iter().zip(spec_table) {
        let (_, app) = screens::draw(state, &library, tv_1080);
        let position = app.position();
        let message = app.message();
        let header = app.header_folder() + &app.header_count().unwrap_or_default();
        let shown = Shown {
            header: &header,
            zone: app.zone(),
            series: app.selected_name(),
            season: season_name(&app),
            position: position.as_deref(),
            message: message.as_deref(),
            error: app.error(),
            quit_dialog: app.quit_dialog(),
        };
        assert_eq!(shown, expected, "the {name} state at tv-1080");
    }
}

/// The largest scale of the items named `suffix` in `tree`: the focus scale while that element
/// has the focus look (`rules/design.md`, RULE-003), else 1.
fn largest_scale(tree: &ElementTree, suffix: &str) -> f32 {
    tree.named(suffix)
        .map(|node| node.scale)
        .fold(1.0, f32::max)
}

#[test]
fn the_window_draws_the_quit_dialog_only_while_open_with_the_focus_of_the_core() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let cases: [(&[Action], Option<&str>); 3] = [
        (&[], None),
        (&[Action::Back], Some("::cancel-button")),
        (&[Action::Back, Action::Right], Some("::quit-button")),
    ];

    for (actions, focused) in cases {
        let mut app = App::new(&library.folder, Some(library.home.path()));
        let window = screens::browse(&mut app, tv_1080, |app| {
            app.finish_scan(library.videos.clone());
            screens::press(app, actions);
        });
        let focus_scale = window.global::<Theme>().get_focus_scale();
        let tree = ElementTree::read(&window);
        let title_shown = tree
            .nodes
            .iter()
            .any(|node| node.visible && node.text.as_deref() == Some("Quit Shuriken?"));

        assert_eq!(window.get_quit_visible(), focused.is_some(), "{actions:?}");
        assert_eq!(title_shown, focused.is_some(), "{actions:?}");
        assert_eq!(
            window.get_quit_focused(),
            focused == Some("::quit-button"),
            "{actions:?}"
        );
        for button in ["::cancel-button", "::quit-button"] {
            let expected = if focused == Some(button) {
                focus_scale
            } else {
                1.0
            };
            assert_eq!(
                largest_scale(&tree, button),
                expected,
                "{button} after {actions:?}"
            );
        }
    }
}

/// The buttons of the quit dialog (`specs/012-natural-controls.md`, FR-12).
const QUIT_BUTTONS: [&str; 2] = ["::cancel-button", "::quit-button"];

/// The one visible tap area of `tree` inside the element named `button`; `at` names the render.
fn tap_area_of<'a>(tree: &'a ElementTree, button: &str, at: &str) -> &'a Node {
    let areas: Vec<_> = tree
        .nodes
        .iter()
        .filter(|node| node.visible && node.taps)
        .filter(|node| {
            tree.ancestors(node)
                .any(|ancestor| ancestor.name.ends_with(button))
        })
        .collect();
    assert_eq!(
        areas.len(),
        1,
        "{at}: {button} holds one tap area: {areas:#?}"
    );
    areas[0]
}

#[test]
fn ut17_the_quit_buttons_are_touch_targets() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = screens::draw(State::Quit, &library, profile);
        let tree = ElementTree::read(&window);
        let at = format!("the quit state at {}", profile.name);

        for button in QUIT_BUTTONS {
            let touch = tap_area_of(&tree, button, &at);
            let drawn = &tree.nodes[touch.parent.expect("a tap area has a parent")];
            assert!(
                same_point(centre(touch.rect), centre(drawn.rect)),
                "{at}: the tap area of {button} is not centred on what it covers, {drawn:?}: \
                 {touch:?}"
            );
        }
        let small: Vec<_> = check_layout(&tree, &[], &[], focus_growth(&window, &app))
            .into_iter()
            .filter(|violation| violation.check == Check::TouchTarget)
            .collect();
        assert!(small.is_empty(), "{at}: {small:#?}");
    }
}

/// How often each of the quit dialog's tap callbacks, and the browse screen's, ran.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct QuitTaps {
    cancel: u32,
    quit: u32,
    /// Taps, presses and releases that reached the home rows, the pills or the grid.
    browse: u32,
}

/// Taps `window` at `position`, in logical pixels, and counts the tap callbacks the tap runs.
fn quit_taps_at(window: &AppWindow, position: LogicalPosition) -> QuitTaps {
    let taps = Rc::new(Cell::new(QuitTaps::default()));
    let counted = |count: fn(&mut QuitTaps)| {
        let taps = Rc::clone(&taps);
        move || {
            let mut counts = taps.get();
            count(&mut counts);
            taps.set(counts);
        }
    };
    window.on_tap_cancel_quit(counted(|counts| counts.cancel += 1));
    window.on_tap_quit(counted(|counts| counts.quit += 1));
    let browse = counted(|counts| counts.browse += 1);
    window.on_tap_series_name(browse.clone());
    let tap_season = browse.clone();
    window.on_tap_season(move |_| tap_season());
    let home_press = browse.clone();
    window.on_home_press(move |_, _, _, _, _, _| home_press());
    window.on_home_release(browse.clone());
    let grid_press = browse.clone();
    window.on_grid_press(move |_, _| grid_press());
    window.on_grid_release(browse);

    harness::tap(window, position);
    taps.get()
}

/// The centre of the first visible node of `tree` that takes no taps and whose name ends with
/// `suffix`, as a position to dispatch a pointer event at; `at` names the render.
fn quit_dialog_point(tree: &ElementTree, suffix: &str, at: &str) -> LogicalPosition {
    let nodes: Vec<_> = tree
        .named(suffix)
        .filter(|node| node.visible && !node.taps)
        .collect();
    assert!(!nodes.is_empty(), "{at} shows no {suffix}");
    let (x, y) = centre(nodes[0].rect);
    LogicalPosition::new(x, y)
}

/// Each profile the tap tests draw the quit dialog at, with the dialog drawn there.
fn quit_dialogs() -> impl Iterator<Item = (AppWindow, ElementTree, String)> {
    let library = screens::test_library();
    ["deck-lcd", "tv-1080"]
        .into_iter()
        .map(move |profile_name| {
            let (window, _) = screens::draw(State::Quit, &library, profile(profile_name).unwrap());
            let tree = ElementTree::read(&window);
            (window, tree, format!("the quit state at {profile_name}"))
        })
}

#[test]
fn a_tap_on_the_quit_dialog_cancel_button_cancels() {
    for (window, tree, at) in quit_dialogs() {
        let position = quit_dialog_point(&tree, "::cancel-button", &at);
        let expected = QuitTaps {
            cancel: 1,
            ..QuitTaps::default()
        };
        assert_eq!(quit_taps_at(&window, position), expected, "{at}");
    }
}

#[test]
fn a_tap_on_the_quit_dialog_quit_button_quits() {
    for (window, tree, at) in quit_dialogs() {
        let position = quit_dialog_point(&tree, "::quit-button", &at);
        let expected = QuitTaps {
            quit: 1,
            ..QuitTaps::default()
        };
        assert_eq!(quit_taps_at(&window, position), expected, "{at}");
    }
}

#[test]
fn a_tap_on_the_quit_dialog_beside_its_buttons_cancels_and_reaches_nothing_behind() {
    for (window, tree, at) in quit_dialogs() {
        let tile = tree
            .named("::home-tile")
            .find(|node| node.visible)
            .unwrap_or_else(|| panic!("{at} shows no series tile"));
        let (tile_x, tile_y) = (tile.rect.x + 1.0, tile.rect.y + 1.0);
        for (position, place) in [
            (
                quit_dialog_point(&tree, "QuitDialog::title", &at),
                "the title",
            ),
            (LogicalPosition::new(1.0, 1.0), "the window's corner"),
            (LogicalPosition::new(tile_x, tile_y), "a series tile"),
        ] {
            let expected = QuitTaps {
                cancel: 1,
                ..QuitTaps::default()
            };
            assert_eq!(quit_taps_at(&window, position), expected, "{at}: {place}");
        }
    }
}
