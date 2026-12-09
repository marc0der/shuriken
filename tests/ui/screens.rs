//! Shuriken's screens, built through the testable core and drawn at a display profile.

use std::path::Path;

use shuriken::app::App;
use shuriken::library::{self, Video};
use shuriken::ui::{self, AppWindow};
use xtask::profiles::Profile;

use crate::harness;

/// The videos of the test library (`xtask/test-library.txt`), scanned from a temporary folder.
pub fn test_library() -> Vec<Video> {
    let root = tempfile::tempdir().expect("a temporary folder is created");
    xtask::library::generate(root.path()).expect("the test library is generated");
    let scan = library::scan(root.path());
    assert!(scan.errors.is_empty(), "{:?}", scan.errors);
    scan.videos
}

/// The list of `videos` at `profile`, the first row focused.
pub fn list(videos: Vec<Video>, profile: &Profile) -> AppWindow {
    harness::init();
    let mut app = App::new(Path::new("/media"));
    app.finish_scan(videos);
    let window = AppWindow::new().expect("an off-screen AppWindow is created");
    harness::show_at(&window, profile);
    app.set_page_rows(usize::try_from(window.get_page_rows()).unwrap_or(0));
    ui::sync(&window, &app);
    window
}
