//! The browse screen of `specs/005-browse-screen.md`, drawn from the test library.

use shuriken::app::App;
use shuriken::app::browse::Zone;
use xtask::profiles::profile;

use crate::harness;
use crate::layout::assert_layout;
use crate::reference::assert_matches_reference;
use crate::screens::{self, State};
use crate::tree::ElementTree;

#[test]
fn the_series_row_draws_correctly_at_tv_1080() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    app.finish_scan(library.videos);
    let window = screens::browse(&mut app, tv_1080, |_| {});
    let image = harness::snapshot(&window);
    let tree = ElementTree::read(&window);

    let hints: Vec<_> = app
        .hints()
        .iter()
        .flat_map(|hint| [hint.glyph, hint.label])
        .collect();
    assert!(!hints.is_empty(), "the series row shows no hints");
    assert_layout(&tree, tv_1080, "series", &hints, &[]);
    assert_matches_reference(&image, tv_1080, "series");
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
}

/// The name of the selected season, while a series is selected.
fn season_name(app: &App) -> Option<&str> {
    let series = app.shows()?.series.get(app.selected_series()?)?;
    let season = series.seasons.get(app.selected_season()?)?;
    Some(&season.name)
}

#[test]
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
        };
        assert_eq!(shown, expected, "the {name} state at tv-1080");
    }
}
