//! The rows of the home screen as the window draws them (`specs/026-home-screen.md`, FR-2 to
//! FR-5), from the test library.

use std::fs;
use std::path::PathBuf;

use shuriken::app::{Action, App, Screen};
use shuriken::ui::{self, AppWindow, Theme};
use slint::ComponentHandle;
use xtask::profiles::{PROFILES, Profile};

use crate::browse::{home_screen, rows_area_top};
use crate::harness;
use crate::layout::{contains, intersect, near};
use crate::screens::{self, TestLibrary};
use crate::tree::{ElementTree, Node, Rect};

/// The home tiles of `tree`, each once, in drawing order. Slint names both the item that scales a
/// tile and the tile's own rectangle `home-tile`.
pub(crate) fn home_tiles(tree: &ElementTree) -> Vec<&Node> {
    tree.named("::home-tile")
        .filter(|node| {
            node.parent
                .is_none_or(|parent| !tree.nodes[parent].name.ends_with("::home-tile"))
        })
        .collect()
}

/// The visible item of `tree` named `suffix` that holds `text`; `at` names the render.
fn shown_text<'a>(tree: &'a ElementTree, suffix: &'a str, text: &str, at: &str) -> &'a Node {
    tree.named(suffix)
        .find(|node| node.visible && node.text.as_deref() == Some(text))
        .unwrap_or_else(|| panic!("{at} draws no {suffix} that holds {text:?}"))
}

/// The item that clips the home screen's rows.
pub(crate) fn rows_area(tree: &ElementTree) -> &Node {
    tree.named("::rows-area")
        .find(|node| node.clips)
        .expect("the window holds the rows area")
}

#[test]
fn a_row_holds_its_heading_its_message_and_its_tiles_whole_at_every_profile() {
    let library = screens::test_library();
    let cartoons = library.home.path().join("Videos/Cartoons");
    fs::create_dir_all(&cartoons).expect("an empty shelf folder is created");
    let shelves = [library.folder.join("TV Shows"), cartoons];

    for profile in PROFILES {
        let windows = [
            ("a row of tiles", scanned(&library, profile, &[]).1),
            (
                "an empty shelf",
                screens::draw_roots(&library, &shelves, profile, &[]).0,
            ),
            (
                "a shelf grid",
                screens::draw_roots(
                    &library,
                    std::slice::from_ref(&library.anime),
                    profile,
                    &[Action::Down; 2],
                )
                .0,
            ),
        ];
        for (kind, window) in windows {
            let tree = ElementTree::read(&window);
            let rows: Vec<_> = tree.named("::home-row").collect();
            assert!(!rows.is_empty(), "{kind} at {}", profile.name);

            for row in rows {
                for &child in &row.children {
                    let child = &tree.nodes[child];
                    assert!(
                        contains(row.rect, child.rect),
                        "{kind} at {}: {} at {:?} lies outside its row at {:?}",
                        profile.name,
                        child.name,
                        child.rect,
                        row.rect
                    );
                }
            }
        }
    }
}

/// `app` over the test library at `profile`, driven by `actions` after its scan, with the models
/// the window shows, so that a test can sync the window again.
pub(crate) fn scanned(
    library: &TestLibrary,
    profile: &Profile,
    actions: &[Action],
) -> (App, AppWindow, ui::BrowseModels) {
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
        app.finish_scan(library.videos.clone());
        screens::press(app, actions);
    });
    (app, window, models)
}

#[test]
fn the_rows_area_runs_from_half_a_tile_gap_above_the_first_heading_to_the_hint_bar_at_every_profile()
 {
    let library = screens::test_library();

    for profile in PROFILES {
        let (window, _) = home_screen(&library, profile);
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let at = profile.name;

        let area = rows_area(&tree).rect;
        let hint_row = tree
            .named("::hint-row")
            .next()
            .expect("the window holds the hint row");

        assert!(near(area.x, 0.0), "{at}: {area:?}");
        assert!(near(area.width, tree.nodes[0].rect.width), "{at}: {area:?}");
        let top = rows_area_top(&window, &tree) - theme.get_tile_gap() / 2.0;
        assert!(near(area.y, top), "{at}: the area starts at {}", area.y);
        let bottom = area.y + area.height;
        assert!(
            near(bottom, hint_row.rect.y),
            "{at}: the area ends at {bottom}, the hint bar starts at {}",
            hint_row.rect.y
        );
    }
}

