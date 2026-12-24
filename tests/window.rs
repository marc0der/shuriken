//! Shuriken asks for fullscreen only inside Gamescope, and never takes its window out of it
//! (`specs/023-desktop-window.md`, FR-3 and FR-5).

use std::fs;
use std::path::{Path, PathBuf};

const CRATE_ROOT: &str = env!("CARGO_MANIFEST_DIR");

const GAMESCOPE_GUARD: &str = "if plan.fullscreen {";
const GAMESCOPE_REQUEST: &str = "window.set_fullscreen(true);";

/// Every `.rs` file under `src/` and its sub-folders, as a path from the crate root, sorted.
fn rust_sources() -> Vec<PathBuf> {
    sources_under("src", "rs")
}

/// Every `.slint` file under `ui/` and its sub-folders, as a path from the crate root, sorted.
fn slint_sources() -> Vec<PathBuf> {
    sources_under("ui", "slint")
}

fn sources_under(folder: &str, extension: &str) -> Vec<PathBuf> {
    let root = Path::new(CRATE_ROOT);
    let mut folders = vec![root.join(folder)];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("a source folder lists") {
            let path = entry.expect("a source folder entry reads").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|found| found == extension) {
                let relative = path.strip_prefix(root).expect("a source is under the root");
                files.push(relative.to_path_buf());
            }
        }
    }
    files.sort();
    files
}

/// The trimmed lines of `text` that call `set_fullscreen(` anywhere but directly under the
/// Gamescope guard.
fn unguarded_fullscreen_requests(text: &str) -> Vec<String> {
    let mut requests = Vec::new();
    let mut line_above = "";
    for line in text.lines().map(str::trim) {
        let allowed = line_above == GAMESCOPE_GUARD && line == GAMESCOPE_REQUEST;
        if line.contains("set_fullscreen(") && !allowed {
            requests.push(line.to_owned());
        }
        line_above = line;
    }
    requests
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

#[test]
fn no_source_file_asks_for_fullscreen_outside_the_gamescope_path() {
    let mut holders = Vec::new();
    for file in rust_sources() {
        let text = fs::read_to_string(Path::new(CRATE_ROOT).join(&file)).expect("a source reads");
        if text.contains("set_fullscreen(") {
            holders.push(file);
        }
    }
    assert_eq!(
        holders,
        [PathBuf::from("src/platform.rs")],
        "only the platform module asks for fullscreen"
    );

    let platform = fs::read_to_string(Path::new(CRATE_ROOT).join("src/platform.rs"))
        .expect("the platform module reads");
    let request_lines = platform
        .lines()
        .filter(|line| line.contains("set_fullscreen("))
        .count();
    assert_eq!(
        request_lines, 1,
        "the platform module asks for fullscreen once"
    );
    assert_eq!(
        unguarded_fullscreen_requests(&platform),
        Vec::<String>::new(),
        "a fullscreen request outside the Gamescope guard"
    );
}

#[test]
fn no_slint_file_asks_for_fullscreen() {
    let files = slint_sources();
    assert!(
        files.contains(&PathBuf::from("ui/app.slint")),
        "the source walk misses ui/app.slint: {files:?}"
    );

    for file in files {
        let text = fs::read_to_string(Path::new(CRATE_ROOT).join(&file)).expect("a source reads");
        assert!(
            !text.contains("full-screen"),
            "{} holds full-screen, which asks for fullscreen outside Gamescope",
            file.display()
        );
    }
}

#[test]
fn an_unguarded_fullscreen_request_is_found() {
    let request_alone = "    window.set_fullscreen(true);\n";
    let request_under_another_guard = "if gamescope {\n    window.set_fullscreen(true);\n}\n";
    let request_below_a_gap = "if plan.fullscreen {\n\n    window.set_fullscreen(true);\n}\n";
    let other_request_under_the_guard =
        "if plan.fullscreen {\n    window.set_fullscreen(Some(Fullscreen::Borderless(None)));\n}\n";
    let allowed = "    if plan.fullscreen {\n        window.set_fullscreen(true);\n    }\n";

    assert_eq!(
        unguarded_fullscreen_requests(request_alone),
        ["window.set_fullscreen(true);"]
    );
    assert_eq!(
        unguarded_fullscreen_requests(request_under_another_guard),
        ["window.set_fullscreen(true);"]
    );
    assert_eq!(
        unguarded_fullscreen_requests(request_below_a_gap),
        ["window.set_fullscreen(true);"]
    );
    assert_eq!(
        unguarded_fullscreen_requests(other_request_under_the_guard),
        ["window.set_fullscreen(Some(Fullscreen::Borderless(None)));"]
    );
    assert_eq!(unguarded_fullscreen_requests(allowed), Vec::<String>::new());
}
