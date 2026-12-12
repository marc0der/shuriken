//! Shuriken's screens, built through the testable core and drawn at a display profile.

use std::path::PathBuf;

use shuriken::app::{Action, App};
use shuriken::library::{self, Video};
use shuriken::ui::{self, AppWindow, BrowseModels};
use tempfile::TempDir;
use xtask::profiles::Profile;

use crate::harness;

/// The test library (`xtask/test-library.txt`), generated in `Videos/Anime` of a temporary home
/// folder, which is removed when this is dropped.
pub struct TestLibrary {
    pub folder: PathBuf,
    pub home: TempDir,
    pub videos: Vec<Video>,
}

/// Generates and scans the test library.
pub fn test_library() -> TestLibrary {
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
/// (`specs/005-browse-screen.md`, "Steel-thread states and steps").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Series,
    Seasons,
    SeasonsGrid,
    ManySeasons,
    LongSeason,
    LastPage,
    Scanning,
    Empty,
    Failed,
}

impl State {
    /// Every state, in the order of the spec's table.
    pub const ALL: [Self; 9] = [
        Self::Series,
        Self::Seasons,
        Self::SeasonsGrid,
        Self::ManySeasons,
        Self::LongSeason,
        Self::LastPage,
        Self::Scanning,
        Self::Empty,
        Self::Failed,
    ];

    /// The state's name in the spec's table, such as `seasons-grid`.
    pub fn name(self) -> &'static str {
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
        }
    }

    /// Brings `app`, made for the test library and not yet scanned, into this state.
    fn drive(self, app: &mut App, videos: &[Video]) {
        let scanned = match self {
            Self::Scanning => return,
            Self::Empty => Vec::new(),
            _ => videos.to_vec(),
        };
        app.finish_scan(scanned);
        match self {
            Self::Seasons => {
                select_series(app, ATTACK_ON_TITAN);
                press(app, &[Action::Down]);
            }
            Self::SeasonsGrid => {
                select_series(app, ATTACK_ON_TITAN);
                press(app, &[Action::Down, Action::Down]);
            }
            Self::ManySeasons => {
                select_series(app, "Pokémon");
                press(app, &[Action::Down]);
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
            Self::Series | Self::Scanning | Self::Empty => {}
        }
    }
}

/// Sends each of `actions` to `app`, ignoring the commands they return.
pub fn press(app: &mut App, actions: &[Action]) {
    for &action in actions {
        let _ = app.handle(action);
    }
}

/// Moves the selection right along the series row until it reaches the series called `name`.
pub fn select_series(app: &mut App, name: &str) {
    while app.selected_name() != name {
        let before = app.selected_series();
        press(app, &[Action::Right]);
        assert_ne!(
            app.selected_series(),
            before,
            "the series row ends before a series called {name:?}"
        );
    }
}

/// `state` drawn from `library` at `profile`, and the `App` that drove it.
pub fn draw(state: State, library: &TestLibrary, profile: &Profile) -> (AppWindow, App) {
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = browse(&mut app, profile, |app| state.drive(app, &library.videos));
    (window, app)
}

/// The window of `app` at `profile`, after `drive` has acted on `app` with the browse layout the
/// window measures, then with the overlay sizes it measures once `app` has written what they are
/// measured from, every animation finished.
pub fn browse(app: &mut App, profile: &Profile, drive: impl FnOnce(&mut App)) -> AppWindow {
    harness::init();
    let window = AppWindow::new().expect("an off-screen AppWindow is created");
    let models = BrowseModels::default();
    models.show_in(&window);
    harness::show_at(&window, profile);
    harness::finish_animations();
    app.set_layout(ui::browse_layout(
        window.get_tiles_visible(),
        window.get_grid_columns(),
        window.get_grid_rows(),
    ));
    drive(app);
    ui::sync(&window, app, &models);
    // Slint fills the hint rows' repeaters only once it walks the item tree, as drawing does.
    let _ = harness::snapshot(&window);
    app.set_overlay_sizes(window.get_overlay_sizes().into());
    ui::sync(&window, app, &models);
    harness::finish_animations();
    window
}