#[test]
fn each_row_draws_its_heading_with_its_tiles_below_from_the_left_margin_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (window, app) = home_screen(&library, profile);
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let metrics = window.get_browse_layout().home;
        let page_top = rows_area_top(&window, &tree);
        let home = app.home();
        let tiles = home_tiles(&tree);

        for row in &home.rows[..2] {
            let at = format!("the {:?} row at {}", row.heading, profile.name);
            let heading = shown_text(&tree, "::row-heading", &row.heading, &at);
            assert!(near(heading.rect.x, theme.get_page_x()), "{at}");
            assert!(
                near(heading.rect.y, page_top + row.top - home.scroll),
                "{at}: the heading lies at {}",
                heading.rect.y
            );
            let row_tiles: Vec<_> = tiles
                .iter()
                .filter(|tile| near(tile.rect.y, heading.rect.y + metrics.heading))
                .collect();
            assert_eq!(row_tiles.len(), row.tiles.len(), "{at}");
            let mut x = theme.get_page_x();
            for tile in row_tiles {
                assert!(near(tile.rect.x, x), "{at}: a tile lies at {}", tile.rect.x);
                x += tile.rect.width + theme.get_tile_gap();
            }
        }
    }
}

#[test]
fn a_row_scrolled_sideways_draws_its_first_shown_tile_at_the_left_margin_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (app, window, _) = scanned(&library, profile, &[Action::PageDown, Action::Right]);
        let tree = ElementTree::read(&window);
        let first = app.home().rows[0].first;
        let at = profile.name;

        assert!(first > 0, "{at}: the row did not scroll sideways");
        let first_tile = home_tiles(&tree)[0];
        assert!(
            near(first_tile.rect.x, window.global::<Theme>().get_page_x()),
            "{at}: the first tile that shows, the one at {first}, lies at {}",
            first_tile.rect.x
        );
    }
}

#[test]
fn a_row_draws_only_while_it_lies_in_the_rows_area_at_every_profile() {
    let library = screens::test_library();
    let mut hidden_by_state = [0, 0];

    for profile in PROFILES {
        for (state, actions) in [&[][..], &[Action::Down, Action::Down]]
            .into_iter()
            .enumerate()
        {
            let (_, window, _) = scanned(&library, profile, actions);
            let tree = ElementTree::read(&window);
            let area = rows_area(&tree).rect;

            for row in tree.named("::home-row") {
                assert_eq!(
                    row.visible,
                    intersect(row.rect, area),
                    "{} after {actions:?}: the row at {:?} against the rows area at {area:?}",
                    profile.name,
                    row.rect
                );
                hidden_by_state[state] += usize::from(!row.visible);
            }
        }
    }

    assert!(
        hidden_by_state.iter().all(|&hidden| hidden > 0),
        "a row lies outside the rows area at no profile: {hidden_by_state:?}"
    );
}

#[test]
fn an_empty_shelf_draws_its_message_below_its_heading_at_every_profile() {
    let library = screens::test_library();
    let cartoons = library.home.path().join("Videos/Cartoons");
    fs::create_dir_all(&cartoons).expect("an empty shelf folder is created");
    let folders = [
        library.folder.join("TV Shows"),
        cartoons,
        PathBuf::from("/nonexistent/SD Card"),
    ];

    for profile in PROFILES {
        let (window, app) = screens::draw_roots(&library, &folders, profile, &[]);
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let metrics = window.get_browse_layout().home;
        let at = format!("the empty shelves at {}", profile.name);

        let home = app.home();
        let row = &home.rows[1];
        assert_eq!(row.heading, "Cartoons", "{at}");
        assert!(
            row.message.starts_with("No videos were found in ~/"),
            "{at}"
        );
        assert!(!home.rows[2].message.is_empty(), "{at}");
        let heading = shown_text(&tree, "::row-heading", &row.heading, &at);
        let message = shown_text(&tree, "::row-message", &row.message, &at);
        assert!(near(message.rect.x, theme.get_page_x()), "{at}");
        assert!(
            near(message.rect.y, heading.rect.y + metrics.heading),
            "{at}: the message lies at {}, its heading at {}",
            message.rect.y,
            heading.rect.y
        );
        assert!(near(message.rect.height, metrics.message), "{at}");
        assert!(
            home_tiles(&tree)
                .iter()
                .all(|tile| tile.rect.y < heading.rect.y),
            "{at}: a tile lies in or below the empty shelf's row"
        );
    }
}

