//! The toolchain pin, the `ui-diff` job and the uploaded images of `specs/021-pixel-hashes.md`
//! (FR-13 to FR-15).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use tempfile::TempDir;

const SHELL_NIX: &str = include_str!("../shell.nix");
const CI_WORKFLOW: &str = include_str!("../.github/workflows/ci.yml");

/// The revision that follows `nixpkgs/archive/` in the text, up to the next `.tar.gz`.
fn pinned_revision(text: &str) -> &str {
    let (_, after) = text
        .split_once("nixpkgs/archive/")
        .expect("the text pins a nixpkgs archive");
    let (revision, _) = after
        .split_once(".tar.gz")
        .expect("the archive is a .tar.gz");
    revision
}

#[test]
fn shell_nix_and_ci_pin_one_nixpkgs_revision() {
    let revision = pinned_revision(SHELL_NIX);
    assert!(
        revision.len() == 40 && revision.chars().all(|c| c.is_ascii_hexdigit()),
        "shell.nix pins {revision:?}, not a commit hash"
    );

    let nix_paths: Vec<&str> = CI_WORKFLOW
        .lines()
        .filter(|line| line.trim_start().starts_with("nix_path:"))
        .collect();
    assert!(!nix_paths.is_empty(), "ci.yml sets no nix_path");
    for line in nix_paths {
        assert!(
            line.contains(&format!("nixpkgs/archive/{revision}.tar.gz")),
            "{line}"
        );
    }

    assert!(!CI_WORKFLOW.contains("channel:"));
}

/// Whether the text has a line that, without its indent, is the given line.
fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|candidate| candidate.trim() == line)
}

/// The lines of the block whose first line, without its indent, is `header`, up to the next line
/// at the block's indent or less, which starts the next block, a comment above it or the next job.
fn block_headed<'a>(workflow: &'a str, header: &str) -> Vec<&'a str> {
    let mut lines = workflow.lines().skip_while(|line| line.trim() != header);
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("no line {header:?} in\n{workflow}"));
    let indent = first.len() - first.trim_start().len();
    let body = lines
        .take_while(|line| line.trim().is_empty() || line.len() - line.trim_start().len() > indent);
    std::iter::once(first).chain(body).collect()
}

fn step_named<'a>(workflow: &'a str, name: &str) -> Vec<&'a str> {
    block_headed(workflow, &format!("- name: {name}"))
}

fn job_named<'a>(workflow: &'a str, id: &str) -> Vec<&'a str> {
    block_headed(workflow, &format!("{id}:"))
}

fn offset_of_step(text: &str, name: &str) -> usize {
    text.find(&format!("- name: {name}\n"))
        .unwrap_or_else(|| panic!("no step named {name} in\n{text}"))
}

/// The script of the step's `run: |` block, without the block's indent.
fn run_script(step: &[&str]) -> String {
    let start = step
        .iter()
        .position(|line| line.trim() == "run: |")
        .expect("the step has a `run: |` block")
        + 1;
    let indent = step[start].len() - step[start].trim_start().len();
    let lines: Vec<&str> = step[start..]
        .iter()
        .map(|line| line.get(indent..).unwrap_or(""))
        .collect();
    lines.join("\n") + "\n"
}

#[test]
fn a_failed_test_step_uploads_the_actual_images() {
    let clear = step_named(CI_WORKFLOW, "Clear the old actual images").join("\n");
    let test = step_named(CI_WORKFLOW, "Test").join("\n");
    let upload = step_named(CI_WORKFLOW, "Upload the actual images").join("\n");

    assert!(has_line(&test, "id: test"), "{test}");
    assert!(
        has_line(&test, "run: nix-shell --run \"cargo test --workspace\""),
        "{test}"
    );
    assert!(
        has_line(&clear, "run: rm -rf target/tmp/ui-snapshots"),
        "{clear}"
    );
    for line in [
        "if: failure() && steps.test.outcome == 'failure'",
        "uses: actions/upload-artifact@v7",
        "name: ui-actual",
        "path: target/tmp/ui-snapshots/**/*.actual.png",
        "retention-days: 14",
    ] {
        assert!(has_line(&upload, line), "{line}\n{upload}");
    }

    let clear_at = offset_of_step(CI_WORKFLOW, "Clear the old actual images");
    let test_at = offset_of_step(CI_WORKFLOW, "Test");
    let upload_at = offset_of_step(CI_WORKFLOW, "Upload the actual images");
    assert!(clear_at < test_at);
    assert!(test_at < upload_at);
}

#[test]
fn step_named_stops_at_the_next_step_and_at_a_comment_above_it() {
    let workflow = "jobs:
  check:
    steps:
      - name: A
        id: a
        run: |
          echo a

      # About B.
      - name: B
        id: b
";
    assert_eq!(
        step_named(workflow, "A"),
        [
            "      - name: A",
            "        id: a",
            "        run: |",
            "          echo a",
            ""
        ]
    );
    assert_eq!(
        step_named(workflow, "B"),
        ["      - name: B", "        id: b"]
    );
}

#[test]
fn job_named_stops_at_the_next_job_and_at_a_comment_above_it() {
    let workflow = "jobs:
  first:
    needs: second
    steps:
      - name: A

  # About second.
  second:
    runs-on: ubuntu-latest
";
    assert_eq!(
        job_named(workflow, "first"),
        [
            "  first:",
            "    needs: second",
            "    steps:",
            "      - name: A",
            ""
        ]
    );
    assert_eq!(
        job_named(workflow, "second"),
        ["  second:", "    runs-on: ubuntu-latest"]
    );
}

