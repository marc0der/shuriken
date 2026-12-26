//! The touch areas of the home screen's rows, as the window reports the presses, moves and
//! releases that reach them (`specs/026-home-screen.md`, FR-11).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use shuriken::app::browse::home::RowId;
use shuriken::app::{Action, App};
use shuriken::progress::Store;
use shuriken::ui::{self, AppWindow, Theme};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use xtask::profiles::{PROFILES, Profile};

use crate::browse::{home_screen, rows_area_top};
use crate::harness;
use crate::layout::{contains, near, scaled_about_centre};
use crate::playback::centre;
use crate::progress::Seed;
use crate::rows::{
    before_midway_and_settled, play_and_stop, row_parts, rows_area, scanned, shown_text,
};
use crate::screens::{self, State, TestLibrary};
use crate::tree::{ElementTree, Node, Rect};

/// One of the window's callbacks that report the pointer on the home screen, with its arguments.
#[derive(Debug, Clone, Copy)]
enum Touch {
    Press {
        row: i32,
        tile: i32,
        film: bool,
        x: f32,
        y: f32,
        line_pitch: f32,
    },
    Move {
        x: f32,
        y: f32,
    },
    Release,
}

/// How far a position or a length in pitches may differ from the one a test works out.
const PITCH_TOLERANCE: f32 = 1e-3;

fn close(position: f32, expected: f32) -> bool {
    (position - expected).abs() < PITCH_TOLERANCE
}

impl Touch {
    fn matches(self, expected: Self) -> bool {
        match (self, expected) {
            (
                Self::Press {
                    row,
                    tile,
                    film,
                    x,
                    y,
                    line_pitch,
                },
                Self::Press {
                    row: expected_row,
                    tile: expected_tile,
                    film: expected_film,
                    x: expected_x,
                    y: expected_y,
                    line_pitch: expected_line_pitch,
                },
            ) => {
                (row, tile, film) == (expected_row, expected_tile, expected_film)
                    && close(x, expected_x)
                    && close(y, expected_y)
                    && close(line_pitch, expected_line_pitch)
            }
            (
                Self::Move { x, y },
                Self::Move {
                    x: expected_x,
                    y: expected_y,
                },
            ) => close(x, expected_x) && close(y, expected_y),
            (Self::Release, Self::Release) => true,
            _ => false,
        }
    }
}

fn assert_touches(reported: &[Touch], expected: &[Touch], at: &str) {
    let same = reported.len() == expected.len()
        && reported
            .iter()
            .zip(expected)
            .all(|(reported, expected)| reported.matches(*expected));
    assert!(
        same,
        "{at}: the window reported {reported:?}, not {expected:?}"
    );
}

/// The touches that `window` reports from now on.
fn record_touches(window: &AppWindow) -> Rc<RefCell<Vec<Touch>>> {
    let touches = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&touches);
    window.on_home_press(move |row, tile, film, x, y, line_pitch| {
        log.borrow_mut().push(Touch::Press {
            row,
            tile,
            film,
            x,
            y,
            line_pitch,
        });
    });
    let log = Rc::clone(&touches);
    window.on_home_move(move |x, y| log.borrow_mut().push(Touch::Move { x, y }));
    let log = Rc::clone(&touches);
    window.on_home_release(move || log.borrow_mut().push(Touch::Release));
    touches
}

fn take(touches: &RefCell<Vec<Touch>>) -> Vec<Touch> {
    std::mem::take(&mut *touches.borrow_mut())
}

/// The lengths in logical pixels that a position is divided by to give tile and line pitches: a
/// tile's width and its height, each with the gap after it.
#[derive(Debug, Clone, Copy)]
struct Pitches {
    x: f32,
    y: f32,
}

impl Pitches {
    fn of(window: &AppWindow, tree: &ElementTree) -> Self {
        let gap = window.global::<Theme>().get_tile_gap();
        let tile = tree
            .named("::home-tile")
            .last()
            .expect("the window holds a home tile")
            .rect;
        Self {
            x: tile.width + gap,
            y: tile.height + gap,
        }
    }

    fn press(self, at: LogicalPosition, pressed: Pressed) -> Touch {
        let (row, tile, film) = match pressed {
            Pressed::Tile(place) => (index(place.row), index(place.tile), place.film),
            Pressed::Row(row) => (index(row), -1, false),
            Pressed::Nothing => (-1, -1, false),
        };
        Touch::Press {
            row,
            tile,
            film,
            x: at.x / self.x,
            y: at.y / self.y,
            line_pitch: self.line_pitch(),
        }
    }

    /// A line pitch in tile pitches.
    fn line_pitch(self) -> f32 {
        self.y / self.x
    }

    fn moved(self, to: LogicalPosition) -> Touch {
        Touch::Move {
            x: to.x / self.x,
            y: to.y / self.y,
        }
    }
}

fn index(position: usize) -> i32 {
    i32::try_from(position).expect("a place on the home screen is a small number")
}

