//! The browse screen of `specs/005-browse-screen.md`, drawn from the test library.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use shuriken::app::browse::{QuitChoice, Zone};
use shuriken::app::{Action, App};
use shuriken::library::Video;
use shuriken::ui::{AppWindow, Theme};
use slint::{ComponentHandle, LogicalPosition, Model};
use xtask::profiles::{PROFILES, Profile, profile};

use crate::harness;
use crate::layout::{
    Check, FocusGrowth, REFERENCE_HEIGHT, TOLERANCE, assert_layout, check_layout, near,
};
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

/// Elements that scrolling may cut: tiles at the ends of a home row and pills at the ends of
/// the pill line (`specs/005-browse-screen.md`, Fit rules).
const CUT_BY_SCROLLING: [&str; 2] = ["::home-tile", "::season-pill"];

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
    assert_fits(name, window, app, profile, also_must_fit);
    assert_matches_reference(&image, profile, name);
}

/// Runs the layout checks of `check_drawn` on `window`, which `app` drew at `profile` as the
/// screen `name`.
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
}

/// Draws `state` at every profile, runs every layout check with the fit rules of
/// `specs/005-browse-screen.md`, and compares the render with its recorded pixel hash (UT-1 and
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
            (State::Series, false),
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
            "series",
            Shown {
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
            "series-page",
            Shown {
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
            "last-page",
            Shown {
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
            "scanning",
            Shown {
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
            "failed",
            Shown {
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
            "quit",
            Shown {
                zone: Some(Zone::Series),
                series: "86 Eighty-Six",
                season: None,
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
                position: None,
                message: Some("No videos were found in ~/.cache/shuriken-demo"),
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
        let position = app.position();
        let message = app.message();
        let shown = Shown {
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
    window.on_home_press(move |_, _, _, _, _| home_press());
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
