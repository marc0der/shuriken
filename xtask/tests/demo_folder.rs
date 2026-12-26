//! The folder that `cargo xtask demo` and `cargo xtask demo-library` use when none is named, as a
//! process that reads `HOME` and `XDG_CACHE_HOME` (`specs/026-home-screen.md`, Scope).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

fn xtask(command: &str) -> Command {
    let mut xtask = Command::new(env!("CARGO_BIN_EXE_xtask"));
    xtask.arg(command);
    xtask
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_demo_asks_for_library_at(output: &Output, library: &Path) {
    let stderr = stderr(output);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{:?}: {stderr}",
        output.status
    );
    assert!(
        stderr.contains(&format!(
            "{} is no folder; run `cargo xtask demo-library` first",
            library.display()
        )),
        "{stderr}"
    );
}

/// Runs `demo_library`, which names no folder, from an empty working folder with a stand-in
/// `ffmpeg` alone on `PATH`, and asserts that it stops on a file put in `library` first, naming
/// `library` as the folder that holds files it did not make.
fn assert_demo_library_builds_in(mut demo_library: Command, library: &Path) {
    let tools = tempfile::tempdir().unwrap();
    let ffmpeg = tools.path().join("ffmpeg");
    fs::write(&ffmpeg, "").unwrap();
    fs::set_permissions(&ffmpeg, fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(library).unwrap();
    fs::write(library.join("stranger.mkv"), "").unwrap();
    let working = tempfile::tempdir().unwrap();

    let output = demo_library
        .env("PATH", tools.path())
        .current_dir(working.path())
        .output()
        .unwrap();

    let stderr = stderr(&output);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{:?}: {stderr}",
        output.status
    );
    assert!(
        stderr.contains(&format!(
            "{} holds files demo-library did not make",
            library.display()
        )),
        "{stderr}"
    );
}

#[test]
fn demo_without_a_folder_looks_in_shuriken_demo_of_an_absolute_xdg_cache_home() {
    let home = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();

    let output = xtask("demo")
        .env("HOME", home.path())
        .env("XDG_CACHE_HOME", cache.path())
        .output()
        .unwrap();

    assert_demo_asks_for_library_at(&output, &cache.path().join("shuriken-demo"));
}

#[test]
fn demo_without_a_folder_or_an_xdg_cache_home_looks_in_the_cache_folder_of_home() {
    let home = tempfile::tempdir().unwrap();

    let output = xtask("demo")
        .env("HOME", home.path())
        .env_remove("XDG_CACHE_HOME")
        .output()
        .unwrap();

    assert_demo_asks_for_library_at(&output, &home.path().join(".cache/shuriken-demo"));
}

#[test]
fn demo_without_a_folder_ignores_a_relative_xdg_cache_home() {
    let home = tempfile::tempdir().unwrap();

    let output = xtask("demo")
        .env("HOME", home.path())
        .env("XDG_CACHE_HOME", "cache")
        .output()
        .unwrap();

    assert_demo_asks_for_library_at(&output, &home.path().join(".cache/shuriken-demo"));
}

#[test]
fn demo_library_without_a_folder_or_a_home_builds_in_an_absolute_xdg_cache_home() {
    let cache = tempfile::tempdir().unwrap();
    let mut demo_library = xtask("demo-library");
    demo_library
        .env_remove("HOME")
        .env("XDG_CACHE_HOME", cache.path());

    assert_demo_library_builds_in(demo_library, &cache.path().join("shuriken-demo"));
}

#[test]
fn demo_library_without_a_folder_or_an_xdg_cache_home_builds_in_the_cache_folder_of_home() {
    let home = tempfile::tempdir().unwrap();
    let mut demo_library = xtask("demo-library");
    demo_library
        .env("HOME", home.path())
        .env_remove("XDG_CACHE_HOME");

    assert_demo_library_builds_in(demo_library, &home.path().join(".cache/shuriken-demo"));
}

#[test]
fn demo_library_without_a_folder_ignores_a_relative_xdg_cache_home() {
    let home = tempfile::tempdir().unwrap();
    let mut demo_library = xtask("demo-library");
    demo_library
        .env("HOME", home.path())
        .env("XDG_CACHE_HOME", "cache");

    assert_demo_library_builds_in(demo_library, &home.path().join(".cache/shuriken-demo"));
}