/// A tile of the home screen: its place among the rows, and where the window draws it.
#[derive(Debug, Clone, Copy)]
struct Place {
    row: usize,
    tile: usize,
    film: bool,
    rect: Rect,
}

/// What a press names: a tile, a row without a tile, or no row.
#[derive(Debug, Clone, Copy)]
enum Pressed<'a> {
    Tile(&'a Place),
    Row(usize),
    Nothing,
}

/// Every tile that `tree` draws, in the order of `HomeView::rows` and of `RowView::tiles`.
///
/// The item that scales a tile stands for it.
fn places(tree: &ElementTree, app: &App) -> Vec<Place> {
    let rows = app.home().rows;
    let drawn: Vec<Vec<&Node>> = tree
        .named("::home-row")
        .map(|row| {
            row.children
                .iter()
                .map(|&child| &tree.nodes[child])
                .filter(|node| node.name.ends_with("::home-tile"))
                .collect()
        })
        .collect();
    assert_eq!(drawn.len(), rows.len(), "the window draws every row");
    let mut places = Vec::new();
    for (row, nodes) in drawn.iter().enumerate() {
        assert_eq!(nodes.len(), rows[row].tiles.len(), "the tiles of row {row}");
        for (tile, node) in nodes.iter().enumerate() {
            places.push(Place {
                row,
                tile,
                film: rows[row].tiles[tile].film,
                rect: node.rect,
            });
        }
    }
    places
}

/// The part of `part` that lies in `area`, if it is more than a pixel each way.
fn overlap(part: Rect, area: Rect) -> Option<Rect> {
    let (x, y) = (part.x.max(area.x), part.y.max(area.y));
    let right = (part.x + part.width).min(area.x + area.width);
    let bottom = (part.y + part.height).min(area.y + area.height);
    (right - x > 1.0 && bottom - y > 1.0).then_some(Rect {
        x,
        y,
        width: right - x,
        height: bottom - y,
    })
}

fn middle(rect: Rect) -> LogicalPosition {
    let (x, y) = centre(rect);
    LogicalPosition::new(x, y)
}

/// The middle of `rect`, and the points one pixel inside its top left and bottom right corners,
/// where a tile's edges would show a touch area that lies off by a pixel.
fn probes(rect: Rect) -> [LogicalPosition; 3] {
    [
        middle(rect),
        LogicalPosition::new(rect.x + 1.0, rect.y + 1.0),
        LogicalPosition::new(rect.x + rect.width - 1.0, rect.y + rect.height - 1.0),
    ]
}

/// A left press at the first of `positions`, a move to each of the others, and a release at the
/// last.
fn drag(window: &AppWindow, positions: &[LogicalPosition]) {
    let button = PointerEventButton::Left;
    let (first, rest) = positions.split_first().expect("a drag has a position");
    let window = window.window();
    window.dispatch_event(WindowEvent::PointerPressed {
        position: *first,
        button,
    });
    for &position in rest {
        window.dispatch_event(WindowEvent::PointerMoved { position });
    }
    window.dispatch_event(WindowEvent::PointerReleased {
        position: *rest.last().unwrap_or(first),
        button,
    });
    window.dispatch_event(WindowEvent::PointerExited);
}

/// Taps `at`, and asserts that the window reports a press there on `pressed`, and then the
/// release.
fn assert_tap_presses(
    window: &AppWindow,
    touches: &RefCell<Vec<Touch>>,
    pitches: Pitches,
    at: (LogicalPosition, Pressed),
    context: &str,
) {
    let (position, pressed) = at;
    harness::tap(window, position);
    assert_touches(
        &take(touches),
        &[pitches.press(position, pressed), Touch::Release],
        context,
    );
}

/// Taps the middle and the corners of the visible part of every tile of `window` and asserts that
/// the window reports the tile's place.
///
/// Returns how many tiles it tapped, and how many of them were films.
fn tap_every_tile(window: &AppWindow, app: &App, at: &str) -> (usize, usize) {
    let tree = ElementTree::read(window);
    let touches = record_touches(window);
    let pitches = Pitches::of(window, &tree);
    let area = rows_area(&tree).rect;
    let (mut tapped, mut films) = (0, 0);
    for place in places(&tree, app) {
        let Some(visible) = overlap(place.rect, area) else {
            continue;
        };
        let context = format!("{at}: row {}, tile {}", place.row, place.tile);
        for position in probes(visible) {
            assert_tap_presses(
                window,
                &touches,
                pitches,
                (position, Pressed::Tile(&place)),
                &context,
            );
        }
        tapped += 1;
        films += usize::from(place.film);
    }
    (tapped, films)
}

#[test]
fn a_tap_on_a_tile_presses_its_row_and_tile_at_every_profile() {
    let library = screens::test_library();
    let mut films = 0;

    for profile in PROFILES {
        for actions in [&[][..], &[Action::Down]] {
            let (app, window, _) = scanned(&library, profile, actions);
            let at = format!("{} after {actions:?}", profile.name);

            let (tapped, film_taps) = tap_every_tile(&window, &app, &at);

            assert!(tapped >= 6, "{at}: the window shows {tapped} tiles");
            films += film_taps;
        }
    }

    assert!(films > 0, "no film tile was tapped");
}

