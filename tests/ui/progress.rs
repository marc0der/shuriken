//! The watch progress states of `specs/007-watch-progress.md` (UT-13), drawn through the testable
//! core with progress seeded before the scan.

use shuriken::app::browse::Zone;
use shuriken::app::{Action, App};
use shuriken::library::Video;
use shuriken::progress::{self, Entry, Store};
use shuriken::ui::{AppWindow, Theme};
use slint::ComponentHandle;
use xtask::profiles::{PROFILES, Profile, profile};

use crate::browse::{check_drawn, season_name};
use crate::layout::{TOLERANCE, contains};
use crate::rows::home_tiles;
use crate::screens::{self, TestLibrary, press, select_series};
use crate::tree::{ElementTree, Node};

const ONE_PIECE: &str = "One Piece";
const POKEMON: &str = "Pokémon";
const FRIEREN: &str = "葬送のフリーレン";
const SLIME: &str = "That Time I Got Reincarnated as a Slime";
/// A series that exists in this module only: its file names hold no episode number, and sort in
/// the order of its episodes.
const SHORT_FILMS: &str = "Short Films";
const SHORT_FILM_TITLES: [&str; 6] = [
    "Dockside Dawn",
    "Empty Platform",
    "Fog Over the Bay",
    "Glass Lanterns",
    "Harbour Lights",
    "Paper Boats",
];

/// The Unix time in milliseconds at which a seed plays its first episode.
const SEED_CLOCK_MS: u64 = 1_800_000_000_000;
/// The length in seconds of an episode a seed plays through.
const EPISODE_SECONDS: u32 = 1420;
/// Where a seed stops an unfinished episode: 40 % of `EPISODE_SECONDS`.
const UNFINISHED_SECONDS: u32 = 568;

/// A state of the home screen or the series page with watch progress that Layer A draws
/// (`specs/026-home-screen.md`, "UI tests", "States", and `specs/007-watch-progress.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProgressState {
    HomeContinue,
    HomeLabels,
    HomeFilmProgress,
    Grid,
    FocusedWatched,
    NoOverline,
}

impl ProgressState {
    /// Every state, in the order of the spec's table.
    const ALL: [Self; 6] = [
        Self::HomeContinue,
        Self::HomeLabels,
        Self::HomeFilmProgress,
        Self::Grid,
        Self::FocusedWatched,
        Self::NoOverline,
    ];

    /// The state's name in the spec's table, such as `progress-grid`.
    fn name(self) -> &'static str {
        match self {
            Self::HomeContinue => "home-continue",
            Self::HomeLabels => "home-labels",
            Self::HomeFilmProgress => "home-film-progress",
            Self::Grid => "progress-grid",
            Self::FocusedWatched => "progress-focused-watched",
            Self::NoOverline => "progress-no-overline",
        }
    }

    /// The videos the state scans: the test library's, and for `NoOverline` a series of
    /// unnumbered episodes besides.
    fn videos(self, library: &TestLibrary) -> Vec<Video> {
        let mut videos = library.videos.clone();
        if self == Self::NoOverline {
            videos.extend(short_films(library));
        }
        videos
    }

    /// What the store holds when the state's scan finishes.
    fn seed(self, videos: &[Video]) -> Store {
        let seed = Seed::new(videos);
        match self {
            Self::HomeContinue | Self::HomeLabels | Self::HomeFilmProgress => seed
                .watched("ぼっち・ざ・ろっく！ 第1話")
                // The long-named episode sorts last, so playing it last wraps Slime's next up.
                .watched("Slime - S01E02")
                .watched("Slime and Then Somehow")
                .watched_for("Perfect Blue", 4890)
                .watched("Steins.Gate.S01E01")
                .watched("Vinland Saga - S01E01")
                .watched("Vinland Saga - S01E02")
                .rewatch_stopped("Tokyo Godfathers", 4200, 5540)
                .stopped("Paprika", 5400, 10_790)
                .watched("S11E01"),
            Self::Grid | Self::FocusedWatched => seed
                .watched("One Piece - S01E01")
                .rewatch_stopped("One Piece - S01E02", 710, EPISODE_SECONDS)
                .watched("One Piece - S01E03")
                .watched("One Piece - S01E04")
                .stopped("One Piece - S01E05", UNFINISHED_SECONDS, EPISODE_SECONDS),
            Self::NoOverline => seed
                .watched("Dockside Dawn")
                .watched("Empty Platform")
                .stopped("Fog Over the Bay", UNFINISHED_SECONDS, EPISODE_SECONDS),
        }
        .store
    }

    /// Brings `app`, which has finished its scan, into this state.
    fn drive(self, app: &mut App) {
        match self {
            Self::HomeContinue => {}
            Self::HomeLabels => select_series(app, FRIEREN),
            Self::HomeFilmProgress => {
                select_series(app, "Tokyo Godfathers");
                select_series(app, "Paprika");
            }
            Self::Grid => {
                select_series(app, ONE_PIECE);
                press(app, &[Action::Confirm]);
            }
            Self::FocusedWatched => {
                select_series(app, ONE_PIECE);
                press(app, &[Action::Confirm, Action::Up, Action::Right]);
            }
            Self::NoOverline => {
                select_series(app, SHORT_FILMS);
                press(app, &[Action::Confirm]);
            }
        }
    }
}

