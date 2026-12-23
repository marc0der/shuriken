//! Shuriken never takes its window out of fullscreen (`specs/023-desktop-window.md`, FR-4).

use std::fs;
use std::path::{Path, PathBuf};

const CRATE_ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// Every `.rs` file under `src/` and its sub-folders, as a path from the crate root, sorted.
fn rust_sources() -> Vec<PathBuf> {
    let root = Path::new(CRATE_ROOT);
    let mut folders = vec![root.join("src")];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("a source folder lists") {
            let path = entry.expect("a source folder entry reads").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let relative = path.strip_prefix(root).expect("a source is under the root");
                files.push(relative.to_path_buf());
            }
        }
    }
    files.sort();
    files
}

#[test]
fn the_source_walk_reads_the_sub_folders() {
    let files = rust_sources();

    for expected in ["src/platform.rs", "src/input/gamepad.rs"] {
        assert!(
            files.contains(&PathBuf::from(expected)),
            "the source walk misses {expected}: {files:?}"
        );
    }
}

#[test]
fn no_source_file_asks_to_leave_fullscreen() {
    for file in rust_sources() {
        let text = fs::read_to_string(Path::new(CRATE_ROOT).join(&file)).expect("a source reads");
        for call in ["set_fullscreen(false)", "set_fullscreen(None)"] {
            assert!(
                !text.contains(call),
                "{} holds {call}, which takes the window out of fullscreen",
                file.display()
            );
        }
    }
}