#[test]
fn a_tap_on_a_tile_of_a_row_scrolled_sideways_presses_its_place_among_the_shown_tiles_at_every_profile()
 {
    let library = screens::test_library();

    for profile in PROFILES {
        let (app, window, _) = scanned(&library, profile, &[Action::PageDown, Action::Right]);
        let at = format!("a row scrolled sideways at {}", profile.name);

        assert!(app.home().rows[0].first > 0, "{at}: the row did not scroll");
        let (tapped, _) = tap_every_tile(&window, &app, &at);

        assert!(tapped >= 6, "{at}: the window shows {tapped} tiles");
    }
}

#[test]
fn a_tap_on_a_tile_of_the_shelf_grid_presses_its_place_among_the_shown_tiles_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (window, app) = screens::draw_roots(
            &library,
            std::slice::from_ref(&library.anime),
            profile,
            &[Action::Right; 6],
        );
        let at = format!("the shelf grid at {}", profile.name);

        let row = &app.home().rows[0];
        assert!(
            row.wraps && row.first > 0,
            "{at}: the grid shows its first line"
        );
        let (tapped, _) = tap_every_tile(&window, &app, &at);

        assert!(tapped >= 6, "{at}: the window shows {tapped} tiles");
    }
}

/// The element tree of `window` once `elapsed` has passed after `change` acts on `app` and
/// `ui::sync` shows it.
fn tree_after(
    window: &AppWindow,
    app: &mut App,
    models: &ui::BrowseModels,
    change: impl FnOnce(&mut App),
    elapsed: Duration,
) -> ElementTree {
    // Reading the tree evaluates every animated property, so the change animates from it.
    let _ = ElementTree::read(window);
    change(app);
    ui::sync(window, app, models);
    harness::advance_animations(elapsed);
    ElementTree::read(window)
}

/// The element tree of `window` halfway through `Theme.focus-duration` after `change` acts on
/// `app` and `ui::sync` shows it.
fn tree_midway_after(
    window: &AppWindow,
    app: &mut App,
    models: &ui::BrowseModels,
    change: impl FnOnce(&mut App),
) -> ElementTree {
    let midway = screens::focus_duration(window) / 2;
    tree_after(window, app, models, change, midway)
}

#[test]
fn a_tap_on_a_tile_while_its_row_slides_presses_the_tile_drawn_there_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (mut app, window, models) = scanned(&library, profile, &[Action::Right; 5]);
        let at = format!("Right past the last tile at {}", profile.name);
        let page_x = window.global::<Theme>().get_page_x();

        let tree = tree_midway_after(&window, &mut app, &models, |app| {
            screens::press(app, &[Action::Right]);
        });

        let touches = record_touches(&window);
        let pitches = Pitches::of(&window, &tree);
        let area = rows_area(&tree).rect;
        let first_row: Vec<_> = places(&tree, &app)
            .into_iter()
            .filter(|place| place.row == 0)
            .collect();
        assert_eq!(app.home().rows[0].first, 1, "{at}");
        let slid = first_row[0].rect.x;
        assert!(
            slid > page_x + 1.0 && slid < page_x + pitches.x - 1.0,
            "{at}: the first tile lies at {slid} midway, not between {page_x} and {}",
            page_x + pitches.x
        );
        for place in &first_row {
            let visible = overlap(place.rect, area).expect("the row lies in the rows area");
            let context = format!("{at}: tile {}", place.tile);
            for position in probes(visible) {
                assert_tap_presses(
                    &window,
                    &touches,
                    pitches,
                    (position, Pressed::Tile(place)),
                    &context,
                );
            }
        }
    }
}

#[test]
fn a_tap_in_the_left_margin_as_a_row_starts_to_slide_presses_its_row_and_no_tile_at_every_profile()
{
    let library = screens::test_library();

    for profile in PROFILES {
        let (mut app, window, models) = scanned(&library, profile, &[Action::Right; 5]);
        let at = format!(
            "the left margin as a row starts to slide at {}",
            profile.name
        );

        let tree = tree_after(
            &window,
            &mut app,
            &models,
            |app| {
                screens::press(app, &[Action::Right]);
            },
            Duration::ZERO,
        );

        let tile = places(&tree, &app)[0];
        let margin = LogicalPosition::new(1.0, tile.rect.y + tile.rect.height / 2.0);
        assert_tap_presses(
            &window,
            &record_touches(&window),
            Pitches::of(&window, &tree),
            (margin, Pressed::Row(tile.row)),
            &at,
        );
    }
}

/// An edge of the rows area that cuts a tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Top,
    Bottom,
}

