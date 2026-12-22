//! The toolchain pin and the uploaded images of `specs/021-pixel-hashes.md` (FR-14, FR-15).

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

/// The lines of the step named `name`, from its `- name:` line to the next line at the step's
/// indent or less, which starts the next step, a comment above it or the next job.
fn step_named<'a>(workflow: &'a str, name: &str) -> Vec<&'a str> {
    let header = format!("- name: {name}");
    let mut lines = workflow.lines().skip_while(|line| line.trim() != header);
    let first = lines
        .next()
        .unwrap_or_else(|| panic!("ci.yml has no step named {name}"));
    let indent = first.len() - first.trim_start().len();
    let body = lines
        .take_while(|line| line.trim().is_empty() || line.len() - line.trim_start().len() > indent);
    std::iter::once(first).chain(body).collect()
}

fn offset_of_step(name: &str) -> usize {
    CI_WORKFLOW
        .find(&format!("- name: {name}\n"))
        .unwrap_or_else(|| panic!("ci.yml has no step named {name}"))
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

    assert!(offset_of_step("Clear the old actual images") < offset_of_step("Test"));
    assert!(offset_of_step("Test") < offset_of_step("Upload the actual images"));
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