/// `SHORT_FILMS`' episodes, which exist only as scan results, in the anime folder of `library`.
fn short_films(library: &TestLibrary) -> Vec<Video> {
    let sizes = [
        412_000_000,
        655_000_000,
        380_000_000,
        701_000_000,
        529_000_000,
        468_000_000,
    ];
    SHORT_FILM_TITLES
        .into_iter()
        .zip(sizes)
        .map(|(title, size)| library.anime_video(&format!("{SHORT_FILMS}/{title}.mkv"), size))
        .collect()
}

#[test]
fn the_short_films_lie_in_the_anime_folder() {
    let library = screens::test_library_with_a_shelf();

    let films = short_films(&library);

    assert_eq!(films.len(), SHORT_FILM_TITLES.len());
    for film in &films {
        screens::assert_in_the_shelf(&library, film);
    }
}

/// A store being filled with the episodes a state has played, oldest first.
pub(crate) struct Seed<'a> {
    videos: &'a [Video],
    pub store: Store,
}

impl<'a> Seed<'a> {
    pub(crate) fn new(videos: &'a [Video]) -> Self {
        Self {
            videos,
            store: Store::default(),
        }
    }

    /// Plays the one episode whose key holds `name`, after every episode played so far, then
    /// lets `change` record how it stopped.
    fn play(mut self, name: &str, change: impl FnOnce(&mut Entry)) -> Self {
        let keys: Vec<_> = self
            .videos
            .iter()
            .map(progress::key)
            .filter(|key| key.contains(name))
            .collect();
        let [key] = keys.as_slice() else {
            panic!("{} episodes hold {name:?}: {keys:?}", keys.len());
        };
        let stamp = self.store.next_stamp(SEED_CLOCK_MS);
        let entry = self.store.entry_mut(key);
        entry.last_played = Some(stamp);
        change(entry);
        self
    }

    /// Plays the episode to the end.
    pub(crate) fn watched(self, name: &str) -> Self {
        self.watched_for(name, EPISODE_SECONDS)
    }

    /// Plays the episode, `duration` seconds long, to the end.
    fn watched_for(self, name: &str, duration: u32) -> Self {
        self.play(name, |entry| {
            entry.watched = true;
            entry.duration = Some(duration);
        })
    }

    /// Stops the episode at `position` of `duration` seconds.
    fn stopped(self, name: &str, position: u32, duration: u32) -> Self {
        self.play(name, |entry| {
            entry.position = Some(position);
            entry.duration = Some(duration);
        })
    }

    /// Stops a rewatch of the episode at `position` of `duration` seconds.
    fn rewatch_stopped(self, name: &str, position: u32, duration: u32) -> Self {
        self.play(name, |entry| {
            entry.watched = true;
            entry.position = Some(position);
            entry.duration = Some(duration);
        })
    }
}