/// The middle of the part of the tile at `rect` that `area` leaves visible, a point of the part it
/// cuts, and the edge that cuts it, if `area` cuts the tile.
fn cut_tile(rect: Rect, area: Rect) -> Option<(LogicalPosition, LogicalPosition, Edge)> {
    let visible = overlap(rect, area)?;
    let below = rect.y + rect.height - (area.y + area.height);
    let above = area.y - rect.y;
    let (cut, edge) = if below > 1.0 {
        (
            Rect {
                y: area.y + area.height,
                height: below,
                ..rect
            },
            Edge::Bottom,
        )
    } else if above > 1.0 {
        (
            Rect {
                height: above,
                ..rect
            },
            Edge::Top,
        )
    } else {
        return None;
    };
    Some((middle(visible), middle(cut), edge))
}

/// Taps the visible and the cut part of every tile of `window` that the rows area cuts, and
/// asserts that only the visible part reports a press.
///
/// Returns the edges that cut them.
fn tap_every_cut_tile(window: &AppWindow, app: &App, tree: &ElementTree, at: &str) -> Vec<Edge> {
    let touches = record_touches(window);
    let pitches = Pitches::of(window, tree);
    let area = rows_area(tree).rect;
    let mut edges = Vec::new();
    for place in places(tree, app) {
        let Some((visible, cut, edge)) = cut_tile(place.rect, area) else {
            continue;
        };
        let context = format!("{at}: row {}, tile {}", place.row, place.tile);
        assert_tap_presses(
            window,
            &touches,
            pitches,
            (visible, Pressed::Tile(&place)),
            &context,
        );
        harness::tap(window, cut);
        assert_touches(&take(&touches), &[], &format!("{context}, the cut part"));
        edges.push(edge);
    }
    edges
}

#[test]
fn a_tap_on_a_part_that_the_rows_area_cuts_calls_nothing_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (mut app, window, models) = scanned(&library, profile, &[]);
        let at = format!("midway through Down at {}", profile.name);
        let tree = tree_midway_after(&window, &mut app, &models, |app| {
            screens::press(app, &[Action::Down]);
        });

        let edges = tap_every_cut_tile(&window, &app, &tree, &at);

        for edge in [Edge::Top, Edge::Bottom] {
            assert!(
                edges.contains(&edge),
                "{at}: the rows area cuts no tile at its {edge:?}"
            );
        }
    }
}

/// The library's `TV Shows` folder and an empty `Cartoons` folder as the roots of an app: a row
/// of two tiles, and a row that holds a message.
fn shelves_with_room_and_a_message(library: &TestLibrary) -> [PathBuf; 2] {
    [
        library.folder.join("TV Shows"),
        screens::empty_shelf(library),
    ]
}

#[test]
fn a_tap_between_two_tiles_or_past_the_last_presses_its_row_and_no_tile_at_every_profile() {
    let library = screens::test_library();
    let shelves = shelves_with_room_and_a_message(&library);

    for profile in PROFILES {
        let (window, app) = screens::draw_roots(&library, &shelves, profile, &[]);
        let tree = ElementTree::read(&window);
        let gap = window.global::<Theme>().get_tile_gap();
        let at = format!("the shelves of two roots at {}", profile.name);
        let touches = record_touches(&window);
        let pitches = Pitches::of(&window, &tree);
        let tiles = places(&tree, &app);
        assert_eq!(tiles.len(), 2, "{at}: the TV Shows row holds two tiles");
        let (first, second) = (tiles[0], tiles[1]);
        assert_eq!(first.row, second.row, "{at}: the two tiles share a row");

        for (position, what) in [
            (
                LogicalPosition::new(
                    first.rect.x + first.rect.width + gap / 2.0,
                    first.rect.y + first.rect.height / 2.0,
                ),
                "the gap between two tiles",
            ),
            (
                LogicalPosition::new(
                    second.rect.x + second.rect.width + gap + 1.0,
                    second.rect.y + second.rect.height / 2.0,
                ),
                "the room past the last tile",
            ),
        ] {
            assert_tap_presses(
                &window,
                &touches,
                pitches,
                (position, Pressed::Row(first.row)),
                &format!("{at}: {what}"),
            );
        }
    }
}

#[test]
fn a_tap_on_a_heading_or_a_message_presses_no_row_at_every_profile() {
    let library = screens::test_library();
    let shelves = shelves_with_room_and_a_message(&library);

    for profile in PROFILES {
        let (window, _) = screens::draw_roots(&library, &shelves, profile, &[]);
        let tree = ElementTree::read(&window);
        let at = format!("the shelves of two roots at {}", profile.name);
        let touches = record_touches(&window);
        let pitches = Pitches::of(&window, &tree);
        let heading = tree
            .named("::row-heading")
            .find(|node| node.visible)
            .expect("the window draws a row heading");
        let message = tree
            .named("::row-message")
            .find(|node| node.visible)
            .expect("the window draws an empty shelf's message");

        for (position, what) in [
            (middle(heading.rect), "a row's heading"),
            (middle(message.rect), "an empty shelf's message"),
        ] {
            assert_tap_presses(
                &window,
                &touches,
                pitches,
                (position, Pressed::Nothing),
                &format!("{at}: {what}"),
            );
        }
    }
}

