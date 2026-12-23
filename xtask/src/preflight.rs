//! The external tools and driver Layer B needs, checked before a run starts anything.
//!
//! The checks follow `specs/003-ui-test-harness.md`, FR-17 and Errors and edge cases, and the
//! playable clip of `specs/006-playback-overlays.md`, its override of 003 FR-3. It also holds the
//! lookup of one tool that the demo library shares (`specs/016-demo-library.md`, Errors and edge
//! cases).

use std::env;
use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The programs Layer B runs, each looked up on `PATH`.
const TOOLS: &[&str] = &[
    "gamescope",
    "gamescopectl",
    "xdotool",
    "xrdb",
    "ffmpeg",
    "ffprobe",
];

/// Set by `shell.nix` to the ICD file of Mesa's software Vulkan driver, lavapipe.
const LAVAPIPE_ICD_VARIABLE: &str = "SHURIKEN_LAVAPIPE_ICD";

/// Where NixOS installs lavapipe's ICD file when the system enables Mesa.
const SYSTEM_LAVAPIPE_ICD: &str = "/run/opengl-driver/share/vulkan/icd.d/lvp_icd.x86_64.json";

const EXECUTABLE_BITS: u32 = 0o111;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PreflightError {
    #[error("`{tool}` is not on PATH; run inside nix-shell, as shell.nix provides it")]
    MissingTool { tool: &'static str },
    #[error(
        "Mesa's software Vulkan driver is not at {}; run inside nix-shell, as shell.nix \
         provides it and sets {LAVAPIPE_ICD_VARIABLE}",
        icd.display()
    )]
    MissingDriver { icd: PathBuf },
}

/// Finds `gamescope`, `gamescopectl`, `xdotool`, `xrdb`, `ffmpeg` and `ffprobe` in `path`, a
/// `PATH` value, and returns lavapipe's ICD file: the one `SHURIKEN_LAVAPIPE_ICD` names, else the
/// NixOS system one.
///
/// # Errors
///
/// Returns [`PreflightError::MissingTool`] for the first program no folder of `path` holds as an
/// executable file, then [`PreflightError::MissingDriver`] when the ICD file does not exist.
pub fn check(path: &OsStr) -> Result<PathBuf, PreflightError> {
    check_with_icd(path, env::var_os(LAVAPIPE_ICD_VARIABLE))
}

fn check_with_icd(
    path: &OsStr,
    lavapipe_icd_variable: Option<OsString>,
) -> Result<PathBuf, PreflightError> {
    for tool in TOOLS {
        find(tool, path)?;
    }
    let icd = lavapipe_icd(lavapipe_icd_variable);
    if !icd.is_file() {
        return Err(PreflightError::MissingDriver { icd });
    }
    Ok(icd)
}

fn lavapipe_icd(lavapipe_icd_variable: Option<OsString>) -> PathBuf {
    lavapipe_icd_variable
        .filter(|value| !value.is_empty())
        .map_or_else(|| PathBuf::from(SYSTEM_LAVAPIPE_ICD), PathBuf::from)
}

/// Finds `tool` in `path`, a `PATH` value, and returns the executable file of the first folder
/// that holds one.
///
/// # Errors
///
/// Returns [`PreflightError::MissingTool`] when no folder of `path` holds `tool` as an
/// executable file.
pub fn find(tool: &'static str, path: &OsStr) -> Result<PathBuf, PreflightError> {
    env::split_paths(path)
        .map(|folder| folder.join(tool))
        .find(|file| is_executable_file(file))
        .ok_or(PreflightError::MissingTool { tool })
}