/// `state` drawn from `library` at `profile`, and the `App` that drove it.
fn draw(state: ProgressState, library: &TestLibrary, profile: &Profile) -> (AppWindow, App) {
    let videos = state.videos(library);
    let store = state.seed(&videos);
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = screens::browse(&mut app, profile, |app| {
        app.set_progress(store);
        app.finish_scan(videos);
        state.drive(app);
    });
    (window, app)
}

/// Draws `state` at every profile, runs every layout check with the fit rules of
/// `specs/005-browse-screen.md` and `specs/026-home-screen.md`, and compares the render with its
/// recorded pixel hash (UT-13).
fn check_state(state: ProgressState) {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = draw(state, &library, profile);
        check_drawn(state.name(), &window, &app, profile, &[]);
    }
}

#[test]
fn ut38_home_continue() {
    check_state(ProgressState::HomeContinue);
}

#[test]
fn ut38_home_labels() {
    check_state(ProgressState::HomeLabels);
}

#[test]
fn ut38_home_film_progress() {
    check_state(ProgressState::HomeFilmProgress);
}

#[test]
fn ut13_progress_grid() {
    check_state(ProgressState::Grid);
}

#[test]
fn ut13_progress_focused_watched() {
    check_state(ProgressState::FocusedWatched);
}

#[test]
fn ut13_progress_no_overline() {
    check_state(ProgressState::NoOverline);
}

/// A tile as the home screen shows it: its name, its label, whether a check goes before the label,
/// and the share of its bar's rail that its fill covers in percent when it has a bar.
#[derive(Debug, PartialEq)]
struct TileShown<'a> {
    name: &'a str,
    label: &'a str,
    watched: bool,
    percent: Option<u32>,
}

const fn tile<'a>(
    name: &'a str,
    label: &'a str,
    watched: bool,
    percent: Option<u32>,
) -> TileShown<'a> {
    TileShown {
        name,
        label,
        watched,
        percent,
    }
}

/// A card as the grid shows it: whether it is watched, the share of its rail's width its bar fills
/// in percent when it has one, and whether it has focus.
#[derive(Debug, PartialEq)]
struct CardShown {
    watched: bool,
    percent: Option<u32>,
    focused: bool,
}

const fn card(watched: bool, percent: Option<u32>, focused: bool) -> CardShown {
    CardShown {
        watched,
        percent,
        focused,
    }
}

