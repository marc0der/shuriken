use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

fn run_shuriken(data_home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuriken"))
        .args(args)
        .env("XDG_DATA_HOME", data_home)
        .output()
        .expect("the shuriken binary runs")
}

fn assert_error_logged_with_empty_mpv_log(data_home: &Path) {
    let folder = data_home.join("shuriken");
    let report = fs::read_to_string(folder.join("session-report.txt"))
        .expect("session-report.txt is written");
    assert!(
        report
            .lines()
            .any(|line| line.contains("  error: message=")),
        "no error line in report:\n{report}"
    );
    let mpv_log = fs::metadata(folder.join("mpv.log")).expect("mpv.log is created");
    assert_eq!(mpv_log.len(), 0);
}

#[test]
fn missing_argument_exits_with_usage_error() {
    let data_home = TempDir::new().unwrap();

    let output = run_shuriken(data_home.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr
            .lines()
            .any(|line| line == "Error: usage: shuriken <media-folder>"),
        "unexpected stderr: {stderr}"
    );
    assert_error_logged_with_empty_mpv_log(data_home.path());
}

#[test]
fn missing_folder_exits_with_path_error() {
    let data_home = TempDir::new().unwrap();
    let missing = data_home.path().join("no-such-folder");

    let output = run_shuriken(data_home.path(), &[missing.to_str().unwrap()]);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let expected_start = format!("Error: {}: ", missing.display());
    assert!(
        stderr.starts_with(&expected_start),
        "unexpected stderr: {stderr}"
    );
    assert_error_logged_with_empty_mpv_log(data_home.path());
}

#[test]
fn window_failure_exits_with_window_error() {
    let data_home = TempDir::new().unwrap();
    let media_folder = TempDir::new().unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_shuriken"))
        .arg(media_folder.path())
        .env("XDG_DATA_HOME", data_home.path())
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .env_remove("DISPLAY")
        .env_remove("GAMESCOPE_WAYLAND_DISPLAY")
        .output()
        .expect("the shuriken binary runs");

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("Error: window: "),
        "unexpected stderr: {stderr}"
    );
    assert_error_logged_with_empty_mpv_log(data_home.path());
}
