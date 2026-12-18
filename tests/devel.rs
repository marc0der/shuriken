//! The devel channel of `specs/014-devel-channel.md` (FR-2, FR-4 to FR-6, FR-10 and Acceptance
//! criteria).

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

const DEVEL_WORKFLOW: &str = include_str!("../.github/workflows/devel.yml");
const CI_WORKFLOW: &str = include_str!("../.github/workflows/ci.yml");

/// The keys directly below the top-level `on:` line of a workflow: the events that start it.
fn triggers(workflow: &str) -> Vec<&str> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut lines = workflow
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .skip_while(|line| line.trim_end() != "on:")
        .skip(1)
        .take_while(|line| indent(line) > 0)
        .peekable();
    let Some(key_indent) = lines.peek().map(|line| indent(line)) else {
        return Vec::new();
    };
    lines
        .filter(|line| indent(line) == key_indent)
        .filter_map(|line| line.trim().split(':').next())
        .collect()
}

/// Whether the text has a line that, without its indent, is the given line.
fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|candidate| candidate.trim() == line)
}

#[test]
fn triggers_reads_only_the_keys_directly_below_on() {
    let workflow = "name: X

on:
  # Started by hand too.
  workflow_dispatch:
  push:
    branches: [main]

  pull_request:
jobs:
  on:
    steps: []
";
    assert_eq!(
        triggers(workflow),
        ["workflow_dispatch", "push", "pull_request"]
    );
}

#[test]
fn triggers_of_a_text_without_on_is_empty() {
    assert!(triggers("name: X\njobs:\n  check:\n").is_empty());
}

#[test]
fn the_devel_workflow_starts_only_after_a_ci_run_of_main() {
    assert_eq!(triggers(DEVEL_WORKFLOW), ["workflow_run"]);
    for line in ["workflows: [CI]", "types: [completed]", "branches: [main]"] {
        assert!(has_line(DEVEL_WORKFLOW, line), "{line}");
    }
    assert!(CI_WORKFLOW.starts_with("name: CI\n"));
}

#[test]
fn the_devel_workflow_is_not_started_by_hand() {
    assert!(!triggers(DEVEL_WORKFLOW).contains(&"workflow_dispatch"));
}

#[test]
fn the_devel_workflow_publishes_only_a_green_push() {
    let guards = DEVEL_WORKFLOW
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("if:"))
        .filter(|line| {
            line.contains("github.event.workflow_run.event == 'push'")
                && line.contains("github.event.workflow_run.conclusion == 'success'")
        })
        .count();
    assert_eq!(guards, 1);
}

#[test]
fn the_devel_workflow_queues_and_never_cancels() {
    assert!(has_line(DEVEL_WORKFLOW, "group: devel"));
    assert!(has_line(DEVEL_WORKFLOW, "cancel-in-progress: false"));
    assert!(!has_line(DEVEL_WORKFLOW, "cancel-in-progress: true"));
}

const REPOSITORY_WORKFLOW: &str = include_str!("../.github/workflows/repository.yml");
const BUILD_WORKFLOW: &str = include_str!("../.github/workflows/flatpak.yml");

#[test]
fn the_devel_workflow_reads_a_step_of_the_repository_workflow() {
    assert!(has_line(
        REPOSITORY_WORKFLOW,
        "- name: Confirm devel is published"
    ));
    assert!(DEVEL_WORKFLOW.contains(".name == \"Confirm devel is published\""));
}

#[test]
fn the_repository_workflow_reads_the_version_line_of_the_prerelease() {
    assert!(DEVEL_WORKFLOW.contains("\"Version: $VERSION\""));
    assert!(REPOSITORY_WORKFLOW.contains("s/^Version: //p"));
}

#[test]
fn the_devel_workflow_takes_the_bundle_that_ci_keeps() {
    assert!(DEVEL_WORKFLOW.contains("--name io.github.marc0der.Shuriken.flatpak --dir"));
    assert!(has_line(
        BUILD_WORKFLOW,
        "default: io.github.marc0der.Shuriken.flatpak"
    ));
}

#[test]
fn the_devel_workflow_uploads_the_bundle_the_repository_downloads() {
    for command in ["upload", "create"] {
        let upload =
            format!("gh release {command} devel dist/io.github.marc0der.Shuriken-devel.flatpak ");
        assert!(DEVEL_WORKFLOW.contains(&upload), "{upload}");
    }
    assert!(has_line(
        REPOSITORY_WORKFLOW,
        "DEVEL_BUNDLE: io.github.marc0der.Shuriken-devel.flatpak"
    ));
}
