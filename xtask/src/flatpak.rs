//! The Flatpak package's build commands (`specs/009-flatpak-package.md`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tool::{self, ToolError};

/// The repository root, which every path of the Flatpak commands is relative to.
const REPOSITORY_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

const APP_ID: &str = "io.github.marc0der.Shuriken";
const MANIFEST: &str = "flatpak/io.github.marc0der.Shuriken.yaml";
/// The committed manifest with the checked-out commit and its date filled in, which Git ignores
/// (FR-7).
const FILLED_MANIFEST: &str = "flatpak/io.github.marc0der.Shuriken.filled.yaml";
const OUTPUT_FOLDER: &str = "target/flatpak";
const BUNDLE: &str = "target/flatpak/io.github.marc0der.Shuriken.flatpak";
/// The Flatpak branch of the local build, which installs next to a release on `stable`
/// (`specs/013-devel-builds.md`, FR-2). The manifest's `default-branch` stays `stable`, so the
/// builder is given this one.
const BRANCH: &str = "devel";
/// The line that makes Shuriken's own source the checked-out repository.
const SOURCE_PATH_LINE: &str = "path: ..";
/// The line of Shuriken's module environment that the devel variables go under
/// (`specs/014-devel-channel.md`, Decision 'The filled-in manifest carries the devel version').
const ENV_LINE: &str = "CARGO_NET_OFFLINE: 'true'";

#[derive(Debug, thiserror::Error)]
pub enum FlatpakError {
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error("cannot read the manifest {}: {source}", manifest.display())]
    UnreadableManifest {
        manifest: PathBuf,
        source: io::Error,
    },
    #[error("the manifest {} has no single `{SOURCE_PATH_LINE}` line to fill the commit in under", manifest.display())]
    NoSingleSourcePath { manifest: PathBuf },
    #[error("the manifest {} has no single `{ENV_LINE}` line to fill the environment in under", manifest.display())]
    NoSingleEnvLine { manifest: PathBuf },
    #[error("cannot write the filled-in manifest {}: {source}", manifest.display())]
    UnwritableManifest {
        manifest: PathBuf,
        source: io::Error,
    },
    #[error("cannot create the output folder {}: {source}", folder.display())]
    OutputFolder { folder: PathBuf, source: io::Error },
}

/// A command that runs `program` with `arguments` in the repository root.
fn in_repository_root(program: &str, arguments: &[&str]) -> Command {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .current_dir(Path::new(REPOSITORY_ROOT));
    command
}

/// The command that writes the crate list `flatpak/cargo-sources.json` from `Cargo.lock` (FR-7).
pub fn sources_command() -> Command {
    in_repository_root(
        "flatpak-cargo-generator",
        &["Cargo.lock", "-o", "flatpak/cargo-sources.json"],
    )
}

/// The command that prints the checked-out commit.
fn commit_command() -> Command {
    in_repository_root("git", &["rev-parse", "HEAD"])
}

/// The command that prints the checked-out commit's committer date in UTC, as `YYYY-MM-DD`
/// (FR-10).
fn date_command() -> Command {
    let mut command = in_repository_root(
        "git",
        &[
            "show",
            "--no-patch",
            "--format=%cd",
            "--date=format-local:%Y-%m-%d",
            "HEAD",
        ],
    );
    command.env("TZ", "UTC");
    command
}

/// The command that builds the filled-in manifest on the branch `devel` into the build folder and
/// the repository of `target/flatpak` (FR-8).
fn builder_command() -> Command {
    let default_branch = format!("--default-branch={BRANCH}");
    in_repository_root(
        "flatpak-builder",
        &[
            "--user",
            "--arch=x86_64",
            &default_branch,
            "--sandbox",
            "--force-clean",
            "--disable-rofiles-fuse",
            "--install-deps-from=flathub",
            "--mirror-screenshots-url=https://dl.flathub.org/media",
            "--compose-url-policy=full",
            "--state-dir=target/flatpak/state",
            "--repo=target/flatpak/repo",
            "target/flatpak/build",
            FILLED_MANIFEST,
        ],
    )
}

/// The command that writes the bundle of the branch `devel` from the repository
/// `builder_command` fills (FR-8).
fn bundle_command() -> Command {
    in_repository_root(
        "flatpak",
        &[
            "build-bundle",
            "--arch=x86_64",
            "--runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo",
            "target/flatpak/repo",
            BUNDLE,
            APP_ID,
            BRANCH,
        ],
    )
}

