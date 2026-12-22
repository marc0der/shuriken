//! The toolchain pin of `specs/021-pixel-hashes.md` (FR-15).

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