#[test]
fn a_tap_beside_or_between_the_lines_of_the_shelf_grid_presses_its_row_and_no_tile_at_every_profile()
 {
    let library = screens::test_library();

    for profile in PROFILES {
        let (window, app) = screens::draw_roots(
            &library,
            std::slice::from_ref(&library.anime),
            profile,
            &[Action::Right; 6],
        );
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let at = format!("the shelf grid at {}", profile.name);
        let touches = record_touches(&window);
        let pitches = Pitches::of(&window, &tree);
        let area = rows_area(&tree).rect;
        let tiles = places(&tree, &app);
        let (row, line) = (tiles[0].row, tiles[0].rect);
        let next_line = tiles
            .iter()
            .map(|tile| tile.rect)
            .find(|rect| rect.y > line.y + 1.0)
            .expect("the window shows a second line of tiles");
        let margin = theme.get_page_x() / 2.0;

        assert!(next_line.y > line.y + line.height, "{at}: the lines touch");
        for (position, what) in [
            (
                LogicalPosition::new(margin, line.y + line.height / 2.0),
                "the left margin",
            ),
            (
                LogicalPosition::new(area.width - margin, line.y + line.height / 2.0),
                "the right margin",
            ),
            (
                LogicalPosition::new(
                    line.x + line.width / 2.0,
                    line.y + line.height + theme.get_tile_gap() / 2.0,
                ),
                "the gap between two lines",
            ),
        ] {
            assert_tap_presses(
                &window,
                &touches,
                pitches,
                (position, Pressed::Row(row)),
                &format!("{at}: {what}"),
            );
        }
    }
}

#[test]
fn a_drag_reports_each_move_and_its_release_in_pitches_from_the_window_corner_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (app, window, _) = scanned(&library, profile, &[]);
        let tree = ElementTree::read(&window);
        let touches = record_touches(&window);
        let pitches = Pitches::of(&window, &tree);
        let area = rows_area(&tree).rect;
        let tile = places(&tree, &app)[0];
        let heading = tree
            .named("::row-heading")
            .find(|node| node.visible)
            .expect("the window draws a row heading");

        let second = places(&tree, &app)[1];
        let between_tiles = LogicalPosition::new(
            tile.rect.x + tile.rect.width + (second.rect.x - tile.rect.x - tile.rect.width) / 2.0,
            tile.rect.y + tile.rect.height / 2.0,
        );

        for (start, pressed, what) in [
            (middle(tile.rect), Pressed::Tile(&tile), "a tile"),
            (between_tiles, Pressed::Row(tile.row), "a gap between tiles"),
            (middle(heading.rect), Pressed::Nothing, "a heading"),
        ] {
            let sideways = LogicalPosition::new(start.x + pitches.x / 2.0, start.y);
            let down = LogicalPosition::new(sideways.x, start.y + pitches.y * 0.3);
            let above_the_rows_area = LogicalPosition::new(down.x, area.y / 2.0);
            let at = format!("a drag from {what} at {}", profile.name);

            drag(&window, &[start, sideways, down, above_the_rows_area]);

            assert_touches(
                &take(&touches),
                &[
                    pitches.press(start, pressed),
                    pitches.moved(sideways),
                    pitches.moved(down),
                    pitches.moved(above_the_rows_area),
                    Touch::Release,
                ],
                &at,
            );
        }
    }
}

#[test]
fn a_press_reports_a_line_pitch_in_tile_pitches_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (app, window, _) = scanned(&library, profile, &[]);
        let tree = ElementTree::read(&window);
        let touches = record_touches(&window);
        let expected = Pitches::of(&window, &tree).line_pitch();
        let tile = places(&tree, &app)[0];
        let heading = tree
            .named("::row-heading")
            .find(|node| node.visible)
            .expect("the window draws a row heading");

        assert!(
            expected > 1.0,
            "{}: a line pitch of {expected} tile pitches is no taller than a tile pitch is wide",
            profile.name
        );
        for (position, what) in [
            (middle(tile.rect), "a tile"),
            (middle(heading.rect), "a heading"),
        ] {
            let at = format!("a press on {what} at {}", profile.name);
            harness::tap(&window, position);

            let reported = take(&touches);
            let Some(&Touch::Press { line_pitch, .. }) = reported.first() else {
                panic!("{at}: the window reported {reported:?}, no press");
            };
            assert!(
                close(line_pitch, expected),
                "{at}: the window reported a line pitch of {line_pitch} tile pitches, not {expected}"
            );
        }
    }
}