#[test]
fn a_heading_and_a_message_too_long_for_their_line_elide_on_it_at_every_profile() {
    let library = screens::test_library();
    let long_name = "A shelf folder name far too long for its heading. ".repeat(4);
    let long_shelf = library
        .home
        .path()
        .join("Videos")
        .join(long_name.trim_end());
    let films = library.home.path().join("Videos/Films");
    fs::create_dir_all(&long_shelf).expect("a shelf folder is created");
    fs::create_dir_all(&films).expect("a shelf folder is created");
    fs::File::create(films.join("A Film (2001).mkv")).expect("a video is created");

    for profile in PROFILES {
        let (window, app) =
            screens::draw_roots(&library, &[long_shelf.clone(), films.clone()], profile, &[]);
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let at = format!("the long shelf at {}", profile.name);

        let row = &app.home().rows[0];
        let content_width = tree.nodes[0].rect.width - 2.0 * theme.get_page_x();
        for (suffix, text) in [
            ("::row-heading", &row.heading),
            ("::row-message", &row.message),
        ] {
            let node = shown_text(&tree, suffix, text, &at);
            let natural = node.natural_size.expect("a text has a natural size");
            assert!(near(node.rect.width, content_width), "{at}: {suffix}");
            assert!(
                natural.width > node.rect.width,
                "{at}: {suffix} fits its line, so nothing is elided: {node:?}"
            );
            assert!(
                node.elides && !node.wraps,
                "{at}: {suffix} does not elide: {node:?}"
            );
        }
    }
}

#[test]
fn a_shelf_grid_draws_its_tiles_in_lines_from_the_focused_line_at_every_profile() {
    let library = screens::test_library();
    let columns = 6;

    for profile in PROFILES {
        let (window, app) = screens::draw_roots(
            &library,
            std::slice::from_ref(&library.anime),
            profile,
            &[Action::Right; 6],
        );
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let metrics = window.get_browse_layout().home;
        let page_top = rows_area_top(&window, &tree);
        let at = format!("the shelf grid at {}", profile.name);

        let home = app.home();
        let row = &home.rows[0];
        assert!(row.wraps, "{at}");
        assert_eq!(row.first, columns, "{at}: the first line that shows");
        let tiles = home_tiles(&tree);
        assert_eq!(tiles.len(), row.tiles.len(), "{at}");
        for (index, tile) in tiles.iter().enumerate() {
            let position = row.first + index;
            let (line, column) = (position / columns, position % columns);
            let (mut x, mut y) = (theme.get_page_x(), page_top + row.top - home.scroll);
            y += metrics.heading;
            for _ in 0..column {
                x += tile.rect.width + theme.get_tile_gap();
            }
            for _ in 0..line {
                y += metrics.tile + metrics.line_gap;
            }
            assert!(
                near(tile.rect.x, x) && near(tile.rect.y, y),
                "{at}: tile {position} lies at {}, {}, not at {x}, {y}",
                tile.rect.x,
                tile.rect.y
            );
        }
        assert!(
            near(tiles[0].rect.y, page_top),
            "{at}: the focused line does not start at the top of the page"
        );
    }
}

/// The colour the window draws at `logical_x`, `logical_y`, in logical pixels.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a place inside the window: finite and not negative; rounds down to a whole pixel"
)]
fn drawn_at(window: &AppWindow, logical_x: f32, logical_y: f32) -> (u8, u8, u8) {
    let image = harness::snapshot(window);
    let scale = window.window().scale_factor();
    let width = usize::try_from(image.width()).expect("a width is a usize");
    let (column, row) = ((logical_x * scale) as usize, (logical_y * scale) as usize);
    let pixel = image.as_slice()[row * width + column];
    (pixel.r, pixel.g, pixel.b)
}

#[test]
fn a_focused_tile_draws_its_shadow_over_the_tile_beside_it_at_every_profile() {
    let library = screens::test_library();
    let beside = |window: &AppWindow| {
        let tree = ElementTree::read(window);
        let tile = home_tiles(&tree)[1].rect;
        drawn_at(window, tile.x + 1.0, tile.y + tile.height / 2.0)
    };

    for profile in PROFILES {
        let (_, focused_first, _) = scanned(&library, profile, &[]);
        let (_, focused_third, _) = scanned(&library, profile, &[Action::Right; 2]);
        let (shadowed, unshadowed) = (beside(&focused_first), beside(&focused_third));

        assert_ne!(
            shadowed, unshadowed,
            "{}: the second tile's edge is as bright beside the focused tile as away from it",
            profile.name
        );
    }
}

