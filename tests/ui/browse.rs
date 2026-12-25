//! The browse screen of `specs/005-browse-screen.md`, drawn from the test library.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use shuriken::app::browse::{QuitChoice, Zone};
use shuriken::app::{Action, App};
use shuriken::library::Video;
use shuriken::ui::{AppWindow, Theme};
use slint::{ComponentHandle, LogicalPosition};
use xtask::profiles::{PROFILES, Profile, profile};

use crate::harness;
use crate::layout::{Check, FocusGrowth, REFERENCE_HEIGHT, TOLERANCE, assert_layout, check_layout};
use crate::playback::{centre, same_point};
use crate::reference::assert_matches_reference;
use crate::screens::{self, State};
use crate::tree::{ElementTree, Node};

/// How far the focused item's shadow reaches on `window`, from its `Theme`, and the grid area
/// that may cut it (`specs/015-steady-grid.md`, UI tests).
fn focus_growth(window: &AppWindow) -> FocusGrowth {
    let theme = window.global::<Theme>();
    FocusGrowth {
        blur: theme.get_focus_shadow_blur(),
        y: theme.get_focus_shadow_y(),
        shadow_cut_by: Some("::grid-area"),
    }
}

/// Elements that scrolling may cut: tiles at the ends of the series row and pills at the ends of
/// the pill line (`specs/005-browse-screen.md`, Fit rules).
const CUT_BY_SCROLLING: [&str; 2] = ["::series-tile", "::season-pill"];

/// The texts `app` hands the browse screen that must fit whole (`specs/005-browse-screen.md`, Fit
/// rules): the hint glyphs and labels, the grid position, ` · <n> series` and the wordmark.
fn must_fit_of(app: &App) -> Vec<String> {
    app.hints()
        .iter()
        .flat_map(|hint| [hint.glyph, hint.label])
        .map(String::from)
        .chain(app.position())
        .chain(app.header_count())
        .chain(["Shuriken".into()])
        .collect()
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
/// `specs/005-browse-screen.md` and `also_must_fit`, and compares the render with the recorded
/// pixel hash of `name`.
pub(crate) fn check_drawn(
    name: &str,
    window: &AppWindow,
    app: &App,
    profile: &Profile,
    also_must_fit: &[String],
) {
    let image = harness::snapshot(window);
    harness::assert_no_size_limits(window, profile, name);
    let tree = ElementTree::read(window);

    let drawn = must_fit_as_drawn(&tree);
    let shown_pill = app.pills().into_iter().find(|pill| pill.selected);
    if let Some(pill) = shown_pill {
        assert!(
            drawn.contains(&pill.name),
            "the {name} state at {} shows no selected pill {:?}: {drawn:?}",
            profile.name,
            pill.name
        );
    }
    let texts: Vec<_> = must_fit_of(app)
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
        focus_growth(window),
    );
    assert_matches_reference(&image, profile, name);
}

/// Draws `state` at every profile, runs every layout check with the fit rules of
/// `specs/005-browse-screen.md`, and compares the render with its recorded pixel hash (UT-1).
fn check_state(state: State) {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = screens::draw(state, &library, profile);
        check_drawn(state.name(), &window, &app, profile, &[]);
    }
}

#[test]
fn ut1_series() {
    check_state(State::Series);
}

#[test]
fn ut1_seasons() {
    check_state(State::Seasons);
}