#[test]
fn the_rows_area_holds_a_touch_area_below_its_rows_and_one_over_each_rows_tiles_at_every_profile() {
    let library = screens::test_library();
    let shelves = shelves_with_room_and_a_message(&library);

    for profile in PROFILES {
        let (window, app) = screens::draw_roots(&library, &shelves, profile, &[]);
        let tree = ElementTree::read(&window);
        let area_index = tree
            .nodes
            .iter()
            .position(|node| node.name.ends_with("::rows-area") && node.clips)
            .expect("the window holds the rows area");
        let area = tree.nodes[area_index].rect;
        let at = format!("the shelves of two roots at {}", profile.name);

        let touch_areas: Vec<&Node> = tree
            .nodes
            .iter()
            .enumerate()
            .filter(|(index, node)| {
                node.taps
                    && tree
                        .ancestors(node)
                        .any(|ancestor| ancestor.name.ends_with("::rows-area"))
                    && *index > area_index
            })
            .map(|(_, node)| node)
            .collect();

        assert_eq!(
            touch_areas.len(),
            2,
            "{at}: one area below the rows, one over the row of tiles"
        );
        assert!(
            near(touch_areas[0].rect.x, area.x)
                && near(touch_areas[0].rect.y, area.y)
                && near(touch_areas[0].rect.width, area.width)
                && near(touch_areas[0].rect.height, area.height),
            "{at}: the area below the rows covers {:?}, not the rows area at {area:?}",
            touch_areas[0].rect
        );
        let tiles = places(&tree, &app);
        let line = touch_areas[1].rect;
        assert!(contains(area, line), "{at}: {line:?} lies outside {area:?}");
        assert!(
            near(line.x, area.x) && near(line.width, area.width),
            "{at}: the area over the tiles spans {line:?}, not the rows area's width"
        );
        for tile in &tiles {
            assert!(
                contains(line, tile.rect),
                "{at}: {line:?} misses a tile at {:?}",
                tile.rect
            );
        }
        assert!(
            near(line.height, tiles[0].rect.height),
            "{at}: the area over the tiles is {} high, a tile {}",
            line.height,
            tiles[0].rect.height
        );
    }
}

/// The middle of the first tile of the home screen at `profile`.
fn first_tile_at(library: &TestLibrary, profile: &Profile) -> LogicalPosition {
    let (window, app) = home_screen(library, profile);
    middle(places(&ElementTree::read(&window), &app)[0].rect)
}

#[test]
fn the_rows_take_no_touch_while_the_series_page_or_the_quit_dialog_covers_them_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let position = first_tile_at(&library, profile);
        for state in [State::SeriesPage, State::Quit] {
            let (window, _) = screens::draw(state, &library, profile);
            let touches = record_touches(&window);

            harness::tap(&window, position);

            assert_touches(
                &take(&touches),
                &[],
                &format!("the {} state at {}", state.name(), profile.name),
            );
        }
    }
}

/// Asserts that every home tile, row heading and row message of `tree` lies in the rows area,
/// which clips what it holds, so that none draws outside it.
///
/// Returns how many of them that show the area cuts at an edge; `at` names the render.
fn assert_clipped_by_the_rows_area(tree: &ElementTree, at: &str) -> usize {
    assert!(
        tree.named("::home-tile").next().is_some() && tree.named("::row-heading").next().is_some(),
        "{at}: the window draws no row"
    );
    let area = rows_area(tree).rect;
    let mut cut = 0;
    for name in ["::home-tile", "::row-heading", "::row-message"] {
        for part in tree.named(name) {
            assert!(
                tree.ancestors(part)
                    .any(|ancestor| ancestor.clips && ancestor.name.ends_with("::rows-area")),
                "{at}: the {name} at {:?} lies outside the clipping rows area",
                part.rect
            );
            cut += usize::from(part.visible && !contains(area, part.rect));
        }
    }
    cut
}

#[test]
fn ut39_the_rows_area_holds_every_row_part_midway_through_down_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (mut app, window, models) = scanned(&library, profile, &[]);
        let at = format!("midway through Down from home at {}", profile.name);

        let tree = tree_midway_after(&window, &mut app, &models, |app| {
            screens::press(app, &[Action::Down]);
        });

        let cut = assert_clipped_by_the_rows_area(&tree, &at);
        assert!(cut > 0, "{at}: the rows area cuts no row part");
    }
}

#[test]
fn ut39_the_rows_area_holds_every_row_part_midway_through_a_page_down_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        let (mut app, window, models) = scanned(&library, profile, &[]);
        let at = format!(
            "midway through Page Down in the Anime row at {}",
            profile.name
        );
        let page_x = window.global::<Theme>().get_page_x();

        let tree = tree_midway_after(&window, &mut app, &models, |app| {
            screens::press(app, &[Action::PageDown]);
        });

        assert_clipped_by_the_rows_area(&tree, &at);
        assert_eq!(app.home().rows[0].first, 1, "{at}");
        let slid = places(&tree, &app)[0].rect.x;
        let pitch = Pitches::of(&window, &tree).x;
        assert!(
            slid > page_x + 1.0 && slid < page_x + pitch - 1.0,
            "{at}: the first tile lies at {slid} midway, not between {page_x} and {}",
            page_x + pitch
        );
    }
}

/// The library's `Anime` folder, a missing `SD Card` and the `TV Shows` folder as the roots of an
/// app: the second row holds a message, and the error banner shows.
fn shelves_around_a_missing_one(library: &TestLibrary) -> [PathBuf; 3] {
    [
        library.anime.clone(),
        PathBuf::from(screens::MISSING_SHELF),
        library.folder.join("TV Shows"),
    ]
}

