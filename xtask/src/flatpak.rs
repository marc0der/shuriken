//! The Flatpak package's build commands (`specs/009-flatpak-package.md`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tool::{self, ToolError};

/// The repository root, which every path of the Flatpak commands is relative to.
pub(crate) const REPOSITORY_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

pub(crate) const APP_ID: &str = "io.github.marc0der.Shuriken";
const MANIFEST: &str = "flatpak/io.github.marc0der.Shuriken.yaml";
const CRATE_LIST: &str = "flatpak/cargo-sources.json";
/// The committed manifest with the checked-out commit, its date and its devel version filled in,
/// which Git ignores (FR-7).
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
pub(crate) enum FlatpakError {
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error("{file} has uncommitted changes: commit them before building")]
    Uncommitted { file: String },
    #[error("cannot read the manifest {}: {source}", manifest.display())]
    UnreadableManifest {
        manifest: PathBuf,
        source: io::Error,
    },
    #[error("the manifest {} has no single `{SOURCE_PATH_LINE}` line to fill the commit in under", manifest.display())]
    NoSingleSourcePath { manifest: PathBuf },
    #[error("the manifest {} has no single `{ENV_LINE}` line to fill the environment in under", manifest.display())]
    NoSingleEnvLine { manifest: PathBuf },
    #[error("the `Cargo.toml` of HEAD has no quoted `version` in its `[package]` table")]
    NoPackageVersion,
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
pub(crate) fn sources_command() -> Command {
    in_repository_root("flatpak-cargo-generator", &["Cargo.lock", "-o", CRATE_LIST])
}

/// The command that lists the manifest and the crate list when either differs from the commit
/// (`specs/014-devel-channel.md`, FR-12).
fn status_command() -> Command {
    in_repository_root(
        "git",
        &["status", "--porcelain", "--", MANIFEST, CRATE_LIST],
    )
}

/// The path of the first file that `git status --porcelain` lists in `status`, or `None` when it
/// lists none.
fn uncommitted(status: &str) -> Option<&str> {
    status.lines().next().and_then(|line| line.get(3..))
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

/// The command that prints the checked-out commit's `Cargo.toml`.
fn package_command() -> Command {
    in_repository_root("git", &["show", "HEAD:Cargo.toml"])
}

/// The quoted `version` value of the `[package]` table of `cargo_toml`, or `None` when that table
/// has none.
fn package_version(cargo_toml: &str) -> Option<&str> {
    let mut in_package = false;
    for line in cargo_toml.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() == "version" {
            return value
                .trim()
                .strip_prefix('"')
                .and_then(|value| value.strip_suffix('"'));
        }
    }
    None
}