/// What a progress state shows, as its `App` reports it.
#[derive(Debug, PartialEq)]
struct Shown<'a> {
    zone: Option<Zone>,
    series: &'a str,
    season: Option<&'a str>,
    first_row: usize,
    /// Every tile of the focused row, for the states whose row the spec table spells out.
    tiles: Option<Vec<TileShown<'a>>>,
    /// The first visible cards, from the first row shown.
    cards: Vec<CardShown>,
    hints: Vec<String>,
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "debt: a named helper that rounds a share to a whole percent and clamps it"
)]
#[expect(
    clippy::too_many_lines,
    reason = "walks the spec's state table row by row"
)]
fn progress_states_match_the_spec_table() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let series_row_hints = ["A Open", "LB RB Page", "B Quit"].map(String::from);
    let continue_hints = ["A Play", "LB RB Page", "B Quit"].map(String::from);
    let film_hints = ["A Play", "LB RB Page", "X Watched", "B Quit"].map(String::from);
    let watched_hints = ["A Play", "LB RB Page", "X Watched", "B Back"].map(String::from);
    let unwatched_hints = ["A Play", "LB RB Page", "X Unwatched", "B Back"].map(String::from);
    let spec_table = [
        (
            "home-continue",
            Shown {
                zone: Some(Zone::Series),
                series: POKEMON,
                season: None,
                first_row: 0,
                tiles: Some(vec![
                    tile(POKEMON, "S12, E1", false, None),
                    tile("Paprika", "2006", false, Some(50)),
                    tile("Tokyo Godfathers", "2003", true, Some(76)),
                    tile("Vinland Saga", "S2, E1", false, None),
                    tile("Steins;Gate", "S1, E2", false, None),
                    tile("ぼっち・ざ・ろっく！", "Up next", false, None),
                ]),
                cards: vec![],
                hints: continue_hints.to_vec(),
            },
        ),
        (
            "home-labels",
            Shown {
                zone: Some(Zone::Series),
                series: FRIEREN,
                season: None,
                first_row: 0,
                tiles: Some(vec![
                    tile("Spy x Family", "2 episodes", false, None),
                    tile("Steins;Gate", "S1, E2", false, None),
                    tile(SLIME, "Watched", true, None),
                    tile("Vinland Saga", "S2, E1", false, None),
                    tile("ぼっち・ざ・ろっく！", "Up next", false, None),
                    tile(FRIEREN, "2 episodes", false, None),
                ]),
                cards: vec![],
                hints: series_row_hints.to_vec(),
            },
        ),
        (
            "home-film-progress",
            Shown {
                zone: Some(Zone::Series),
                series: "Paprika",
                season: None,
                first_row: 0,
                tiles: Some(vec![
                    tile("Amélie", "2001", false, None),
                    tile("My Neighbor Totoro", "1988", false, None),
                    tile("Paprika", "2006", false, Some(50)),
                    tile("Perfect Blue", "1997", true, Some(100)),
                    tile("Spirited Away", "2001", false, None),
                    tile("Tokyo Godfathers", "2003", true, Some(76)),
                ]),
                cards: vec![],
                hints: film_hints.to_vec(),
            },
        ),
        (
            "progress-grid",
            Shown {
                zone: Some(Zone::Grid),
                series: ONE_PIECE,
                season: Some("Season 1"),
                first_row: 1,
                tiles: None,
                cards: vec![
                    card(false, Some(40), true),
                    card(false, None, false),
                    card(false, None, false),
                    card(false, None, false),
                    card(false, None, false),
                ],
                hints: watched_hints.to_vec(),
            },
        ),
        (
            "progress-focused-watched",
            Shown {
                zone: Some(Zone::Grid),
                series: ONE_PIECE,
                season: Some("Season 1"),
                first_row: 0,
                tiles: None,
                cards: vec![
                    card(true, Some(100), false),
                    card(true, Some(50), true),
                    card(true, Some(100), false),
                    card(true, Some(100), false),
                    card(false, Some(40), false),
                    card(false, None, false),
                ],
                hints: unwatched_hints.to_vec(),
            },
        ),
        (
            "progress-no-overline",
            Shown {
                zone: Some(Zone::Grid),
                series: SHORT_FILMS,
                season: Some("Episodes"),
                first_row: 0,
                tiles: None,
                cards: vec![
                    card(true, Some(100), false),
                    card(true, Some(100), false),
                    card(false, Some(40), true),
                    card(false, None, false),
                    card(false, None, false),
                    card(false, None, false),
                ],
                hints: watched_hints.to_vec(),
            },
        ),
    ];
    assert_eq!(
        ProgressState::ALL.map(ProgressState::name),
        spec_table.each_ref().map(|(name, _)| *name)
    );

    for (state, (name, expected)) in ProgressState::ALL.into_iter().zip(spec_table) {
        let (_, app) = draw(state, &library, tv_1080);
        let tiles = screens::focused_row_tiles(&app);
        let cards = app.cards();
        let shown = Shown {
            zone: app.zone(),
            series: app.selected_name(),
            season: season_name(&app),
            first_row: app.first_row(),
            tiles: expected.tiles.as_ref().map(|_| {
                tiles
                    .iter()
                    .map(|tile| TileShown {
                        name: &tile.name,
                        label: &tile.meta,
                        watched: tile.watched,
                        percent: tile.progress.map(|share| (share * 100.0).round() as u32),
                    })
                    .collect()
            }),
            cards: cards
                .iter()
                .take(expected.cards.len())
                .map(|card| CardShown {
                    watched: card.watched,
                    percent: card.progress.map(|share| (share * 100.0).round() as u32),
                    focused: card.focused,
                })
                .collect(),
            hints: app
                .hints()
                .iter()
                .map(|hint| format!("{} {}", hint.glyph, hint.label))
                .collect(),
        };
        assert_eq!(shown, expected, "the {name} state at tv-1080");
    }
}

