//! The devel channel of `specs/014-devel-channel.md` (FR-2 to FR-6, FR-9, FR-10 and Acceptance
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

const DEVEL_VERSION_SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/flatpak/devel-version.sh");

/// A command that runs in the given Git repository. It drops the variables a Git hook sets, so a
/// test run from a hook cannot reach the repository of the hook.
fn in_repository(program: &str, repository: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(repository)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    command
}

/// The standard output of a Git command in the given repository, which must pass.
fn git(repository: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
    let output = in_repository("git", repository)
        .args(args)
        .envs(env.iter().copied())
        .output()
        .expect("git runs");
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).expect("git prints UTF-8")
}

/// A temporary Git repository with one commit, of a `Cargo.toml` with the given text. Its
/// committer date is 23:30 on 2026-12-18 at UTC-5, which is 04:30 on 2026-12-19 in UTC.
fn commit_with(cargo_toml: &str) -> TempDir {
    let repository = TempDir::new().expect("a temporary folder");
    let path = repository.path();
    fs::write(path.join("Cargo.toml"), cargo_toml).expect("the Cargo.toml is written");
    git(path, &["init", "--quiet"], &[]);
    git(path, &["add", "Cargo.toml"], &[]);
    git(
        path,
        &[
            "-c",
            "user.name=Shuriken Tests",
            "-c",
            "user.email=tests@shuriken.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--message",
            "One commit",
        ],
        &[("GIT_COMMITTER_DATE", "2026-12-18T23:30:00-05:00")],
    );
    repository
}

/// Runs the devel version script in the given Git repository, in a local zone five hours behind
/// UTC, so a date the script does not turn into UTC shows.
fn run_devel_version(repository: &Path) -> Output {
    in_repository("bash", repository)
        .arg(DEVEL_VERSION_SCRIPT)
        .env("TZ", "EST5")
        .env_remove("GITHUB_ACTIONS")
        .output()
        .expect("bash runs the devel version script")
}

#[test]
fn the_version_script_prints_the_package_version_the_commit_and_its_utc_day() {
    let repository = commit_with(
        "[workspace.package]\nversion = \"9.9.9\"\n\n[package]\nname = \"fixture\"\nversion = \"1.2.3\"\n",
    );
    let commit = git(repository.path(), &["rev-parse", "HEAD"], &[]);

    let output = run_devel_version(repository.path());

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("1.2.3+devel.{} 2026-12-19\n", &commit[..7])
    );
}

#[test]
fn the_version_script_fails_without_a_quoted_package_version() {
    let repository = commit_with(
        "[workspace.package]\nversion = \"9.9.9\"\n\n[package]\nname = \"fixture\"\nversion.workspace = true\n",
    );

    let output = run_devel_version(repository.path());

    assert!(!output.status.success(), "{output:?}");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("has no quoted version"), "{error}");
    assert!(output.stdout.is_empty(), "{output:?}");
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
    let job_guard = "    if: github.event.workflow_run.event == 'push' \
                     && github.event.workflow_run.conclusion == 'success'";
    assert!(DEVEL_WORKFLOW.lines().any(|line| line == job_guard));
}

#[test]
fn the_devel_workflow_queues_and_never_cancels() {
    assert!(has_line(DEVEL_WORKFLOW, "group: devel"));
    assert!(has_line(DEVEL_WORKFLOW, "cancel-in-progress: false"));
    assert!(!has_line(DEVEL_WORKFLOW, "cancel-in-progress: true"));
}

/// The steps of a workflow's job: the parts of its text that each start at a line of six spaces
/// and `-`, then a space or the line end, without the text above the first.
fn steps(workflow: &str) -> Vec<&str> {
    let mut starts = Vec::new();
    let mut offset = 0;
    for line in workflow.split_inclusive('\n') {
        let entry = line
            .strip_prefix("      -")
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace));
        if entry {
            starts.push(offset);
        }
        offset += line.len();
    }
    let ends = starts.iter().skip(1).copied().chain([workflow.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|(&start, end)| &workflow[start..end])
        .collect()
}

#[test]
fn steps_splits_at_each_step_and_leaves_out_the_text_above() {
    let workflow = "jobs:
  check:
    steps:
      - name: A
        run: |
          echo a

      - if: always()
        uses: b@v1
      -
        uses: c@v1
";
    assert_eq!(
        steps(workflow),
        [
            "      - name: A\n        run: |\n          echo a\n\n",
            "      - if: always()\n        uses: b@v1\n",
            "      -\n        uses: c@v1\n",
        ]
    );
}

