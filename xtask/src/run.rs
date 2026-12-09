//! A Layer B run: the profiles it covers, the tools it needs, the Shuriken it builds and the
//! evidence folders it prepares (`specs/003-ui-test-harness.md`, FR-10 and FR-13).

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use xtask::preflight::{self, PreflightError};
use xtask::profiles::{self, PROFILES, Profile, UnknownProfile};

const EVIDENCE_FOLDER: &str = "ui-evidence";
const SHURIKEN: &str = "shuriken";

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error(transparent)]
    UnknownProfile(#[from] UnknownProfile),
    #[error(transparent)]
    Preflight(#[from] PreflightError),
    #[error("cannot start `{} build`: {source}", cargo.display())]
    BuildNotStarted { cargo: PathBuf, source: io::Error },
    #[error("`{} build` of shuriken failed: {status}", cargo.display())]
    BuildFailed { cargo: PathBuf, status: ExitStatus },
    #[error("cannot find the running xtask executable: {0}")]
    NoExecutable(#[source] io::Error),
    #[error("{} lies in no build folder", xtask.display())]
    NoBuildFolder { xtask: PathBuf },
    #[error("the build left no shuriken at {}", shuriken.display())]
    NoShuriken { shuriken: PathBuf },
    #[error("cannot recreate the evidence folder {}: {source}", folder.display())]
    EvidenceFolder { folder: PathBuf, source: io::Error },
}

/// Where the build that runs this command keeps its outputs.
#[derive(Debug, PartialEq, Eq)]
struct BuildOutputs {
    shuriken: PathBuf,
    target: PathBuf,
}

impl BuildOutputs {
    /// Finds the outputs of the build that made `xtask`, at `target/<profile>/xtask`.
    fn of(xtask: &Path) -> Result<Self, RunError> {
        let no_build_folder = || RunError::NoBuildFolder {
            xtask: xtask.to_owned(),
        };
        let profile_folder = xtask.parent().ok_or_else(no_build_folder)?;
        let target = profile_folder.parent().ok_or_else(no_build_folder)?;
        let shuriken = profile_folder.join(SHURIKEN);
        if !shuriken.is_file() {
            return Err(RunError::NoShuriken { shuriken });
        }
        Ok(Self {
            shuriken,
            target: target.to_owned(),
        })
    }
}

/// Prepares a `cargo xtask ui-evidence` run of the profiles `names`, or of every profile when
/// `names` is empty: checks the tools, builds Shuriken and empties each profile's evidence folder.
///
/// # Errors
///
/// Returns [`RunError`] for an unknown profile name before anything else, then for a missing
/// tool before the build, then for a failed build or an evidence folder it cannot recreate.
pub fn evidence(names: &[String]) -> Result<(), RunError> {
    let profiles = selected_profiles(names)?;
    preflight::check(&env::var_os("PATH").unwrap_or_default())?;
    let cargo = cargo_program(env::var_os("CARGO"));
    build_shuriken(&cargo)?;
    let xtask = env::current_exe().map_err(RunError::NoExecutable)?;
    let outputs = BuildOutputs::of(&xtask)?;
    for profile in profiles {
        recreate_folder(&evidence_folder(&outputs.target, profile))?;
    }
    Ok(())
}

fn selected_profiles(names: &[String]) -> Result<Vec<&'static Profile>, UnknownProfile> {
    if names.is_empty() {
        return Ok(PROFILES.iter().collect());
    }
    names.iter().map(|name| profiles::profile(name)).collect()
}

/// The `cargo` that runs this command, as `cargo run` sets `CARGO`, else the one on `PATH`.
fn cargo_program(cargo_variable: Option<OsString>) -> PathBuf {
    cargo_variable
        .filter(|value| !value.is_empty())
        .map_or_else(|| PathBuf::from("cargo"), PathBuf::from)
}

fn build_shuriken(cargo: &Path) -> Result<(), RunError> {
    let status = Command::new(cargo)
        .args(["build", "--package", SHURIKEN, "--bin", SHURIKEN])
        .status()
        .map_err(|source| RunError::BuildNotStarted {
            cargo: cargo.to_owned(),
            source,
        })?;
    if !status.success() {
        return Err(RunError::BuildFailed {
            cargo: cargo.to_owned(),
            status,
        });
    }
    Ok(())
}

fn evidence_folder(target: &Path, profile: &Profile) -> PathBuf {
    target.join(EVIDENCE_FOLDER).join(profile.name)
}

/// Replaces `folder` with an empty one, so no file of an earlier run survives.
fn recreate_folder(folder: &Path) -> Result<(), RunError> {
    let removed = match fs::remove_dir_all(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    };
    removed
        .and_then(|()| fs::create_dir_all(folder))
        .map_err(|source| RunError::EvidenceFolder {
            folder: folder.to_owned(),
            source,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn profile_names(profiles: &[&Profile]) -> Vec<&'static str> {
        profiles.iter().map(|profile| profile.name).collect()
    }

    #[test]
    fn no_names_select_every_profile() {
        let selected = selected_profiles(&[]).unwrap();

        assert_eq!(selected.len(), PROFILES.len());
        assert!(selected.iter().copied().eq(PROFILES.iter()));
    }

    #[test]
    fn names_select_their_profiles_in_the_given_order() {
        let selected = selected_profiles(&names(&["tv-720", "deck-lcd"])).unwrap();

        assert_eq!(profile_names(&selected), ["tv-720", "deck-lcd"]);
    }

    #[test]
    fn an_unknown_name_fails_the_run_listing_every_profile() {
        let error = evidence(&names(&["tv-720", "nope"])).unwrap_err();

        let RunError::UnknownProfile(unknown) = &error else {
            panic!("expected an unknown profile, got {error:?}");
        };
        assert_eq!(unknown.name, "nope");
        assert!(error.to_string().contains("legion-go-2"), "{error}");
    }

    #[test]
    fn cargo_program_is_the_cargo_variable_when_set() {
        assert_eq!(
            cargo_program(Some("/nix/store/rust/bin/cargo".into())),
            PathBuf::from("/nix/store/rust/bin/cargo")
        );
    }

    #[test]
    fn cargo_program_falls_back_to_cargo_on_path() {
        assert_eq!(cargo_program(None), PathBuf::from("cargo"));
        assert_eq!(cargo_program(Some(OsString::new())), PathBuf::from("cargo"));
    }

    #[test]
    fn a_failing_build_fails_the_run() {
        let error = build_shuriken(Path::new("false")).unwrap_err();

        assert!(
            matches!(&error, RunError::BuildFailed { cargo, .. } if cargo == Path::new("false")),
            "{error:?}"
        );
    }

    #[test]
    fn a_build_that_cannot_start_names_the_cargo_it_tried() {
        let error = build_shuriken(Path::new("/nonexistent/cargo")).unwrap_err();

        assert!(
            matches!(&error, RunError::BuildNotStarted { .. }),
            "{error:?}"
        );
        assert!(error.to_string().contains("/nonexistent/cargo"), "{error}");
    }

    #[test]
    fn shuriken_lies_beside_xtask_below_the_target_folder() {
        let target = TempDir::new().unwrap();
        let debug = target.path().join("debug");
        fs::create_dir(&debug).unwrap();
        fs::write(debug.join("shuriken"), "").unwrap();

        let outputs = BuildOutputs::of(&debug.join("xtask")).unwrap();

        assert_eq!(
            outputs,
            BuildOutputs {
                shuriken: debug.join("shuriken"),
                target: target.path().to_owned(),
            }
        );
    }

    #[test]
    fn a_build_without_shuriken_names_where_it_looked() {
        let target = TempDir::new().unwrap();
        let shuriken = target.path().join("debug").join("shuriken");

        let error = BuildOutputs::of(&target.path().join("debug").join("xtask")).unwrap_err();

        assert!(
            matches!(&error, RunError::NoShuriken { shuriken: named } if *named == shuriken),
            "{error:?}"
        );
    }

    #[test]
    fn an_xtask_outside_a_build_folder_is_named() {
        let error = BuildOutputs::of(Path::new("/xtask")).unwrap_err();

        assert!(
            matches!(&error, RunError::NoBuildFolder { .. }),
            "{error:?}"
        );
        assert!(error.to_string().contains("/xtask"), "{error}");
    }

    #[test]
    fn a_profiles_evidence_folder_lies_in_ui_evidence() {
        let tv_720 = profiles::profile("tv-720").unwrap();

        assert_eq!(
            evidence_folder(Path::new("/work/target"), tv_720),
            PathBuf::from("/work/target/ui-evidence/tv-720")
        );
    }

    #[test]
    fn recreate_folder_creates_a_missing_folder() {
        let target = TempDir::new().unwrap();
        let folder = target.path().join("ui-evidence").join("tv-720");

        recreate_folder(&folder).unwrap();

        assert!(folder.is_dir());
    }

    #[test]
    fn recreate_folder_leaves_no_file_of_an_earlier_run() {
        let target = TempDir::new().unwrap();
        let folder = target.path().join("tv-720");
        fs::create_dir_all(folder.join("old")).unwrap();
        fs::write(folder.join("01-start.png"), "old").unwrap();

        recreate_folder(&folder).unwrap();

        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    }

    #[test]
    fn recreate_folder_names_a_folder_it_cannot_create() {
        let target = TempDir::new().unwrap();
        let blocker = target.path().join("a file");
        fs::write(&blocker, "").unwrap();
        let folder = blocker.join("tv-720");

        let error = recreate_folder(&folder).unwrap_err();

        assert!(
            matches!(&error, RunError::EvidenceFolder { folder: named, .. } if *named == folder),
            "{error:?}"
        );
        assert!(error.to_string().contains("a file"), "{error}");
    }
}