/// The devel version of `commit` built from `version`: `<version>+devel.<first seven characters
/// of commit>` (`specs/014-devel-channel.md`, Terms).
fn devel_version(version: &str, commit: &str) -> String {
    let short_commit: String = commit.chars().take(7).collect();
    format!("{version}+devel.{short_commit}")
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
pub(crate) fn fill_commit(manifest: &str, commit: &str) -> Option<String> {
    insert_below_single(manifest, SOURCE_PATH_LINE, &format!("commit: {commit}"))
}

/// `manifest` with the environment variable `<name>: '<value>'` under its single
/// `CARGO_NET_OFFLINE: 'true'` line, at that line's indent, or `None` when it has no such line or
/// several.
fn fill_env(manifest: &str, name: &str, value: &str) -> Option<String> {
    insert_below_single(manifest, ENV_LINE, &format!("{name}: '{value}'"))
}

/// `manifest` with `SHURIKEN_DEVEL_VERSION` and `SHURIKEN_DEVEL_DATE` filled in by `fill_env`.
fn fill_devel_env(manifest: &str, devel_version: &str, date: &str) -> Option<String> {
    let with_date = fill_env(manifest, "SHURIKEN_DEVEL_DATE", date)?;
    fill_env(&with_date, "SHURIKEN_DEVEL_VERSION", devel_version)
}

/// The committed manifest `text`, read from `manifest`, with `commit`, its devel version built
/// from the package version of `cargo_toml`, and its `date` filled in. `commit` and `date` may end
/// with the line end of `git`'s output.
fn filled_manifest(
    manifest: &Path,
    text: &str,
    commit: &str,
    date: &str,
    cargo_toml: &str,
) -> Result<String, FlatpakError> {
    let commit = commit.trim();
    let version = package_version(cargo_toml).ok_or(FlatpakError::NoPackageVersion)?;
    let with_commit =
        fill_commit(text, commit).ok_or_else(|| FlatpakError::NoSingleSourcePath {
            manifest: manifest.to_owned(),
        })?;
    fill_devel_env(&with_commit, &devel_version(version, commit), date.trim()).ok_or_else(|| {
        FlatpakError::NoSingleEnvLine {
            manifest: manifest.to_owned(),
        }
    })
}

/// Builds the bundle of the checked-out commit and returns its path (FR-8).
pub(crate) fn build() -> Result<PathBuf, FlatpakError> {
    let root = Path::new(REPOSITORY_ROOT);
    let status = tool::run(status_command())?;
    if let Some(file) = uncommitted(&status) {
        return Err(FlatpakError::Uncommitted {
            file: file.to_owned(),
        });
    }
    let commit = tool::run(commit_command())?;
    let date = tool::run(date_command())?;
    let cargo_toml = tool::run(package_command())?;
    let manifest = root.join(MANIFEST);
    let text =
        fs::read_to_string(&manifest).map_err(|source| FlatpakError::UnreadableManifest {
            manifest: manifest.clone(),
            source,
        })?;
    let filled = filled_manifest(&manifest, &text, &commit, &date, &cargo_toml)?;
    let filled_path = root.join(FILLED_MANIFEST);
    fs::write(&filled_path, filled).map_err(|source| FlatpakError::UnwritableManifest {
        manifest: filled_path,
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
    fn uncommitted_names_the_file_of_the_first_status_line() {
        assert_eq!(
            uncommitted(
                " M flatpak/cargo-sources.json\n?? flatpak/io.github.marc0der.Shuriken.yaml\n"
            ),
            Some("flatpak/cargo-sources.json")
        );
    }

    #[test]
    fn uncommitted_gives_nothing_for_empty_status() {
        assert_eq!(uncommitted(""), None);
    }

    #[test]
    fn a_dirty_file_error_names_the_file_and_its_changes() {
        let message = FlatpakError::Uncommitted {
            file: "flatpak/cargo-sources.json".to_owned(),
        }
        .to_string();

        assert!(
            message.starts_with("flatpak/cargo-sources.json has ")
                && message.contains(" uncommitted changes"),
            "{message}"
        );
    }

    #[test]
    fn the_status_of_the_manifest_and_crate_list_is_read_from_git_in_the_repository_root() {
        let command = status_command();

        assert_eq!(command.get_program(), "git");
        assert_eq!(
            arguments(&command),
            [
                "status",
                "--porcelain",
                "--",
                "flatpak/io.github.marc0der.Shuriken.yaml",
                "flatpak/cargo-sources.json",
            ]
        );
        assert_runs_in_the_repository_root(&command);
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
    fn the_committed_manifest_takes_the_devel_version_and_date() {
        let manifest = fs::read_to_string(Path::new(REPOSITORY_ROOT).join(MANIFEST)).unwrap();

        let filled = fill_devel_env(&manifest, "0.1.0+devel.873c1ae", "2026-12-18").unwrap();

        assert!(
            filled.contains(
                "\n        CARGO_NET_OFFLINE: 'true'\n        SHURIKEN_DEVEL_VERSION: '0.1.0+devel.873c1ae'\n        SHURIKEN_DEVEL_DATE: '2026-12-18'\n"
            ),
            "{filled}"
        );
    }

    #[test]
    fn the_filled_manifest_carries_the_commit_and_the_devel_variables() {
        let manifest = Path::new(REPOSITORY_ROOT).join(MANIFEST);
        let text = fs::read_to_string(&manifest).unwrap();
        let added = [
            "commit: 873c1ae0d4f1",
            "SHURIKEN_DEVEL_VERSION: '0.1.0+devel.873c1ae'",
            "SHURIKEN_DEVEL_DATE: '2026-12-18'",
        ];

        let filled = filled_manifest(
            &manifest,
            &text,
            "873c1ae0d4f1\n",
            "2026-12-18\n",
            "[package]\nname = \"shuriken\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();

        for line in added {
            assert_eq!(
                filled
                    .lines()
                    .filter(|filled_line| filled_line.trim() == line)
                    .count(),
                1,
                "{line} in {filled}"
            );
        }
        let without_added: String = filled
            .split_inclusive('\n')
            .filter(|filled_line| !added.contains(&filled_line.trim()))
            .collect();
        assert_eq!(without_added, text);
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
    fn devel_version_appends_the_first_seven_characters_of_the_commit() {
        assert_eq!(
            devel_version("0.1.0", "873c1ae0d4f1"),
            "0.1.0+devel.873c1ae"
        );
    }

    #[test]
    fn devel_version_keeps_a_commit_shorter_than_seven_characters() {
        assert_eq!(devel_version("1.2.3", "abc"), "1.2.3+devel.abc");
    }

    #[test]
    fn package_version_reads_the_version_of_the_package_table() {
        let cargo_toml = "\
[package]
name = \"shuriken\"
version = \"0.1.0\"

[dependencies]
version = \"9.9.9\"
";

        assert_eq!(package_version(cargo_toml), Some("0.1.0"));
    }

    #[test]
    fn package_version_ignores_a_version_outside_the_package_table() {
        let cargo_toml = "\
[workspace.package]
version = \"9.9.9\"

[package]
name = \"shuriken\"
";

        assert_eq!(package_version(cargo_toml), None);
    }

    #[test]
    fn package_version_gives_nothing_for_an_unquoted_version() {
        assert_eq!(package_version("[package]\nversion = 1\n"), None);
    }

    #[test]
    fn package_version_gives_nothing_for_an_inherited_version() {
        assert_eq!(
            package_version("[package]\nversion.workspace = true\n"),
            None
        );
    }

    #[test]
    fn package_version_reads_the_committed_cargo_toml() {
        let cargo_toml = fs::read_to_string(Path::new(REPOSITORY_ROOT).join("Cargo.toml")).unwrap();

        let version = package_version(&cargo_toml).unwrap();

        assert!(
            cargo_toml.starts_with(&format!(
                "[package]\nname = \"shuriken\"\nversion = \"{version}\"\n"
            )),
            "{version}"
        );
    }

    #[test]
    fn the_devel_version_script_agrees_with_the_local_build() {
        let cargo_toml = tool::run(package_command()).unwrap();
        let commit = tool::run(commit_command()).unwrap();
        let date = tool::run(date_command()).unwrap();
        let local_build_line = format!(
            "{} {}\n",
            devel_version(package_version(&cargo_toml).unwrap(), commit.trim()),
            date.trim()
        );

        let script_line =
            tool::run(in_repository_root("bash", &["flatpak/devel-version.sh"])).unwrap();

        assert_eq!(script_line, local_build_line);
    }

    #[test]
    fn the_package_is_read_from_git_in_the_repository_root() {
        let command = package_command();

        assert_eq!(command.get_program(), "git");
        assert_eq!(arguments(&command), ["show", "HEAD:Cargo.toml"]);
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