/// The visible elements of `tree` whose name ends with `suffix`, as indexes into its nodes.
fn visible_named(tree: &ElementTree, suffix: &str) -> Vec<usize> {
    (0..tree.nodes.len())
        .filter(|&index| tree.nodes[index].visible && tree.nodes[index].name.ends_with(suffix))
        .collect()
}

/// The nearest ancestor of node `index` whose name ends with `suffix`.
fn enclosing(tree: &ElementTree, index: usize, suffix: &str) -> usize {
    let mut at = index;
    while let Some(parent) = tree.nodes[at].parent {
        if tree.nodes[parent].name.ends_with(suffix) {
            return parent;
        }
        at = parent;
    }
    panic!("no ancestor of {:?} ends with {suffix}", tree.nodes[index]);
}

#[test]
fn progress_checks_and_rails_are_drawn_whole_inside_their_cards() {
    let library = screens::test_library();
    for state in [
        ProgressState::Grid,
        ProgressState::FocusedWatched,
        ProgressState::NoOverline,
    ] {
        for profile in PROFILES {
            let (window, app) = draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let theme = window.global::<Theme>();
            let (padding_x, padding_y) = (theme.get_card_padding_x(), theme.get_card_padding_y());
            let cards = app.cards();
            let context = format!("the {} state at {}", state.name(), profile.name);

            let checks = visible_named(&tree, "::card-check");
            let watched = cards.iter().filter(|card| card.watched).count();
            assert_eq!(checks.len(), watched, "the checks of {context}");
            let rails = visible_named(&tree, "::progress-rail");
            let with_bar = cards.iter().filter(|card| card.progress.is_some()).count();
            assert_eq!(rails.len(), with_bar, "the rails of {context}");

            for &check in &checks {
                let card = &tree.nodes[enclosing(&tree, check, "::episode-card")];
                assert!(
                    contains(card.rect, tree.nodes[check].rect),
                    "the check leaves its card in {context}: {:?} in {card:?}",
                    tree.nodes[check]
                );
            }
            let fills = visible_named(&tree, "::progress-fill");
            let shares = cards.iter().filter_map(|card| card.progress);
            assert_eq!(fills.len(), rails.len(), "the fills of {context}");
            for ((&rail, &fill), share) in rails.iter().zip(&fills).zip(shares) {
                let (rail_width, fill_width) =
                    (tree.nodes[rail].rect.width, tree.nodes[fill].rect.width);
                assert!(
                    (fill_width - rail_width * share).abs() <= TOLERANCE,
                    "the fill of {context} is {fill_width} px of a {rail_width} px rail, \
                     not {share} of it"
                );
                let card_index = enclosing(&tree, rail, "::episode-card");
                let meta = visible_named(&tree, "::card-meta")
                    .into_iter()
                    .find(|&meta| enclosing(&tree, meta, "::episode-card") == card_index)
                    .unwrap_or_else(|| panic!("a card of {context} draws no meta line"));
                let (card, rail, meta) = (
                    &tree.nodes[card_index].rect,
                    &tree.nodes[rail].rect,
                    &tree.nodes[meta].rect,
                );
                assert!(
                    contains(*card, *rail),
                    "the rail leaves its card in {context}: {rail:?} in {card:?}"
                );
                assert!(
                    (rail.x - (card.x + padding_x)).abs() <= TOLERANCE
                        && ((card.x + card.width) - (rail.x + rail.width) - padding_x).abs()
                            <= TOLERANCE,
                    "the rail of {context} is not a card padding in from both card edges: \
                     {rail:?} in {card:?}"
                );
                assert!(
                    ((rail.y + rail.height / 2.0) - (card.y + card.height - padding_y / 2.0)).abs()
                        <= TOLERANCE,
                    "the rail of {context} is not centred in the card's bottom padding: \
                     {rail:?} in {card:?}"
                );
                assert!(
                    rail.y >= meta.y + meta.height - TOLERANCE,
                    "the rail of {context} is not below the meta line: {rail:?} under {meta:?}"
                );
            }
        }
    }
}

