//! The fixtures that the tests of more than one module share.

use std::path::PathBuf;

use crate::app::App;
use crate::library::Roots;

/// An app over `/media` and a second root that holds no video, so that the one shelf which holds
/// every video shows as a row of tiles, not as the shelf grid
/// (`specs/026-home-screen.md, FR-4`).
pub(crate) fn app_over_a_row() -> App {
    let roots = Roots {
        folders: vec![PathBuf::from("/media"), PathBuf::from("/empty")],
        unreadable: Vec::new(),
    };
    App::with_roots(&roots, None)
}