/// What `read` finds in the element trees of `window` before `change` acts on `app` and
/// `ui::sync` shows it, halfway through `Theme.focus-duration` after, and once every animation
/// has finished.
fn before_midway_and_settled<T>(
    window: &AppWindow,
    app: &mut App,
    models: &ui::BrowseModels,
    change: impl FnOnce(&mut App),
    read: impl Fn(&ElementTree) -> T,
) -> (T, T, T) {
    // Reading the tree evaluates every animated property, so the change animates from it.
    let before = read(&ElementTree::read(window));
    change(app);
    ui::sync(window, app, models);
    harness::advance_animations(screens::focus_duration(window) / 2);
    let midway = read(&ElementTree::read(window));
    harness::finish_animations();
    let settled = read(&ElementTree::read(window));
    (before, midway, settled)
}

#[test]
fn the_page_slides_to_the_focused_row_over_the_focus_duration_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (mut app, window, models) = scanned(&library, profile, &[]);
        let at = format!("Down at {}", profile.name);
        let top = rows_area_top(&window, &ElementTree::read(&window));

        let (before, midway, settled) = before_midway_and_settled(
            &window,
            &mut app,
            &models,
            |app| screens::press(app, &[Action::Down]),
            |tree| shown_text(tree, "::row-heading", "Films", &at).rect.y,
        );

        assert!(
            near(settled, top),
            "{at}: the focused row settles at {settled}"
        );
        assert!(
            settled < midway && midway < before,
            "{at}: the Films heading lies at {before}, {midway} midway and {settled} after"
        );
    }
}

#[test]
fn a_row_slides_its_tiles_sideways_over_the_focus_duration_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (mut app, window, models) = scanned(&library, profile, &[Action::Right; 5]);
        let at = format!("Right past the last tile at {}", profile.name);
        let page_x = window.global::<Theme>().get_page_x();

        let (before, midway, settled) = before_midway_and_settled(
            &window,
            &mut app,
            &models,
            |app| screens::press(app, &[Action::Right]),
            |tree| home_tiles(tree)[0].rect.x,
        );

        assert_eq!(app.home().rows[0].first, 1, "{at}");
        let pitch = {
            let tree = ElementTree::read(&window);
            let tiles = home_tiles(&tree);
            tiles[1].rect.x - tiles[0].rect.x
        };
        assert!(
            near(before, page_x),
            "{at}: the first tile lies at {before}"
        );
        assert!(
            near(settled, page_x),
            "{at}: the first tile settles at {settled}"
        );
        assert!(
            midway > page_x && midway < page_x + pitch,
            "{at}: the first tile lies at {midway} midway, not between {page_x} and {}",
            page_x + pitch
        );
    }
}

/// Plays the focused film, stops it partway and so returns to the home screen.
fn play_and_stop(app: &mut App) {
    screens::press(app, &[Action::Confirm]);
    let _ = app.playback_started();
    app.set_position(Some(3_000.0));
    app.set_duration(Some(7_200.0));
    screens::press(app, &[Action::Back]);
    assert_eq!(app.screen(), Screen::Browse);
}

/// The place of every row heading and home tile in `tree`.
fn row_parts(tree: &ElementTree) -> Vec<Rect> {
    ["::row-heading", "::home-tile"]
        .into_iter()
        .flat_map(|name| tree.named(name).map(|node| node.rect))
        .collect()
}

#[test]
fn a_return_from_playback_shows_every_row_in_its_place_at_once_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (mut app, window, models) = scanned(&library, profile, &[Action::Down]);
        let at = format!("the return from Akira at {}", profile.name);
        let scroll_before = window.get_home_scroll();

        let (_, midway, settled) =
            before_midway_and_settled(&window, &mut app, &models, play_and_stop, row_parts);

        assert!(
            window.get_home_scroll() > scroll_before,
            "{at}: Continue watching appears above and the page scrolls further"
        );
        assert!(!settled.is_empty(), "{at}: no row shows");
        assert_eq!(midway, settled, "{at}: a row slides into its place");
    }
}