fn is_executable_file(file: &Path) -> bool {
    file.metadata().is_ok_and(|metadata| {
        metadata.is_file() && metadata.permissions().mode() & EXECUTABLE_BITS != 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn write_file(file: &Path, mode: u32) {
        fs::write(file, "").unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
    }

    /// A folder holding every tool as an executable file, and a lavapipe ICD file.
    fn toolbox() -> TempDir {
        let folder = TempDir::new().unwrap();
        for tool in TOOLS {
            write_file(&folder.path().join(tool), 0o755);
        }
        write_file(&folder.path().join("lvp_icd.x86_64.json"), 0o644);
        folder
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "debt: return the `OsString` unwrapped"
    )]
    fn icd_in(folder: &TempDir) -> Option<OsString> {
        Some(folder.path().join("lvp_icd.x86_64.json").into_os_string())
    }

    #[test]
    fn an_empty_path_names_gamescope_and_shell_nix() {
        let error = check(OsStr::new("")).unwrap_err();

        assert_eq!(error, PreflightError::MissingTool { tool: "gamescope" });
        let message = error.to_string();
        assert!(message.contains("`gamescope`"), "{message}");
        assert!(message.contains("shell.nix"), "{message}");
    }

    #[test]
    fn check_returns_the_icd_when_every_tool_is_on_path() {
        let toolbox = toolbox();
        let elsewhere = TempDir::new().unwrap();
        let path = env::join_paths([elsewhere.path(), toolbox.path()]).unwrap();

        let icd = check_with_icd(&path, icd_in(&toolbox)).unwrap();

        assert_eq!(icd, toolbox.path().join("lvp_icd.x86_64.json"));
    }

    #[test]
    fn check_names_the_one_missing_tool() {
        let toolbox = toolbox();
        fs::remove_file(toolbox.path().join("xdotool")).unwrap();

        let error = check_with_icd(toolbox.path().as_os_str(), icd_in(&toolbox)).unwrap_err();

        assert_eq!(error, PreflightError::MissingTool { tool: "xdotool" });
    }

    #[test]
    fn check_ignores_a_tool_that_is_not_executable() {
        let toolbox = toolbox();
        write_file(&toolbox.path().join("xrdb"), 0o644);

        let error = check_with_icd(toolbox.path().as_os_str(), icd_in(&toolbox)).unwrap_err();

        assert_eq!(error, PreflightError::MissingTool { tool: "xrdb" });
    }

    #[test]
    fn check_names_a_missing_ffmpeg_and_shell_nix() {
        let toolbox = toolbox();
        fs::remove_file(toolbox.path().join("ffmpeg")).unwrap();

        let error = check_with_icd(toolbox.path().as_os_str(), icd_in(&toolbox)).unwrap_err();

        assert_eq!(error, PreflightError::MissingTool { tool: "ffmpeg" });
        let message = error.to_string();
        assert!(message.contains("`ffmpeg`"), "{message}");
        assert!(message.contains("shell.nix"), "{message}");
    }

    #[test]
    fn check_names_a_missing_ffprobe() {
        let toolbox = toolbox();
        fs::remove_file(toolbox.path().join("ffprobe")).unwrap();

        let error = check_with_icd(toolbox.path().as_os_str(), icd_in(&toolbox)).unwrap_err();

        assert_eq!(error, PreflightError::MissingTool { tool: "ffprobe" });
    }

    #[test]
    fn check_names_a_missing_driver_and_shell_nix() {
        let toolbox = toolbox();
        let icd = toolbox.path().join("missing_icd.json");

        let error =
            check_with_icd(toolbox.path().as_os_str(), Some(icd.clone().into())).unwrap_err();

        assert_eq!(error, PreflightError::MissingDriver { icd: icd.clone() });
        let message = error.to_string();
        assert!(message.contains(&icd.display().to_string()), "{message}");
        assert!(message.contains("shell.nix"), "{message}");
        assert!(message.contains("SHURIKEN_LAVAPIPE_ICD"), "{message}");
    }

    #[test]
    fn find_returns_the_executable_of_the_first_folder_that_holds_one() {
        let first = TempDir::new().unwrap();
        let second = TempDir::new().unwrap();
        write_file(&first.path().join("ffmpeg"), 0o755);
        write_file(&second.path().join("ffmpeg"), 0o755);
        let path = env::join_paths([first.path(), second.path()]).unwrap();

        assert_eq!(find("ffmpeg", &path), Ok(first.path().join("ffmpeg")));
    }

    #[test]
    fn find_skips_a_file_that_is_not_executable() {
        let first = TempDir::new().unwrap();
        let second = TempDir::new().unwrap();
        write_file(&first.path().join("ffmpeg"), 0o644);
        write_file(&second.path().join("ffmpeg"), 0o755);
        let path = env::join_paths([first.path(), second.path()]).unwrap();

        assert_eq!(find("ffmpeg", &path), Ok(second.path().join("ffmpeg")));
    }

    #[test]
    fn find_names_the_tool_and_shell_nix_when_no_folder_holds_it() {
        let folder = TempDir::new().unwrap();
        write_file(&folder.path().join("ffprobe"), 0o755);

        let error = find("ffmpeg", folder.path().as_os_str()).unwrap_err();

        assert_eq!(error, PreflightError::MissingTool { tool: "ffmpeg" });
        let message = error.to_string();
        assert!(message.contains("`ffmpeg`"), "{message}");
        assert!(message.contains("shell.nix"), "{message}");
    }

    #[test]
    fn find_ignores_a_folder_named_like_the_tool() {
        let folder = TempDir::new().unwrap();
        fs::create_dir(folder.path().join("ffmpeg")).unwrap();

        assert_eq!(
            find("ffmpeg", folder.path().as_os_str()),
            Err(PreflightError::MissingTool { tool: "ffmpeg" })
        );
    }

    #[test]
    fn lavapipe_icd_is_the_variable_when_set() {
        assert_eq!(
            lavapipe_icd(Some("/nix/store/mesa/lvp.json".into())),
            PathBuf::from("/nix/store/mesa/lvp.json")
        );
    }

    #[test]
    fn lavapipe_icd_falls_back_to_the_system_driver() {
        assert_eq!(lavapipe_icd(None), PathBuf::from(SYSTEM_LAVAPIPE_ICD));
        assert_eq!(
            lavapipe_icd(Some(OsString::new())),
            PathBuf::from(SYSTEM_LAVAPIPE_ICD)
        );
    }
}