#[test]
fn a_card_check_comes_an_icon_gap_before_its_overline_in_line_with_it() {
    let library = screens::test_library();
    for state in [ProgressState::FocusedWatched, ProgressState::NoOverline] {
        for profile in PROFILES {
            let (window, _) = draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let icon_gap = window.global::<Theme>().get_icon_gap();
            let context = format!("the {} state at {}", state.name(), profile.name);

            let checks = visible_named(&tree, "::card-check");
            assert!(!checks.is_empty(), "{context} draws no check");
            for check in checks {
                let card = enclosing(&tree, check, "::episode-card");
                let overline = visible_named(&tree, "::overline")
                    .into_iter()
                    .find(|&overline| enclosing(&tree, overline, "::episode-card") == card)
                    .unwrap_or_else(|| panic!("a card of {context} draws no overline"));
                let (check, overline) = (&tree.nodes[check].rect, &tree.nodes[overline].rect);

                assert!(
                    (overline.x - (check.x + check.width + icon_gap)).abs() <= TOLERANCE,
                    "the overline of {context} does not start an icon gap after the check: \
                     {overline:?} after {check:?}"
                );
                assert!(
                    ((overline.y + overline.height / 2.0) - (check.y + check.height / 2.0)).abs()
                        <= TOLERANCE,
                    "the check of {context} is not in line with the overline: \
                     {check:?} beside {overline:?}"
                );
            }
        }
    }
}

#[test]
fn a_watched_tile_draws_its_check_an_icon_gap_before_its_label() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, _) = draw(ProgressState::HomeLabels, &library, profile);
        let tree = ElementTree::read(&window);
        let icon_gap = window.global::<Theme>().get_icon_gap();
        let context = format!("the home-labels state at {}", profile.name);

        let label = tree
            .nodes
            .iter()
            .position(|node| node.visible && node.text.as_deref() == Some("Watched"))
            .unwrap_or_else(|| panic!("{context} draws no Watched label"));
        let tile = enclosing(&tree, label, "::home-tile");
        let checks: Vec<_> = visible_named(&tree, "::tile-check")
            .into_iter()
            .filter(|&check| enclosing(&tree, check, "::home-tile") == tile)
            .collect();
        assert_eq!(
            checks.len(),
            1,
            "the checks in the Watched tile of {context}"
        );
        let (tile, check, label) = (
            &tree.nodes[tile],
            &tree.nodes[checks[0]],
            &tree.nodes[label],
        );
        assert!(
            contains(tile.rect, check.rect),
            "the check leaves its tile in {context}: {check:?} in {tile:?}"
        );
        assert!(
            (label.rect.x - (check.rect.x + check.rect.width + icon_gap)).abs() <= TOLERANCE,
            "the label of {context} does not start an icon gap after the check: \
             {label:?} after {check:?}"
        );
    }
}

/// The last page of the Films row of the test library, with Tokyo Godfathers focused: Paprika is
/// stopped part-way, Perfect Blue is watched, and Tokyo Godfathers is watched and stopped again.
fn draw_film_tiles(library: &TestLibrary, profile: &Profile) -> (AppWindow, App) {
    let videos = library.videos.clone();
    let store = Seed::new(&videos)
        .stopped("Paprika", 5400, 10_790)
        .watched_for("Perfect Blue", 4890)
        .rewatch_stopped("Tokyo Godfathers", 4200, 5540)
        .store;
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = screens::browse(&mut app, profile, |app| {
        app.set_progress(store);
        app.finish_scan(videos);
        select_series(app, "Tokyo Godfathers");
    });
    (window, app)
}

/// The visible text node of `tree` that draws `text` inside node `tile`.
fn text_in<'a>(tree: &'a ElementTree, tile: usize, text: &str) -> Option<&'a Node> {
    tree.nodes.iter().find(|node| {
        node.visible
            && node.text.as_deref() == Some(text)
            && tree
                .ancestors(node)
                .any(|ancestor| std::ptr::eq(ancestor, &tree.nodes[tile]))
    })
}

