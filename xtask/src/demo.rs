//! The `demo` command: Shuriken built from the checked-out commit and started on the demo
//! library, with a data folder of its own below `target/`, so a demo's watch progress and session
//! report never mix with the owner's (`specs/016-demo-library.md`, FR-8 to FR-10).

use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use crate::demo_library::DemoLibraryError;
use crate::run::{BuildFolders, RunError};

/// The folder below `target/` that Shuriken keeps its data in during a demo, as `XDG_DATA_HOME`.
const DEMO_DATA_FOLDER: &str = "demo";
const DATA_HOME_VARIABLE: &str = "XDG_DATA_HOME";
/// What a shell reports for a process that a signal ended, plus the signal's number.
const SIGNAL_STATUS_BASE: i32 = 128;

#[derive(Debug, thiserror::Error)]
pub(crate) enum DemoError {
    #[error(transparent)]
    Folder(#[from] DemoLibraryError),
    #[error("{} is no folder; run `cargo xtask demo-library` first", library.display())]
    NoLibrary { library: PathBuf },
    #[error(transparent)]
    Build(#[from] RunError),
    #[error("cannot start {}: {source}", shuriken.display())]
    NotStarted {
        shuriken: PathBuf,
        source: io::Error,
    },
}

/// The command that starts `shuriken` on `library`, with Shuriken's data folder below `target`.
fn shuriken_command(shuriken: &Path, library: &Path, target: &Path) -> Command {
    let mut command = Command::new(shuriken);
    command
        .arg(library)
        .env(DATA_HOME_VARIABLE, target.join(DEMO_DATA_FOLDER));
    command
}

/// Starts Shuriken on `library` and returns the status it ends with. `build` makes Shuriken and
/// gives its path with the folders it was built into, and `run` runs the command that starts it.
///
/// # Errors
///
/// Returns [`DemoError::NoLibrary`] when `library` is no folder, before it calls `build`, then
/// the error of `build`, then [`DemoError::NotStarted`] when `run` fails.
pub(crate) fn start(
    library: &Path,
    build: impl FnOnce() -> Result<(PathBuf, BuildFolders), RunError>,
    run: impl FnOnce(Command) -> io::Result<ExitStatus>,
) -> Result<ExitStatus, DemoError> {
    if !library.is_dir() {
        return Err(DemoError::NoLibrary {
            library: library.to_owned(),
        });
    }
    let (shuriken, folders) = build()?;
    run(shuriken_command(&shuriken, library, &folders.target))
        .map_err(|source| DemoError::NotStarted { shuriken, source })
}

/// The exit code `status` is, else 128 plus the number of the signal that ended the process, as a
/// shell reports it.
pub(crate) fn exit_code(status: ExitStatus) -> u8 {
    let code = status
        .code()
        .or_else(|| status.signal().map(|signal| SIGNAL_STATUS_BASE + signal));
    code.and_then(|code| u8::try_from(code).ok()).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    use tempfile::TempDir;

    const SIGINT: i32 = 2;
    const SIGKILL: i32 = 9;

    #[expect(clippy::unnecessary_wraps, reason = "debt: return the paths unwrapped")]
    fn built_in(target: &str) -> Result<(PathBuf, BuildFolders), RunError> {
        let xtask = Path::new(target).join("debug").join("xtask");
        Ok((
            PathBuf::from("/built/shuriken"),
            BuildFolders::of(&xtask).unwrap(),
        ))
    }

    fn exited(code: i32) -> ExitStatus {
        ExitStatus::from_raw(code << 8)
    }

    fn data_home(command: &Command) -> Option<&OsStr> {
        command
            .get_envs()
            .find(|(name, _)| *name == "XDG_DATA_HOME")
            .and_then(|(_, value)| value)
    }

    #[test]
    fn start_runs_the_built_shuriken_on_the_library() {
        let library = TempDir::new().unwrap();
        let mut started = Vec::new();

        let status = start(
            library.path(),
            || built_in("/work/target"),
            |command| {
                started.push(command);
                Ok(exited(0))
            },
        )
        .unwrap();

        assert!(status.success());
        let [command] = started.as_slice() else {
            panic!("expected one command, got {started:?}");
        };
        assert_eq!(command.get_program(), "/built/shuriken");
        assert_eq!(command.get_args().collect::<Vec<_>>(), [library.path()]);
    }

    #[test]
    fn start_gives_shuriken_the_demo_data_folder_below_the_target() {
        let library = TempDir::new().unwrap();
        let mut data_homes = Vec::new();

        start(
            library.path(),
            || built_in("/work/target"),
            |command| {
                data_homes.push(data_home(&command).map(OsStr::to_owned));
                Ok(exited(0))
            },
        )
        .unwrap();

        assert_eq!(data_homes, [Some("/work/target/demo".into())]);
    }

    #[test]
    fn start_gives_the_status_shuriken_ends_with() {
        let library = TempDir::new().unwrap();

        let status = start(
            library.path(),
            || built_in("/work/target"),
            |_| Ok(exited(3)),
        )
        .unwrap();

        assert_eq!(status.code(), Some(3));
    }

    #[test]
    fn start_without_a_library_builds_and_starts_nothing() {
        let folder = TempDir::new().unwrap();
        let library = folder.path().join("Demo");
        let mut built = false;
        let mut started = false;

        let error = start(
            &library,
            || {
                built = true;
                built_in("/work/target")
            },
            |_| {
                started = true;
                Ok(exited(0))
            },
        )
        .unwrap_err();

        assert!(
            matches!(&error, DemoError::NoLibrary { library: named } if *named == library),
            "{error:?}"
        );
        assert!(
            error.to_string().contains("cargo xtask demo-library"),
            "{error}"
        );
        assert!(!built, "the build ran");
        assert!(!started, "Shuriken started");
    }

    #[test]
    fn start_on_a_file_is_start_without_a_library() {
        let folder = TempDir::new().unwrap();
        let file = folder.path().join("Demo");
        std::fs::write(&file, "").unwrap();

        let error = start(&file, || built_in("/work/target"), |_| Ok(exited(0))).unwrap_err();

        assert!(matches!(error, DemoError::NoLibrary { .. }), "{error:?}");
    }

    #[test]
    fn start_starts_nothing_when_the_build_fails() {
        let library = TempDir::new().unwrap();
        let mut started = false;

        let error = start(
            library.path(),
            || {
                Err(RunError::NoBuildFolder {
                    xtask: PathBuf::from("/xtask"),
                })
            },
            |_| {
                started = true;
                Ok(exited(0))
            },
        )
        .unwrap_err();

        assert!(
            matches!(error, DemoError::Build(RunError::NoBuildFolder { .. })),
            "{error:?}"
        );
        assert!(!started, "Shuriken started");
    }

    #[test]
    fn start_names_the_shuriken_it_cannot_start() {
        let library = TempDir::new().unwrap();

        let error = start(
            library.path(),
            || built_in("/work/target"),
            |_| Err(io::Error::from(io::ErrorKind::NotFound)),
        )
        .unwrap_err();

        assert!(
            matches!(&error, DemoError::NotStarted { shuriken, .. }
                if shuriken == Path::new("/built/shuriken")),
            "{error:?}"
        );
        assert!(error.to_string().contains("/built/shuriken"), "{error}");
    }

    #[test]
    fn exit_code_of_an_exit_is_its_code() {
        assert_eq!(exit_code(exited(0)), 0);
        assert_eq!(exit_code(exited(3)), 3);
        assert_eq!(exit_code(exited(255)), 255);
    }

    #[test]
    fn exit_code_of_a_signal_is_128_plus_its_number() {
        assert_eq!(exit_code(ExitStatus::from_raw(SIGINT)), 130);
        assert_eq!(exit_code(ExitStatus::from_raw(SIGKILL)), 137);
    }
}