#[test]
fn ut1_seasons_grid() {
    check_state(State::SeasonsGrid);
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
fn ut1_last_page() {
    check_state(State::LastPage);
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
fn ut1_failed() {
    check_state(State::Failed);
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
fn ut15_quit() {
    check_quit_state(State::Quit);
}

#[test]
fn ut15_quit_empty() {
    check_quit_state(State::QuitEmpty);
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

fn shown_in_series_row(tree: &ElementTree) -> Vec<&Node> {
    tree.nodes
        .iter()
        .filter(|node| {
            node.visible
                && tree
                    .ancestors(node)
                    .any(|ancestor| ancestor.name.ends_with("::series-row"))
        })
        .collect()
}

#[test]
fn the_series_row_hides_once_the_page_scrolls_it_off() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();

    let (window, app) = screens::draw(State::Series, &library, tv_1080);
    let first_tile = &app.tiles()[0].name;
    let tree = ElementTree::read(&window);
    assert!(
        shown_in_series_row(&tree)
            .iter()
            .any(|node| node.text.as_ref() == Some(first_tile)),
        "the focused series row does not show {first_tile:?}"
    );

    for state in [State::SeasonsGrid, State::LongSeason] {
        let (window, app) = screens::draw(state, &library, tv_1080);
        assert_eq!(app.zone(), Some(Zone::Grid), "the {} state", state.name());
        let tree = ElementTree::read(&window);
        let shown = shown_in_series_row(&tree);
        assert!(
            shown.is_empty(),
            "the {} state shows the scrolled-off series row: {shown:#?}",
            state.name()
        );
    }
}

#[test]
fn the_series_row_shows_while_the_page_scrolls_it_off() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let (window, _) = screens::draw(State::Seasons, &library, tv_1080);
    // Reading the tree evaluates the scroll, so the change below animates from it.
    let before = ElementTree::read(&window);
    assert!(
        !shown_in_series_row(&before).is_empty(),
        "the series row is hidden before the grid has focus"
    );

    window.set_grid_focused(true);
    harness::advance_animations(screens::focus_duration(&window) / 2);
    let midway = ElementTree::read(&window);
    assert!(
        !shown_in_series_row(&midway).is_empty(),
        "the series row hides before the page has scrolled it off"
    );

    harness::finish_animations();
    let after = ElementTree::read(&window);
    assert!(
        shown_in_series_row(&after).is_empty(),
        "the series row shows after the page has scrolled it off"
    );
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
        focus_growth(&window),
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

/// The selected series' line while the grid has focus, with the pills beside the name.
struct NameLine {
    /// The width of the line.
    line: f32,
    /// The series name as drawn.
    name: Node,
    /// The width the name needs to show whole.
    natural: f32,
    /// The width the pills need on one line.
    pills: f32,
}

/// The name line of a series named `series` with 12 season folders, its grid focused, at
/// `tv-1080`.
fn name_line_beside_twelve_pills(series: &str) -> NameLine {
    let tv_1080 = profile("tv-1080").unwrap();
    let root = Path::new("/media");
    let videos: Vec<_> = (1..=12)
        .map(|season| {
            let path = root.join(format!("{series}/Season {season}/Episode 01.mkv"));
            Video::new(root, path, 1_400_000_000)
        })
        .collect();
    let mut app = App::new(root, None);
    let window = screens::browse(&mut app, tv_1080, |app| {
        app.finish_scan(videos);
        for action in [Action::Down, Action::Down] {
            let _ = app.handle(action);
        }
    });
    assert_eq!(app.zone(), Some(Zone::Grid));
    assert_eq!(app.pills().len(), 12);
    let tree = ElementTree::read(&window);

    let only = |suffix| {
        let nodes: Vec<_> = tree.named(suffix).collect();
        assert_eq!(nodes.len(), 1, "one element named {suffix}: {nodes:#?}");
        nodes[0]
    };
    let name = only("::name");
    NameLine {
        line: only("::selected").rect.width,
        name: name.clone(),
        natural: name
            .natural_size
            .expect("the series name has a natural size")
            .width,
        pills: only("::pill-line").rect.width,
    }
}

#[test]
fn a_long_series_name_keeps_a_third_of_the_line() {
    let series = ["A series name far too long for its line"; 4].join(" ");
    let NameLine {
        line,
        name,
        natural,
        pills,
    } = name_line_beside_twelve_pills(&series);

    assert!(natural > line / 3.0, "the name is short: {name:?}");
    assert!(pills > line * 2.0 / 3.0, "the pills are few: {pills}");
    assert!(
        name.rect.width >= line / 3.0 - TOLERANCE,
        "the name is less than a third of its {line} px line: {name:?}"
    );
    assert!(
        name.rect.width <= line / 3.0 + TOLERANCE,
        "the name keeps room the pills need on its {line} px line: {name:?}"
    );
}

#[test]
fn a_short_series_name_stays_whole_beside_many_pills() {
    let NameLine {
        line,
        name,
        natural,
        pills,
    } = name_line_beside_twelve_pills("Bleach");

    assert!(natural < line / 3.0, "the name is long: {name:?}");
    assert!(
        pills > line - natural,
        "the pills fit beside the name: {pills}"
    );
    assert!(
        (name.rect.width - natural).abs() <= TOLERANCE,
        "the name is not drawn at the {natural} px it needs on its {line} px line: {name:?}"
    );
}

#[test]
fn ut2_no_browse_text_splits_a_word() {
    let library = screens::test_library();
    for profile_name in ["deck-lcd", "tv-1080"] {
        let profile = profile(profile_name).unwrap();
        for state in [State::Series, State::LastPage] {
            let (window, _) = screens::draw(state, &library, profile);
            let tree = ElementTree::read(&window);

            let split: Vec<_> = check_layout(&tree, &[], &[], focus_growth(&window))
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

#[test]
fn a_tile_name_wraps_to_three_lines_and_a_card_title_to_two_while_their_words_fit() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let series = "A series name of short words that fills more than three lines of its tile";
    let title = "A title of short words that fills more than two lines of its episode card";
    let word = "Electroencephalographs";
    let videos = [title, word].map(|file_name| {
        let path = library.folder.join(format!("{series}/{file_name}.mkv"));
        Video::new(&library.folder, path, 1_400_000_000)
    });
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = screens::browse(&mut app, tv_1080, |app| {
        app.finish_scan([library.videos.clone(), videos.into()].concat());
        screens::select_series(app, series);
    });
    let tree = ElementTree::read(&window);

    // The selected series' `::name` holds the series name too, on one line.
    let shown = |text: &str| -> &Node {
        tree.nodes
            .iter()
            .find(|node| {
                node.visible && !node.name.ends_with("::name") && node.text.as_deref() == Some(text)
            })
            .unwrap_or_else(|| panic!("no visible tile or card holds {text:?}"))
    };
    let (name, title, word) = (shown(series), shown(title), shown(word));
    let longest_word = word.longest_word.expect("a text has a longest word");
    let card_width = tree.nodes[word.parent.expect("a card title has a parent")]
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

/// What the browse screen shows of a state, as its `App` reports it.
#[derive(Debug, PartialEq)]
struct Shown<'a> {
    zone: Option<Zone>,
    series: &'a str,
    season: Option<&'a str>,
    first_tile: Option<&'a str>,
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
            "series",
            Shown {
                zone: Some(Zone::Series),
                series: "86 Eighty-Six",
                season: Some("Episodes"),
                first_tile: Some("86 Eighty-Six"),
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "seasons",
            Shown {
                zone: Some(Zone::Seasons),
                series: "Attack on Titan",
                season: Some("Season 1"),
                first_tile: Some("86 Eighty-Six"),
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "seasons-grid",
            Shown {
                zone: Some(Zone::Grid),
                series: "Attack on Titan",
                season: Some("Season 1"),
                first_tile: Some("86 Eighty-Six"),
                position: Some("1 of 2"),
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "many-seasons",
            Shown {
                zone: Some(Zone::Seasons),
                series: "Pokémon",
                season: Some("Season 12"),
                first_tile: Some("Mushoku Tensei"),
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "long-season",
            Shown {
                zone: Some(Zone::Grid),
                series: "One Piece",
                season: Some("Season 1"),
                first_tile: Some("Jujutsu Kaisen"),
                position: Some("13 of 52"),
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "last-page",
            Shown {
                zone: Some(Zone::Series),
                series: "葬送のフリーレン",
                season: Some("Episodes"),
                first_tile: Some("Steins;Gate"),
                position: None,
                message: None,
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "scanning",
            Shown {
                zone: None,
                series: "",
                season: None,
                first_tile: None,
                position: None,
                message: Some("Scanning ~/Videos/Anime…"),
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "empty",
            Shown {
                zone: None,
                series: "",
                season: None,
                first_tile: None,
                position: None,
                message: Some("No videos were found in ~/Videos/Anime"),
                error: None,
                quit_dialog: None,
            },
        ),
        (
            "failed",
            Shown {
                zone: Some(Zone::Series),
                series: "Attack on Titan",
                season: Some("Season 1"),
                first_tile: Some("86 Eighty-Six"),
                position: None,
                message: None,
                error: Some(
                    "Could not play Attack on Titan - S01E01 - To You, in 2000 Years.mkv: \
                     loading failed",
                ),
                quit_dialog: None,
            },
        ),
        (
            "quit",
            Shown {
                zone: Some(Zone::Series),
                series: "86 Eighty-Six",
                season: Some("Episodes"),
                first_tile: Some("86 Eighty-Six"),
                position: None,
                message: None,
                error: None,
                quit_dialog: Some(QuitChoice::Cancel),
            },
        ),
        (
            "quit-empty",
            Shown {
                zone: None,
                series: "",
                season: None,
                first_tile: None,
                position: None,
                message: Some("No videos were found in ~/Videos/Anime"),
                error: None,
                quit_dialog: Some(QuitChoice::Quit),
            },
        ),
    ];
    assert_eq!(
        State::ALL.map(State::name),
        spec_table.each_ref().map(|(name, _)| *name)
    );

    for (state, (name, expected)) in State::ALL.into_iter().zip(spec_table) {
        let (_, app) = screens::draw(state, &library, tv_1080);
        let tiles = app.tiles();
        let position = app.position();
        let message = app.message();
        let shown = Shown {
            zone: app.zone(),
            series: app.selected_name(),
            season: season_name(&app),
            first_tile: tiles.first().map(|tile| tile.name.as_str()),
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
        let (window, _) = screens::draw(State::Quit, &library, profile);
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
        let small: Vec<_> = check_layout(&tree, &[], &[], focus_growth(&window))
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
    /// Taps, presses and releases that reached the series row, the pills or the grid.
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
    let tiles_press = browse.clone();
    window.on_tiles_press(move |_, _| tiles_press());
    window.on_tiles_release(browse.clone());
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
            .named("::series-tile")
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