#[test]
fn a_film_tile_draws_its_bar_in_the_bottom_padding_below_its_meta_line() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = draw_film_tiles(&library, profile);
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let (padding_x, padding_y) = (theme.get_card_padding_x(), theme.get_card_padding_y());
        let context = format!("the film tiles at {}", profile.name);
        let with_bar: Vec<_> = screens::focused_row_tiles(&app)
            .into_iter()
            .filter_map(|tile| Some((tile.progress?, tile.meta)))
            .collect();

        let rails = visible_named(&tree, "::tile-bar");
        let fills = visible_named(&tree, "::tile-bar-fill");
        assert_eq!(with_bar.len(), 3, "the films of {context} that have a bar");
        assert_eq!(rails.len(), with_bar.len(), "the rails of {context}");
        assert_eq!(fills.len(), with_bar.len(), "the fills of {context}");
        for ((&rail, &fill), (share, meta)) in rails.iter().zip(&fills).zip(&with_bar) {
            let tile_index = enclosing(&tree, rail, "::home-tile");
            let (tile, rail, fill) = (
                &tree.nodes[tile_index].rect,
                &tree.nodes[rail].rect,
                &tree.nodes[fill].rect,
            );
            let meta = text_in(&tree, tile_index, meta)
                .unwrap_or_else(|| panic!("a tile of {context} draws no meta line {meta:?}"));
            assert!(
                (rail.x - (tile.x + padding_x)).abs() <= TOLERANCE
                    && ((tile.x + tile.width) - (rail.x + rail.width) - padding_x).abs()
                        <= TOLERANCE,
                "the rail of {context} is not a tile padding in from both tile edges: \
                 {rail:?} in {tile:?}"
            );
            assert!(
                ((rail.y + rail.height / 2.0) - (tile.y + tile.height - padding_y / 2.0)).abs()
                    <= TOLERANCE,
                "the rail of {context} is not centred in the tile's bottom padding: \
                 {rail:?} in {tile:?}"
            );
            assert!(
                rail.y >= meta.rect.y + meta.rect.height - TOLERANCE,
                "the rail of {context} is not below the meta line: {rail:?} under {meta:?}"
            );
            assert!(
                (fill.width - rail.width * share).abs() <= TOLERANCE,
                "the fill of {context} is {} px of a {} px rail, not {share} of it",
                fill.width,
                rail.width
            );
        }
    }
}

#[test]
fn a_watched_film_tile_draws_its_check_an_icon_gap_before_its_year() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = draw_film_tiles(&library, profile);
        let tree = ElementTree::read(&window);
        let icon_gap = window.global::<Theme>().get_icon_gap();
        let context = format!("the film tiles at {}", profile.name);
        let watched: Vec<_> = screens::focused_row_tiles(&app)
            .into_iter()
            .filter(|tile| tile.watched)
            .map(|tile| tile.meta)
            .collect();

        let checks = visible_named(&tree, "::tile-check");
        assert_eq!(watched.len(), 2, "the watched films of {context}");
        assert_eq!(checks.len(), watched.len(), "the checks of {context}");
        for (&check, meta) in checks.iter().zip(&watched) {
            let tile_index = enclosing(&tree, check, "::home-tile");
            let label = text_in(&tree, tile_index, meta)
                .unwrap_or_else(|| panic!("a tile of {context} draws no year {meta:?}"));
            let check = &tree.nodes[check].rect;
            assert!(
                contains(tree.nodes[tile_index].rect, *check),
                "the check leaves its tile in {context}"
            );
            assert!(
                (label.rect.x - (check.x + check.width + icon_gap)).abs() <= TOLERANCE,
                "the year {meta:?} of {context} does not start an icon gap after the check: \
                 {label:?} after {check:?}"
            );
        }
    }
}