/// `manifest` with `inserted` under its single line that trims to `anchor`, at that line's indent,
/// or `None` when it has no such line or several.
fn insert_below_single(manifest: &str, anchor: &str, inserted: &str) -> Option<String> {
    let is_anchor = |line: &str| line.trim() == anchor;
    let mut anchors = manifest
        .split_inclusive('\n')
        .filter(|line| is_anchor(line));
    let anchor_line = anchors.next()?;
    if anchors.next().is_some() {
        return None;
    }
    let indent = &anchor_line[..anchor_line.len() - anchor_line.trim_start().len()];
    let mut filled = String::new();
    for line in manifest.split_inclusive('\n') {
        filled.push_str(line);
        if is_anchor(line) {
            if !line.ends_with('\n') {
                filled.push('\n');
            }
            filled.push_str(&format!("{indent}{inserted}\n"));
        }
    }
    Some(filled)
}

/// `manifest` with `commit: <commit>` under its single `path: ..` line, at that line's indent,
/// or `None` when it has no such line or several.
pub fn fill_commit(manifest: &str, commit: &str) -> Option<String> {
    insert_below_single(manifest, SOURCE_PATH_LINE, &format!("commit: {commit}"))
}

/// `manifest` with the environment variable `<name>: '<value>'` under its single
/// `CARGO_NET_OFFLINE: 'true'` line, at that line's indent, or `None` when it has no such line or
/// several.
fn fill_env(manifest: &str, name: &str, value: &str) -> Option<String> {
    insert_below_single(manifest, ENV_LINE, &format!("{name}: '{value}'"))
}