#[test]
fn every_step_after_the_tip_check_runs_only_for_the_tip() {
    let steps = steps(DEVEL_WORKFLOW);
    let (tip_check, others) = steps.split_first().expect("the devel workflow has steps");
    assert!(has_line(tip_check, "id: tip"), "{tip_check}");
    assert!(tip_check.contains("echo \"newest=true\""), "{tip_check}");
    assert!(!others.is_empty());
    let guarded = |step: &str| {
        step.lines().any(|line| {
            let key = line.trim().trim_start_matches("- ");
            key.starts_with("if:") && key.contains("steps.tip.outputs.newest == 'true'")
        })
    };
    for step in others {
        assert!(guarded(step), "{step}");
    }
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
fn the_devel_run_counts_only_a_successful_marker_step() {
    assert!(DEVEL_WORKFLOW.contains("and .conclusion == \"success\""));
    let below_marker = REPOSITORY_WORKFLOW
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "- name: Confirm devel is published")
        .nth(1);
    assert_eq!(below_marker, Some("if: steps.check.outputs.devel != ''"));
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
    assert!(has_line(BUILD_WORKFLOW, "upload-artifact: true"));
    assert!(has_line(
        BUILD_WORKFLOW,
        "artifact-name: ${{ inputs.bundle }}"
    ));
    assert!(
        !CI_WORKFLOW
            .lines()
            .any(|line| line.trim_start().starts_with("bundle:"))
    );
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

const APP_MAIN: &str = include_str!("../src/main.rs");

#[test]
fn the_app_reads_the_variable_the_devel_build_sets() {
    assert!(APP_MAIN.contains("option_env!(\"SHURIKEN_DEVEL_VERSION\")"));
    for env_line in [
        "SHURIKEN_DEVEL_VERSION: '${devel_version}'",
        "SHURIKEN_DEVEL_DATE: '${devel_date}'",
    ] {
        assert!(BUILD_WORKFLOW.contains(env_line), "{env_line}");
    }
}

/// The script of the named step of a workflow: the lines of its `run: |` block, without their
/// indent.
fn step_script(workflow: &str, name: &str) -> String {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let heading = format!("- name: {name}");
    let mut lines = workflow
        .lines()
        .skip_while(|line| line.trim() != heading)
        .skip_while(|line| line.trim() != "run: |");
    let Some(run) = lines.next() else {
        return String::new();
    };
    let block: Vec<&str> = lines
        .take_while(|line| line.trim().is_empty() || indent(line) > indent(run))
        .collect();
    let block_indent = block
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| indent(line))
        .min()
        .unwrap_or(0);
    block
        .iter()
        .map(|line| line.get(block_indent..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Runs the script of the Repository workflow's step `Download the devel bundle` as GitHub runs
/// it, below the given shell function `gh`. Returns its output and the step outputs it wrote.
fn download_devel_bundle(gh: &str) -> (Output, String) {
    let folder = TempDir::new().expect("a temporary folder");
    let step_outputs = folder.path().join("step-outputs");
    fs::write(&step_outputs, "").expect("the step outputs file is written");
    let script = format!(
        "{gh}\n{}",
        step_script(REPOSITORY_WORKFLOW, "Download the devel bundle")
    );
    let output = Command::new("bash")
        .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", &script])
        .current_dir(folder.path())
        .env_remove("BASH_ENV")
        .env("TMPDIR", folder.path())
        .env("GITHUB_OUTPUT", &step_outputs)
        .env("GITHUB_REPOSITORY", "marc0der/shuriken")
        .env("DEVEL_BUNDLE", "io.github.marc0der.Shuriken-devel.flatpak")
        .output()
        .expect("bash runs the step's script");
    let written = fs::read_to_string(&step_outputs).expect("the step outputs file is read");
    (output, written)
}

#[test]
fn the_repository_workflow_tells_a_missing_prerelease_from_a_failed_read() {
    assert!(REPOSITORY_WORKFLOW.contains("release not found"));

    let missing = "gh() { echo 'release not found' >&2; return 1; }";
    let (output, written) = download_devel_bundle(missing);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(written, "state=none\n");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("::warning::"), "{stdout}");

    let without_bundle = "gh() { echo io.github.marc0der.Shuriken-0.1.0.flatpak; }";
    let (output, written) = download_devel_bundle(without_bundle);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(written, "state=none\n");

    let failed_read = "gh() { printf 'HTTP 502: Bad Gateway\\n(https://api.github.com/graphql)\\n' >&2; return 1; }";
    let (output, written) = download_devel_bundle(failed_read);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(written, "state=failed\n");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let warning = "::warning::The devel prerelease could not be read, so the run publishes stable \
                   only. gh said: HTTP 502: Bad Gateway (https://api.github.com/graphql)";
    assert!(stdout.lines().any(|line| line == warning), "{stdout}");

    let (output, written) = download_devel_bundle("gh() { return 1; }");
    assert!(output.status.success(), "{output:?}");
    assert_eq!(written, "state=failed\n");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("stable only. gh said: nothing\n"),
        "{stdout}"
    );
}