#[test]
fn a_series_tile_draws_no_bar_whatever_its_progress() {
    let library = screens::test_library();
    for (state, series_with_progress) in [
        (ProgressState::HomeContinue, POKEMON),
        (ProgressState::HomeLabels, SLIME),
    ] {
        for profile in PROFILES {
            let (window, app) = draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let context = format!("the {} state at {}", state.name(), profile.name);
            let tiles: Vec<_> = app
                .home()
                .rows
                .into_iter()
                .flat_map(|row| row.tiles)
                .collect();

            let mut series_tiles_shown = Vec::new();
            for (drawn, tile) in home_tiles(&tree).into_iter().zip(&tiles) {
                if !drawn.visible || tile.film {
                    continue;
                }
                let bars = tree
                    .named("::tile-bar")
                    .filter(|bar| {
                        tree.ancestors(bar)
                            .any(|ancestor| std::ptr::eq(ancestor, drawn))
                    })
                    .count();
                assert_eq!(
                    bars, 0,
                    "{context} draws a bar on the tile of {}",
                    tile.name
                );
                series_tiles_shown.push(tile.name.as_str());
            }
            assert!(
                series_tiles_shown.contains(&series_with_progress),
                "{context} shows no tile of {series_with_progress}: {series_tiles_shown:?}"
            );
        }
    }
}

/// The visible glyphs and labels of the browse screen's hint bar in `tree`, in order; `at` names
/// the render.
fn hint_texts<'a>(tree: &'a ElementTree, at: &str) -> Vec<&'a Node> {
    let bars = visible_named(tree, "BrowseScreen::hint-bar");
    assert_eq!(bars.len(), 1, "{at} draws one hint bar");
    let bar = &tree.nodes[bars[0]];
    tree.nodes
        .iter()
        .filter(|node| node.visible && node.text.is_some())
        .filter(|node| {
            tree.ancestors(node)
                .any(|ancestor| std::ptr::eq(ancestor, bar))
        })
        .collect()
}

/// The browse screen's hint bar as one state draws it.
struct HintRow {
    /// Names the render.
    at: String,
    texts: Vec<String>,
    /// Where each glyph and label starts.
    starts: Vec<f32>,
    /// From the first glyph to the end of the last label.
    width: f32,
}

/// The hint bar of `state` drawn from `library` at `profile`, which must have the grid focused.
fn hint_row(state: ProgressState, library: &TestLibrary, profile: &Profile) -> HintRow {
    let (window, app) = draw(state, library, profile);
    let tree = ElementTree::read(&window);
    let at = format!("the {} state at {}", state.name(), profile.name);
    assert_eq!(app.zone(), Some(Zone::Grid), "{at}");
    let hints = hint_texts(&tree, &at);
    let last = hints
        .last()
        .unwrap_or_else(|| panic!("{at} shows no hints"))
        .rect;
    HintRow {
        texts: hints.iter().filter_map(|hint| hint.text.clone()).collect(),
        starts: hints.iter().map(|hint| hint.rect.x).collect(),
        width: last.x + last.width - hints[0].rect.x,
        at,
    }
}

/// UT-24 of `specs/018-steady-hints.md`: the grid's hints on an unwatched and on a watched card
/// put every glyph and label in one place and are one width (FR-2, FR-5).
#[test]
fn ut24_the_grids_hints_keep_their_places_on_watched_and_unwatched_cards() {
    let library = screens::test_library();
    for profile in PROFILES {
        let unwatched = hint_row(ProgressState::Grid, &library, profile);
        let watched = hint_row(ProgressState::FocusedWatched, &library, profile);

        assert_eq!(
            (unwatched.texts[5].as_str(), watched.texts[5].as_str()),
            ("Watched", "Unwatched"),
            "the X labels of {} and {}",
            unwatched.at,
            watched.at
        );
        assert!(
            unwatched.starts.len() == watched.starts.len()
                && unwatched
                    .starts
                    .iter()
                    .zip(&watched.starts)
                    .all(|(&first, &second)| (first - second).abs() <= TOLERANCE),
            "the glyphs and labels start at {:?} in {}, but at {:?} in {}",
            unwatched.starts,
            unwatched.at,
            watched.starts,
            watched.at
        );
        assert!(
            (unwatched.width - watched.width).abs() <= TOLERANCE,
            "the hints are {} wide in {}, but {} in {}",
            unwatched.width,
            unwatched.at,
            watched.width,
            watched.at
        );
    }
}