/// Builds the bundle of the checked-out commit and returns its path (FR-8).
pub fn build() -> Result<PathBuf, FlatpakError> {
    let root = Path::new(REPOSITORY_ROOT);
    let commit = tool::run(commit_command())?;
    let date = tool::run(date_command())?;
    let manifest = root.join(MANIFEST);
    let text =
        fs::read_to_string(&manifest).map_err(|source| FlatpakError::UnreadableManifest {
            manifest: manifest.clone(),
            source,
        })?;
    let with_commit =
        fill_commit(&text, commit.trim()).ok_or_else(|| FlatpakError::NoSingleSourcePath {
            manifest: manifest.clone(),
        })?;
    let filled = fill_env(&with_commit, "SHURIKEN_DEVEL_DATE", date.trim())
        .ok_or(FlatpakError::NoSingleEnvLine { manifest })?;
    let filled_manifest = root.join(FILLED_MANIFEST);
    fs::write(&filled_manifest, filled).map_err(|source| FlatpakError::UnwritableManifest {
        manifest: filled_manifest,
        source,
    })?;
    let output = root.join(OUTPUT_FOLDER);
    fs::create_dir_all(&output).map_err(|source| FlatpakError::OutputFolder {
        folder: output,
        source,
    })?;
    tool::run_visibly(builder_command())?;
    tool::run_visibly(bundle_command())?;
    Ok(root.join(BUNDLE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    fn arguments(command: &Command) -> Vec<&str> {
        command
            .get_args()
            .map(|argument| argument.to_str().unwrap())
            .collect()
    }

    fn assert_runs_in_the_repository_root(command: &Command) {
        let folder = command.get_current_dir().unwrap();

        assert!(folder.join("Cargo.lock").is_file(), "{}", folder.display());
        assert!(folder.join(MANIFEST).is_file(), "{}", folder.display());
    }

    #[test]
    fn flatpak_sources_runs_the_cargo_generator() {
        assert_eq!(sources_command().get_program(), "flatpak-cargo-generator");
    }

    #[test]
    fn flatpak_sources_writes_the_crate_list_from_the_lock_file() {
        assert_eq!(
            arguments(&sources_command()),
            ["Cargo.lock", "-o", "flatpak/cargo-sources.json"]
        );
    }

    #[test]
    fn flatpak_sources_runs_in_the_repository_root() {
        assert_runs_in_the_repository_root(&sources_command());
    }

    const MANIFEST_TAIL: &str = "\
    sources:
      - type: git
        path: ..
      - cargo-sources.json
";

    #[test]
    fn the_commit_is_filled_in_under_the_source_path_at_its_indent() {
        assert_eq!(
            fill_commit(MANIFEST_TAIL, "b2a74208e27216428162d87e06aea13743a994ee").unwrap(),
            "\
    sources:
      - type: git
        path: ..
        commit: b2a74208e27216428162d87e06aea13743a994ee
      - cargo-sources.json
"
        );
    }

    #[test]
    fn the_commit_is_filled_in_under_a_source_path_on_the_last_line() {
        assert_eq!(
            fill_commit("  - type: git\n    path: ..", "abc").unwrap(),
            "  - type: git\n    path: ..\n    commit: abc\n"
        );
    }

    #[test]
    fn a_manifest_without_a_source_path_gets_no_commit() {
        assert_eq!(
            fill_commit("      - type: git\n        url: https://x\n", "abc"),
            None
        );
    }

    #[test]
    fn a_manifest_with_two_source_paths_gets_no_commit() {
        let manifest = format!("{MANIFEST_TAIL}{MANIFEST_TAIL}");

        assert_eq!(fill_commit(&manifest, "abc"), None);
    }

    #[test]
    fn the_committed_manifest_takes_the_commit() {
        let manifest = fs::read_to_string(Path::new(REPOSITORY_ROOT).join(MANIFEST)).unwrap();

        let filled = fill_commit(&manifest, "abc").unwrap();

        assert!(
            filled.contains("\n        path: ..\n        commit: abc\n"),
            "{filled}"
        );
    }

    #[test]
    fn the_commit_is_read_from_git_in_the_repository_root() {
        let command = commit_command();

        assert_eq!(command.get_program(), "git");
        assert_eq!(arguments(&command), ["rev-parse", "HEAD"]);
        assert_runs_in_the_repository_root(&command);
    }

    const MODULE_ENV: &str = "\
      env:
        CARGO_HOME: /run/build/shuriken/cargo
        CARGO_NET_OFFLINE: 'true'
        RUSTFLAGS: -L /app/lib
";

    #[test]
    fn fill_env_puts_the_variable_under_the_offline_line_at_its_indent() {
        assert_eq!(
            fill_env(MODULE_ENV, "SHURIKEN_DEVEL_DATE", "2026-12-18").unwrap(),
            "\
      env:
        CARGO_HOME: /run/build/shuriken/cargo
        CARGO_NET_OFFLINE: 'true'
        SHURIKEN_DEVEL_DATE: '2026-12-18'
        RUSTFLAGS: -L /app/lib
"
        );
    }

    #[test]
    fn fill_env_gives_nothing_without_the_offline_line() {
        assert_eq!(
            fill_env(
                "      env:\n        CARGO_HOME: x\n",
                "SHURIKEN_DEVEL_DATE",
                "d"
            ),
            None
        );
    }

    #[test]
    fn fill_env_gives_nothing_with_two_offline_lines() {
        let manifest = format!("{MODULE_ENV}{MODULE_ENV}");

        assert_eq!(fill_env(&manifest, "SHURIKEN_DEVEL_DATE", "d"), None);
    }

    #[test]
    fn fill_env_fills_the_committed_manifest_in_the_shuriken_module() {
        let manifest = fs::read_to_string(Path::new(REPOSITORY_ROOT).join(MANIFEST)).unwrap();

        let filled = fill_env(&manifest, "SHURIKEN_DEVEL_DATE", "2026-12-18").unwrap();

        assert!(
            filled.contains(
                "\n        CARGO_NET_OFFLINE: 'true'\n        SHURIKEN_DEVEL_DATE: '2026-12-18'\n"
            ),
            "{filled}"
        );
    }

    #[test]
    fn the_commit_date_is_read_from_git_in_utc() {
        let command = date_command();

        assert_eq!(command.get_program(), "git");
        assert_eq!(
            arguments(&command),
            [
                "show",
                "--no-patch",
                "--format=%cd",
                "--date=format-local:%Y-%m-%d",
                "HEAD",
            ]
        );
        assert_eq!(
            command.get_envs().collect::<Vec<_>>(),
            [(OsStr::new("TZ"), Some(OsStr::new("UTC")))]
        );
        assert_runs_in_the_repository_root(&command);
    }

    #[test]
    fn the_builder_builds_the_filled_manifest_on_devel_into_target_flatpak() {
        let command = builder_command();

        assert_eq!(command.get_program(), "flatpak-builder");
        assert_eq!(
            arguments(&command),
            [
                "--user",
                "--arch=x86_64",
                "--default-branch=devel",
                "--sandbox",
                "--force-clean",
                "--disable-rofiles-fuse",
                "--install-deps-from=flathub",
                "--mirror-screenshots-url=https://dl.flathub.org/media",
                "--compose-url-policy=full",
                "--state-dir=target/flatpak/state",
                "--repo=target/flatpak/repo",
                "target/flatpak/build",
                "flatpak/io.github.marc0der.Shuriken.filled.yaml",
            ]
        );
        assert_runs_in_the_repository_root(&command);
    }

    #[test]
    fn the_bundle_is_written_from_the_devel_branch_of_the_built_repository() {
        let command = bundle_command();

        assert_eq!(command.get_program(), "flatpak");
        assert_eq!(
            arguments(&command),
            [
                "build-bundle",
                "--arch=x86_64",
                "--runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo",
                "target/flatpak/repo",
                "target/flatpak/io.github.marc0der.Shuriken.flatpak",
                "io.github.marc0der.Shuriken",
                "devel",
            ]
        );
        assert_runs_in_the_repository_root(&command);
    }
}