#[test]
fn run_script_is_the_block_without_its_indent() {
    let step = [
        "      - name: A",
        "        run: |",
        "          if true; then",
        "            echo a",
        "          fi",
        "",
    ];
    assert_eq!(run_script(&step), "if true; then\n  echo a\nfi\n\n");
}

#[test]
fn the_ui_diff_job_draws_changed_hash_files_only() {
    let hashes = job_named(CI_WORKFLOW, "hashes").join("\n");
    for line in [
        "if: github.event_name == 'pull_request'",
        "fetch-depth: 2",
        "changed: ${{ steps.diff.outputs.changed }}",
    ] {
        assert!(has_line(&hashes, line), "{line}\n{hashes}");
    }
    let look = step_named(&hashes, "Look for a changed hash file").join("\n");
    assert!(has_line(&look, "id: diff"), "{look}");
    assert!(
        has_line(
            &look,
            "git diff --quiet HEAD^1 HEAD -- 'tests/snapshots/*.txt' || status=$?"
        ),
        "{look}"
    );

    let ui_diff = job_named(CI_WORKFLOW, "ui-diff").join("\n");
    for line in [
        "needs: hashes",
        "if: needs.hashes.outputs.changed == 'true'",
        "fetch-depth: 0",
        "- uses: cachix/install-nix-action@v32",
    ] {
        assert!(has_line(&ui_diff, line), "{line}\n{ui_diff}");
    }
    let nix_toolchain = step_named(&ui_diff, "Name the Nix toolchain").join("\n");
    assert!(has_line(&nix_toolchain, "id: nix-cc"), "{nix_toolchain}");
    let cache = step_named(&ui_diff, "Restore the cargo cache").join("\n");
    assert!(
        has_line(&cache, "uses: actions/cache/restore@v6"),
        "{cache}"
    );

    let draw = step_named(&ui_diff, "Draw the changed states").join("\n");
    assert!(
        has_line(&draw, "run: nix-shell --run \"cargo xtask ui-diff HEAD^1\""),
        "{draw}"
    );
    let summary = step_named(&ui_diff, "Add the summary to the run").join("\n");
    for line in [
        "if: always()",
        "if [ -f target/ui-diff/summary.md ]; then",
        "cat target/ui-diff/summary.md >> \"$GITHUB_STEP_SUMMARY\"",
    ] {
        assert!(has_line(&summary, line), "{line}\n{summary}");
    }
    let upload = step_named(&ui_diff, "Upload the images").join("\n");
    for line in [
        "if: always()",
        "uses: actions/upload-artifact@v7",
        "name: ui-diff",
        "path: target/ui-diff/",
        "retention-days: 14",
    ] {
        assert!(has_line(&upload, line), "{line}\n{upload}");
    }

    let restore_at = offset_of_step(&ui_diff, "Restore the cargo cache");
    let draw_at = offset_of_step(&ui_diff, "Draw the changed states");
    let summary_at = offset_of_step(&ui_diff, "Add the summary to the run");
    let upload_at = offset_of_step(&ui_diff, "Upload the images");
    assert!(restore_at < draw_at);
    assert!(draw_at < summary_at);
    assert!(summary_at < upload_at);
}

#[test]
fn the_hashes_job_reports_a_change_only_when_git_diff_exits_1() {
    let hashes = job_named(CI_WORKFLOW, "hashes").join("\n");
    let script = run_script(&step_named(&hashes, "Look for a changed hash file"));

    let folder = TempDir::new().expect("a temporary folder");
    let git = folder.path().join("git");
    let arguments = folder.path().join("arguments");
    let output = folder.path().join("output");
    fs::write(
        &git,
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$FAKE_GIT_ARGUMENTS\"\nexit \"$FAKE_GIT_STATUS\"\n",
    )
    .expect("the fake git is written");
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).expect("the fake git runs");
    let path = format!(
        "{}:{}",
        folder.path().display(),
        std::env::var("PATH").expect("PATH is set")
    );

    // GitHub runs a step's script with `bash -e`.
    let run_with_git_status = |status: &str| {
        fs::write(&output, "").expect("the output file is emptied");
        let result = Command::new("bash")
            .args(["-e", "-c", &script])
            .env("PATH", &path)
            .env("GITHUB_OUTPUT", &output)
            .env("FAKE_GIT_ARGUMENTS", &arguments)
            .env("FAKE_GIT_STATUS", status)
            .output()
            .expect("bash runs the script");
        let written = fs::read_to_string(&output).expect("the output file is read");
        (result.status.code(), written)
    };

    assert_eq!(
        run_with_git_status("0"),
        (Some(0), "changed=false\n".to_string())
    );
    assert_eq!(
        fs::read_to_string(&arguments).expect("the fake git recorded its arguments"),
        "diff\n--quiet\nHEAD^1\nHEAD\n--\ntests/snapshots/*.txt\n"
    );
    assert_eq!(
        run_with_git_status("1"),
        (Some(0), "changed=true\n".to_string())
    );
    assert_eq!(run_with_git_status("128"), (Some(128), String::new()));
}