#[test]
fn ut39_the_rows_area_overlaps_neither_the_header_the_banner_nor_the_hint_bar_midway_at_every_profile()
 {
    let library = screens::test_library();
    let roots = shelves_around_a_missing_one(&library);

    for profile in PROFILES {
        let (mut app, videos) = screens::app_over_roots(&library, &roots);
        let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
            app.finish_scan(videos);
        });
        let at = format!(
            "midway through Down past the SD Card row at {}",
            profile.name
        );

        let tree = tree_midway_after(&window, &mut app, &models, |app| {
            screens::press(app, &[Action::Down]);
        });

        assert!(
            app.home().rows[2].tiles.iter().any(|tile| tile.focused),
            "{at}: Down did not reach the TV Shows row"
        );
        assert!(
            tree.named("::row-message").next().is_some(),
            "{at}: the window draws no message"
        );
        let cut = assert_clipped_by_the_rows_area(&tree, &at);
        assert!(cut > 0, "{at}: the rows area cuts no row part");
        let area = rows_area(&tree).rect;
        assert!(area.height > 0.0, "{at}: the rows area is {area:?}");
        for name in ["::header", "::error-banner", "::hint-row"] {
            let bar = tree
                .named(name)
                .find(|node| node.visible)
                .unwrap_or_else(|| panic!("{at}: the window draws no {name}"));
            assert!(
                overlap(area, bar.rect).is_none(),
                "{at}: the rows area at {area:?} overlaps the {name} at {:?}",
                bar.rect
            );
        }
    }
}

/// The series whose first episode a seed plays, oldest first.
const CONTINUE_SERIES: [&str; 8] = [
    "86 Eighty-Six",
    "Attack on Titan",
    "Blue Lock",
    "Chainsaw Man",
    "Cowboy Bebop",
    "Demon Slayer",
    "Dr. Stone",
    "Haikyuu!!",
];

/// A store in which the first episode of each of `CONTINUE_SERIES` is watched, so that Continue
/// watching holds the eight series, the last of the list first.
fn eight_in_continue_watching(library: &TestLibrary) -> Store {
    CONTINUE_SERIES
        .into_iter()
        .fold(Seed::new(&library.videos), |seed, series| {
            seed.watched(&format!("{series} - S01E01"))
        })
        .store
}

#[test]
fn ut39_a_return_from_the_eighth_continue_watching_tile_shows_every_tile_in_its_place_midway_at_every_profile()
 {
    let library = screens::test_library();
    let store = eight_in_continue_watching(&library);

    for profile in PROFILES {
        let mut app = App::new(&library.folder, Some(library.home.path()));
        let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
            app.set_progress(store.clone());
            app.finish_scan(library.videos.clone());
            screens::press(app, &[Action::Right; 7]);
        });
        let at = format!(
            "the return from the eighth Continue watching tile at {}",
            profile.name
        );
        let row = &app.home().rows[0];
        assert_eq!(row.id, RowId::Continue, "{at}");
        assert_eq!(app.selected_name(), CONTINUE_SERIES[0], "{at}");
        assert_eq!(row.first + row.tiles.len(), 8, "{at}: the row's last page");
        assert!(
            row.first > 0 && row.tiles.last().is_some_and(|tile| tile.focused),
            "{at}: the row did not scroll to its last tile"
        );

        let (_, midway, settled) =
            before_midway_and_settled(&window, &mut app, &models, play_and_stop, row_parts);

        let row = &app.home().rows[0];
        assert_eq!(row.id, RowId::Continue, "{at}");
        assert_eq!(app.selected_name(), CONTINUE_SERIES[0], "{at}");
        assert!(
            row.first == 0 && row.tiles[0].focused,
            "{at}: the played series did not move to the row's first tile"
        );
        assert!(!settled.is_empty(), "{at}: no row shows");
        assert_eq!(midway, settled, "{at}: a tile slides into its place");
    }
}

#[test]
fn ut41_the_focused_rows_heading_starts_a_section_gap_below_the_header_at_every_profile() {
    let library = screens::test_library();

    for profile in PROFILES {
        for state in [
            State::Home,
            State::HomeFilms,
            State::HomeEnd,
            State::OneShelf,
        ] {
            let (window, app) = screens::draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let at = format!("the {} state at {}", state.name(), profile.name);

            let home = app.home();
            let row = home
                .rows
                .iter()
                .find(|row| row.tiles.iter().any(|tile| tile.focused))
                .unwrap_or_else(|| panic!("{at}: no row holds the focused tile"));
            let heading = shown_text(&tree, "::row-heading", &row.heading, &at);

            let top = rows_area_top(&window, &tree);
            assert!(
                near(heading.rect.y, top),
                "{at}: the heading of the {:?} row lies at {}, not at {top}",
                row.heading,
                heading.rect.y
            );
        }
    }
}

