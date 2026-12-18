//! The devel channel of `specs/014-devel-channel.md` (FR-10 and Acceptance criteria).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

const METAINFO: &str = include_str!("../flatpak/io.github.marc0der.Shuriken.metainfo.xml");
const DEVEL_ENTRY_SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/flatpak/devel-entry.sh");

/// Runs the devel entry script on the metainfo file, with the devel version and date when given.
fn run_devel_entry(metainfo: &Path, version: Option<&str>, date: Option<&str>) -> Output {
    let mut command = Command::new("bash");
    command
        .arg(DEVEL_ENTRY_SCRIPT)
        .arg(metainfo)
        .env_remove("SHURIKEN_DEVEL_VERSION")
        .env_remove("SHURIKEN_DEVEL_DATE")
        .env_remove("GITHUB_ACTIONS");
    if let Some(version) = version {
        command.env("SHURIKEN_DEVEL_VERSION", version);
    }
    if let Some(date) = date {
        command.env("SHURIKEN_DEVEL_DATE", date);
    }
    command.output().expect("bash runs the devel entry script")
}

/// A temporary folder holding a copy of the given metainfo text, and that copy's path.
fn metainfo_copy(text: &str) -> (TempDir, PathBuf) {
    let folder = TempDir::new().expect("a temporary folder");
    let path = folder
        .path()
        .join("io.github.marc0der.Shuriken.metainfo.xml");
    fs::write(&path, text).expect("the metainfo copy is written");
    (folder, path)
}

#[test]
fn devel_entry_goes_on_top_and_keeps_the_other_lines() {
    let (_folder, path) = metainfo_copy(METAINFO);

    let output = run_devel_entry(&path, Some("0.1.0+devel.873c1ae"), Some("2026-12-18"));

    assert!(output.status.success(), "{output:?}");
    let releases = "\n  <releases>\n";
    assert_eq!(METAINFO.matches(releases).count(), 1);
    let expected = METAINFO.replacen(
        releases,
        "\n  <releases>\n    <release version=\"0.1.0+devel.873c1ae\" date=\"2026-12-18\" type=\"development\"/>\n",
        1,
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), expected);
}

#[test]
fn devel_entry_leaves_a_release_build_alone() {
    let (_folder, path) = metainfo_copy(METAINFO);

    let output = run_devel_entry(&path, None, Some("2026-12-18"));

    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read_to_string(&path).unwrap(), METAINFO);
}

#[test]
fn the_entry_script_fails_without_a_date_and_names_the_metainfo() {
    let (_folder, path) = metainfo_copy(METAINFO);

    let output = run_devel_entry(&path, Some("0.1.0+devel.873c1ae"), None);

    assert!(!output.status.success(), "{output:?}");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("SHURIKEN_DEVEL_DATE"), "{error}");
    assert!(error.contains(path.to_str().unwrap()), "{error}");
    assert_eq!(fs::read_to_string(&path).unwrap(), METAINFO);
}

#[test]
fn the_entry_script_fails_unless_the_metainfo_has_one_releases_line() {
    let twice =
        "<component>\n  <releases>\n  </releases>\n  <releases>\n  </releases>\n</component>\n";
    for text in ["<component>\n</component>\n", twice] {
        let (_folder, path) = metainfo_copy(text);

        let output = run_devel_entry(&path, Some("0.1.0+devel.873c1ae"), Some("2026-12-18"));

        assert!(!output.status.success(), "{output:?}");
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(path.to_str().unwrap()), "{error}");
        assert!(error.contains("<releases> lines, not one"), "{error}");
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
}
