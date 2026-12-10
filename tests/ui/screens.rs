//! Shuriken's screens, built through the testable core and drawn at a display profile.

use std::path::PathBuf;

use shuriken::app::App;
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

/// The browse screen of `app` at `profile`, after `drive` has acted on `app` with the layout the
/// window measures, every animation finished.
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
    harness::finish_animations();
    window
}
