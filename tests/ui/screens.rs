//! Shuriken's screens, built through the testable core and drawn at a display profile.

use std::path::PathBuf;
use std::time::Duration;

use shuriken::app::{Action, App};
use shuriken::library::{self, Video};
use shuriken::ui::{self, AppWindow, BrowseModels, Theme};
use slint::{ComponentHandle, Model};
use tempfile::TempDir;
use xtask::profiles::Profile;

use crate::harness;

/// The test library (`xtask/test-library.txt`), generated in `Videos/Anime` of a temporary home
/// folder, which is removed when this is dropped.
pub(crate) struct TestLibrary {
    pub folder: PathBuf,
    pub home: TempDir,
    pub videos: Vec<Video>,
}

/// Generates and scans the test library.
pub(crate) fn test_library() -> TestLibrary {
    let home = tempfile::tempdir().expect("a temporary folder is created");
    let folder = home.path().join("Videos/Anime");
    xtask::library::generate(&folder).expect("the test library is generated");
    let scan = library::scan(&folder);
    assert!(scan.errors.is_empty(), "{:?}", scan.errors);
    TestLibrary {
        folder,
        home,
        videos: scan.videos,
    }
}

const ATTACK_ON_TITAN: &str = "Attack on Titan";

/// A state of the browse screen that Layer A draws from the test library
/// (`specs/005-browse-screen.md`, "Steel-thread states and steps", and the quit states of
/// `specs/012-natural-controls.md`, States).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Series,
    Seasons,
    SeasonsGrid,
    ManySeasons,
    LongSeason,
    LastPage,
    Scanning,
    Empty,
    Failed,
    Quit,
    QuitEmpty,
}

impl State {
    /// Every state, in the order of the specs' tables.
    pub(crate) const ALL: [Self; 11] = [
        Self::Series,
        Self::Seasons,
        Self::SeasonsGrid,
        Self::ManySeasons,
        Self::LongSeason,
        Self::LastPage,
        Self::Scanning,
        Self::Empty,
        Self::Failed,
        Self::Quit,
        Self::QuitEmpty,
    ];

    /// The state's name in the spec's table, such as `seasons-grid`.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Series => "series",
            Self::Seasons => "seasons",
            Self::SeasonsGrid => "seasons-grid",
            Self::ManySeasons => "many-seasons",
            Self::LongSeason => "long-season",
            Self::LastPage => "last-page",
            Self::Scanning => "scanning",
            Self::Empty => "empty",
            Self::Failed => "failed",
            Self::Quit => "quit",
            Self::QuitEmpty => "quit-empty",
        }
    }

    /// Brings `app`, made for the test library and not yet scanned, into this state.
    fn drive(self, app: &mut App, videos: &[Video]) {
        let scanned = match self {
            Self::Scanning => return,
            Self::Empty | Self::QuitEmpty => Vec::new(),
            _ => videos.to_vec(),
        };
        app.finish_scan(scanned);
        match self {
            Self::Seasons => {
                select_series(app, ATTACK_ON_TITAN);
                press(app, &[Action::Confirm, Action::Up]);
            }
            Self::SeasonsGrid => {
                select_series(app, ATTACK_ON_TITAN);
                press(app, &[Action::Confirm]);
            }
            Self::ManySeasons => {
                select_series(app, "Pokémon");
                press(app, &[Action::Confirm, Action::Up]);
                for _ in 1..app.pills().len() {
                    press(app, &[Action::Right]);
                }
            }
            Self::LongSeason => {
                select_series(app, "One Piece");
                press(app, &[Action::Confirm, Action::PageDown]);
            }
            Self::LastPage => select_series(app, "葬送のフリーレン"),
            Self::Failed => {
                select_series(app, ATTACK_ON_TITAN);
                press(app, &[Action::Confirm, Action::Confirm]);
                let _ = app.playback_failed("loading failed");
                press(app, &[Action::Back]);
            }
            Self::Quit => press(app, &[Action::Back]),
            Self::QuitEmpty => press(app, &[Action::Back, Action::Right]),
            Self::Series | Self::Scanning | Self::Empty => {}
        }
    }
}

/// Sends each of `actions` to `app`, ignoring the commands they return.
pub(crate) fn press(app: &mut App, actions: &[Action]) {
    for &action in actions {
        let _ = app.handle(action);
    }
}

