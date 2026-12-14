use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

fn run_shuriken(data_home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuriken"))
        .args(args)
        .env("XDG_DATA_HOME", data_home)
        .env("XDG_CONFIG_HOME", data_home)
        .output()
        .expect("the shuriken binary runs")
}

fn without_display(data_home: &Path, args: &[&Path]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuriken"));
    command
        .args(args)
        .env("XDG_DATA_HOME", data_home)
        .env("XDG_CONFIG_HOME", data_home)
        .env_remove("SHURIKEN_HWDEC")
        .env_remove("SHURIKEN_TEST_NULL_AUDIO")
        .env_remove("SHURIKEN_TEST_MPV_OPTION")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .env_remove("DISPLAY")
        .env_remove("GAMESCOPE_WAYLAND_DISPLAY");
    command
}

fn run_without_display(data_home: &Path, args: &[&Path]) -> Output {
    without_display(data_home, args)
        .output()
        .expect("the shuriken binary runs")
}

fn write_videos_folder(config_home: &Path, videos: &Path) {
    let line = [b"XDG_VIDEOS_DIR=\"", videos.as_os_str().as_bytes(), b"\"\n"].concat();
    fs::write(config_home.join("user-dirs.dirs"), line).unwrap();
}

fn assert_window_error(output: &Output) {
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("Error: window: "),
        "unexpected stderr: {stderr}"
    );
}

fn read_report(data_home: &Path) -> String {
    fs::read_to_string(data_home.join("shuriken/session-report.txt"))
        .expect("session-report.txt is written")
}

fn assert_error_logged_with_empty_mpv_log(data_home: &Path) {
    let report = read_report(data_home);
    assert!(
        report
            .lines()
            .any(|line| line.contains("  error: message=")),
        "no error line in report:\n{report}"
    );
    let mpv_log = fs::metadata(data_home.join("shuriken/mpv.log")).expect("mpv.log is created");
    assert_eq!(mpv_log.len(), 0);
}

#[test]
fn missing_argument_without_a_videos_folder_exits_with_usage_error() {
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
fn missing_argument_with_a_missing_videos_folder_exits_with_its_path_error() {
    let data_home = TempDir::new().unwrap();
    let missing = data_home.path().join("Videos");
    write_videos_folder(data_home.path(), &missing);

    let output = run_shuriken(data_home.path(), &[]);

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
fn missing_argument_opens_the_videos_folder() {
    let data_home = TempDir::new().unwrap();
    let videos = TempDir::new().unwrap();
    write_videos_folder(data_home.path(), videos.path());

    let output = run_without_display(data_home.path(), &[]);

    assert_window_error(&output);
}

#[test]
fn an_argument_wins_over_the_videos_folder() {
    let data_home = TempDir::new().unwrap();
    let media_folder = TempDir::new().unwrap();
    write_videos_folder(data_home.path(), &data_home.path().join("no-such-videos"));

    let output = run_without_display(data_home.path(), &[media_folder.path()]);

    assert_window_error(&output);
}

#[test]
fn window_failure_exits_with_window_error() {
    let data_home = TempDir::new().unwrap();
    let media_folder = TempDir::new().unwrap();

    let output = run_without_display(data_home.path(), &[media_folder.path()]);

    assert_window_error(&output);
    let report = read_report(data_home.path());
    assert!(
        report
            .lines()
            .any(|line| line.contains("  error: message=\"window: ")),
        "no window error line in report:\n{report}"
    );
}

#[test]
fn startup_reports_player_options_and_writes_mpv_log() {
    let data_home = TempDir::new().unwrap();
    let media_folder = TempDir::new().unwrap();

    let _ = run_without_display(data_home.path(), &[media_folder.path()]);

    let report = read_report(data_home.path());
    assert!(
        report
            .lines()
            .any(|line| line.ends_with("  player: vo=libmpv hwdec=auto-safe keep_open=yes ao=auto")),
        "no player line in report:\n{report}"
    );
    let mpv_log = fs::metadata(data_home.path().join("shuriken/mpv.log")).expect("mpv.log exists");
    assert!(mpv_log.len() > 0, "mpv wrote nothing to mpv.log");
}

#[test]
fn player_start_failure_reports_mpvs_fatal_message() {
    let data_home = TempDir::new().unwrap();
    let media_folder = TempDir::new().unwrap();

    let output = without_display(data_home.path(), &[media_folder.path()])
        .env("SHURIKEN_TEST_MPV_OPTION", "o=out.nosuchformat")
        .output()
        .expect("the shuriken binary runs");

    assert_eq!(output.status.code(), Some(1));
    let expected = "player: mpv could not start: format not found";
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr
            .lines()
            .any(|line| line == format!("Error: {expected}")),
        "unexpected stderr: {stderr}"
    );
    let report = read_report(data_home.path());
    assert!(
        report
            .lines()
            .any(|line| line.ends_with(&format!("  error: message=\"{expected}\""))),
        "no player start error line in report:\n{report}"
    );
}

#[test]
fn player_failure_exits_with_player_error() {
    let temp = TempDir::new().unwrap();
    let data_home = temp.path().join(OsStr::from_bytes(b"not-utf8-\xff"));
    let media_folder = TempDir::new().unwrap();

    let output = run_without_display(&data_home, &[media_folder.path()]);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("Error: player: mpv log path is not valid UTF-8: "),
        "unexpected stderr: {stderr}"
    );
    assert!(
        !read_report(&data_home).contains("  player: "),
        "a player line was written for a failed player"
    );
}