#[test]
fn ut41_the_focused_line_of_the_shelf_grid_starts_a_section_gap_below_the_header_at_every_profile()
{
    let library = screens::test_library();

    for profile in PROFILES {
        let (window, app) = screens::draw(State::OneShelfLine2, &library, profile);
        let tree = ElementTree::read(&window);
        let at = format!("the one-shelf-line-2 state at {}", profile.name);

        let home = app.home();
        assert!(
            home.rows[0].first > 0,
            "{at}: the shelf grid still shows its first line"
        );
        let focused = places(&tree, &app)
            .into_iter()
            .find(|place| home.rows[place.row].tiles[place.tile].focused)
            .unwrap_or_else(|| panic!("{at}: the window draws no focused tile"));

        let top = rows_area_top(&window, &tree);
        assert!(
            near(focused.rect.y, top),
            "{at}: the focused tile lies at {}, not at {top}",
            focused.rect.y
        );
    }
}

#[test]
fn ut41_empty_rows_before_the_first_shelf_take_the_top_and_leave_its_first_tile_whole_at_every_profile()
 {
    let library = screens::test_library();
    let roots = [screens::empty_shelf(&library), library.anime.clone()];

    for profile in PROFILES {
        let (window, app) = screens::draw_roots(&library, &roots, profile, &[]);
        let tree = ElementTree::read(&window);
        let at = format!("an empty root before the Anime folder at {}", profile.name);

        let home = app.home();
        assert!(
            home.rows.iter().all(|row| row.id != RowId::Continue),
            "{at}: the home screen holds a Continue watching row"
        );
        let (empty, anime) = (&home.rows[0], &home.rows[1]);
        assert!(
            empty.tiles.is_empty() && !empty.message.is_empty(),
            "{at}: the first row is not empty"
        );
        assert_eq!(anime.heading, "Anime", "{at}");
        assert!(anime.tiles[0].focused, "{at}: Anime's first tile");
        let heading = shown_text(&tree, "::row-heading", &empty.heading, &at);
        let top = rows_area_top(&window, &tree);
        assert!(
            near(heading.rect.y, top),
            "{at}: the empty row's heading lies at {}, not at {top}",
            heading.rect.y
        );
        let tile = places(&tree, &app)
            .into_iter()
            .find(|place| (place.row, place.tile) == (1, 0))
            .unwrap_or_else(|| panic!("{at}: the window draws no first tile of Anime"));
        let grown = scaled_about_centre(tile.rect, window.global::<Theme>().get_focus_scale());
        let area = rows_area(&tree).rect;
        assert!(
            contains(area, grown),
            "{at}: the focused tile at {grown:?} lies outside the rows area at {area:?}"
        );
    }
}

/// The home screen of the test library at `profile`, focused on Akira, under the error banner of
/// its playback when `failed`, with the models that the window shows.
fn home_on_akira(
    library: &TestLibrary,
    profile: &Profile,
    failed: bool,
) -> (App, AppWindow, ui::BrowseModels) {
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
        app.finish_scan(library.videos.clone());
        screens::select_series(app, "Akira");
        if failed {
            screens::press(app, &[Action::Confirm]);
            let _ = app.playback_failed("loading failed");
        }
    });
    assert_eq!(
        app.error().is_some(),
        failed,
        "the error banner at {}",
        profile.name
    );
    (app, window, models)
}

#[test]
fn the_browse_layout_holds_still_as_the_focus_moves_between_tiles_under_the_error_banner_at_every_profile()
 {
    let library = screens::test_library();

    for profile in PROFILES {
        let (mut app, window, models) = home_on_akira(&library, profile, true);
        let at = format!("the home screen under the error banner at {}", profile.name);
        let on_akira = window.get_browse_layout();
        assert!(
            on_akira.rows_with_pills < on_akira.rows,
            "{at}: a pill line takes no card row, {on_akira:?}"
        );

        for name in [screens::ATTACK_ON_TITAN, "葬送のフリーレン"] {
            screens::select_series(&mut app, name);
            ui::sync(&window, &app, &models);
            assert_eq!(window.get_browse_layout(), on_akira, "{at}, {name} focused");
        }
    }
}

#[test]
fn the_browse_layout_holds_the_card_rows_of_a_page_with_pills_and_of_one_without_at_every_profile()
{
    let library = screens::test_library();

    for profile in PROFILES {
        for failed in [false, true] {
            let (mut app, window, models) = home_on_akira(&library, profile, failed);
            let layout = window.get_browse_layout();

            for (name, rows) in [
                (screens::ATTACK_ON_TITAN, layout.rows_with_pills),
                ("One Piece", layout.rows),
            ] {
                let at = format!(
                    "{name}'s page, the error banner {failed}, at {}",
                    profile.name
                );
                screens::select_series(&mut app, name);
                screens::press(&mut app, &[Action::Confirm]);
                ui::sync(&window, &app, &models);

                assert_eq!(app.pills().is_empty(), name == "One Piece", "{at}");
                assert_eq!(window.get_grid_rows(), rows, "{at}");
                screens::press(&mut app, &[Action::Back]);
            }
        }
    }
}