/// Moves the selection along the series row, right or left, until it reaches the series called
/// `name`.
pub(crate) fn select_series(app: &mut App, name: &str) {
    let target = series_index(app, name);
    while app.selected_series() != Some(target) {
        let before = app.selected_series();
        let direction = if before < Some(target) {
            Action::Right
        } else {
            Action::Left
        };
        press(app, &[direction]);
        assert_ne!(
            app.selected_series(),
            before,
            "the series row stops before the series called {name:?}"
        );
    }
}

/// The index in the series row of the series called `name`.
pub(crate) fn series_index(app: &App, name: &str) -> usize {
    app.shows()
        .and_then(|shows| shows.series.iter().position(|series| series.name == name))
        .unwrap_or_else(|| panic!("the library holds no series called {name:?}"))
}

/// `Theme.focus-duration` of `window`.
pub(crate) fn focus_duration(window: &AppWindow) -> Duration {
    Duration::from_millis(window.global::<Theme>().get_focus_duration().unsigned_abs())
}

/// `state` drawn from `library` at `profile`, and the `App` that drove it.
pub(crate) fn draw(state: State, library: &TestLibrary, profile: &Profile) -> (AppWindow, App) {
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = browse(&mut app, profile, |app| state.drive(app, &library.videos));
    (window, app)
}

/// The window of `app` at `profile`, drawn as `browse_with_models` draws it.
pub(crate) fn browse(app: &mut App, profile: &Profile, drive: impl FnOnce(&mut App)) -> AppWindow {
    browse_with_models(app, profile, drive).0
}

/// Gives `app` the browse layout that `window` measures now.
fn take_layout(app: &mut App, window: &AppWindow) {
    app.set_layout(ui::browse_layout(
        window.get_tiles_visible(),
        window.get_grid_columns(),
        window.get_grid_rows(),
    ));
}

/// The window of `app` at `profile`, after `drive` has acted on `app` with the browse layout the
/// window measures, then with the layout and the overlay sizes it measures once `app` has written
/// what they are measured from, every animation finished, and the models it shows, so that a test
/// can sync the window again.
pub(crate) fn browse_with_models(
    app: &mut App,
    profile: &Profile,
    drive: impl FnOnce(&mut App),
) -> (AppWindow, BrowseModels) {
    harness::init();
    let window = AppWindow::new().expect("an off-screen AppWindow is created");
    let models = BrowseModels::default();
    models.show_in(&window);
    harness::show_at(&window, profile);
    harness::finish_animations();
    take_layout(app, &window);
    drive(app);
    ui::sync(&window, app, &models);
    // Slint fills the hint rows' repeaters only once it walks the item tree, as drawing does.
    let _ = harness::snapshot(&window);
    take_layout(app, &window);
    app.set_overlay_sizes(window.get_overlay_sizes().into());
    ui::sync(&window, app, &models);
    harness::finish_animations();
    (window, models)
}

#[test]
fn select_series_moves_left_to_a_series_before_the_selection() {
    let tv_1080 = xtask::profiles::profile("tv-1080").unwrap();
    let library = test_library();
    let mut app = App::new(&library.folder, Some(library.home.path()));

    let _window = browse(&mut app, tv_1080, |app| {
        app.finish_scan(library.videos.clone());
        select_series(app, "Pokémon");
        assert_eq!(app.selected_name(), "Pokémon");
        select_series(app, "Mushoku Tensei");
    });

    assert_eq!(app.selected_name(), "Mushoku Tensei");
}

#[test]
fn browse_with_models_returns_the_models_the_window_shows() {
    let tv_1080 = xtask::profiles::profile("tv-1080").unwrap();
    let library = test_library();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = browse_with_models(&mut app, tv_1080, |app| {
        app.finish_scan(library.videos.clone());
        select_series(app, "Chainsaw Man");
    });

    select_series(&mut app, "Blue Lock");
    ui::sync(&window, &app, &models);

    let shown: Vec<String> = window
        .get_cards()
        .iter()
        .map(|card| card.title.to_string())
        .collect();
    let expected: Vec<String> = app.cards().into_iter().map(|card| card.title).collect();
    assert_eq!(expected.len(), 2);
    assert_eq!(shown, expected);
}
