//! A Layer B run: the profiles it covers, the tools it needs, the Shuriken it builds, the
//! evidence folders it prepares, and Shuriken started in headless Gamescope at each profile's
//! size and scale (`specs/003-ui-test-harness.md`, FR-10, FR-12, FR-13, FR-16 and FR-17).

use std::env;
use std::ffi::OsString;
use std::fs::{self, DirBuilder, File};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use xtask::library::{self, GenerateError};
use xtask::preflight::{self, PreflightError};
use xtask::profiles::{self, PROFILES, Profile, UnknownProfile};

const EVIDENCE_FOLDER: &str = "ui-evidence";
const SHURIKEN: &str = "shuriken";
const GAMESCOPE: &str = "gamescope";
const RUNTIME_FOLDER: &str = "runtime";
const DATA_FOLDER: &str = "data";
const LIBRARY_FOLDER: &str = "library";
const DISPLAY_FILE: &str = "display";
const SESSION_REPORT: &str = "session-report.txt";
const MPV_LOG: &str = "mpv.log";
/// The files of a run that Shuriken writes, kept as evidence (FR-13).
const KEPT_FILES: [&str; 2] = [SESSION_REPORT, MPV_LOG];
const GAMESCOPE_LOG: &str = "gamescope.log";
const STARTUP_LABEL: &str = "startup";
const WINDOW_LABEL: &str = "window";
const REPORT_LINE_TIMEOUT: Duration = Duration::from_secs(30);
const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// The XDG base directory specification requires a runtime folder only its owner can use.
const PRIVATE_FOLDER_MODE: u32 = 0o700;

/// The program Gamescope runs, with the arguments: the display file, the `Xft.dpi`, Shuriken and
/// the library. It records the run's displays, sets the profile's scale for winit before Shuriken
/// connects (FR-12), then becomes Shuriken.
const LAUNCHER: &str = r#"set -eu
printf '%s\n%s\n' "$DISPLAY" "$GAMESCOPE_WAYLAND_DISPLAY" > "$1"
printf 'Xft.dpi: %s\n' "$2" | xrdb -nocpp -merge
exec "$3" "$4"
"#;
/// The launcher's `$0`, which `sh` names in its error messages.
const LAUNCHER_NAME: &str = "shuriken-launcher";

/// Variables of the developer's session that would attach the run to it or change its scale.
const CLEARED_VARIABLES: &[&str] = &[
    "WAYLAND_DISPLAY",
    "WAYLAND_SOCKET",
    "DISPLAY",
    "SHURIKEN_NO_FIT",
    "SLINT_SCALE_FACTOR",
    "WINIT_X11_SCALE_FACTOR",
];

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
    #[error("cannot create the run's folder {}: {source}", folder.display())]
    RunFolder { folder: PathBuf, source: io::Error },
    #[error("cannot generate the test library: {0}")]
    Library(#[from] GenerateError),
    #[error("cannot create gamescope's log {}: {source}", log.display())]
    GamescopeLog { log: PathBuf, source: io::Error },
    #[error("cannot start gamescope: {0}")]
    GamescopeNotStarted(#[source] io::Error),
    #[error("cannot check whether gamescope still runs: {0}")]
    GamescopeUnknown(#[source] io::Error),
    #[error("gamescope exited ({status}) before the session report gained a `{label}:` line")]
    GamescopeExited {
        status: ExitStatus,
        label: &'static str,
    },
    #[error("cannot read the session report {}: {source}", report.display())]
    Report { report: PathBuf, source: io::Error },
    #[error("the session report gained no `{label}:` line within {} s", timeout.as_secs())]
    NoReportLine {
        label: &'static str,
        timeout: Duration,
    },
    #[error("cannot keep {} as evidence in {}: {source}", file.display(), evidence.display())]
    KeepFile {
        file: PathBuf,
        evidence: PathBuf,
        source: io::Error,
    },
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

/// The private folders of one run: Gamescope's runtime folder, Shuriken's data folder and the
/// test library, removed when the run ends (FR-16).
#[derive(Debug)]
struct RunFolders {
    root: TempDir,
}

impl RunFolders {
    fn create() -> Result<Self, RunError> {
        let root = TempDir::new().map_err(|source| RunError::RunFolder {
            folder: env::temp_dir(),
            source,
        })?;
        let folders = Self { root };
        for folder in [folders.runtime(), folders.data()] {
            DirBuilder::new()
                .mode(PRIVATE_FOLDER_MODE)
                .create(&folder)
                .map_err(|source| RunError::RunFolder { folder, source })?;
        }
        library::generate(&folders.library())?;
        Ok(folders)
    }

    fn runtime(&self) -> PathBuf {
        self.root.path().join(RUNTIME_FOLDER)
    }

    fn data(&self) -> PathBuf {
        self.root.path().join(DATA_FOLDER)
    }

    fn library(&self) -> PathBuf {
        self.root.path().join(LIBRARY_FOLDER)
    }

    /// Where Shuriken writes its session report and `mpv.log`, below `XDG_DATA_HOME`.
    fn shuriken_data(&self) -> PathBuf {
        self.data().join(SHURIKEN)
    }

    fn session_report(&self) -> PathBuf {
        self.shuriken_data().join(SESSION_REPORT)
    }

    /// Where the launcher writes the run's `DISPLAY` and `GAMESCOPE_WAYLAND_DISPLAY`.
    fn display_file(&self) -> PathBuf {
        self.runtime().join(DISPLAY_FILE)
    }
}

/// A running headless Gamescope, killed and waited for when dropped, so no run outlives its
/// command. Gamescope's reaper then stops Shuriken. Dropping it also keeps Shuriken's session
/// report and `mpv.log` in the evidence folder, on every exit path (FR-13).
#[derive(Debug)]
struct Gamescope {
    child: Child,
    shuriken_data: PathBuf,
    evidence: PathBuf,
}

impl Gamescope {
    /// Spawns `command` with its output in `gamescope.log` in `evidence`, keeping the files
    /// Shuriken writes to `shuriken_data` when dropped.
    fn spawn(
        mut command: Command,
        shuriken_data: &Path,
        evidence: &Path,
    ) -> Result<Self, RunError> {
        let log = evidence.join(GAMESCOPE_LOG);
        let log_error = |source| RunError::GamescopeLog {
            log: log.clone(),
            source,
        };
        let stdout = File::create(&log).map_err(log_error)?;
        let stderr = stdout.try_clone().map_err(log_error)?;
        command
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(stderr)
            .spawn()
            .map(|child| Self {
                child,
                shuriken_data: shuriken_data.to_owned(),
                evidence: evidence.to_owned(),
            })
            .map_err(RunError::GamescopeNotStarted)
    }

    /// Waits until the session report at `report` holds a `label` line, for at most `timeout`.
    fn await_report_line(
        &mut self,
        report: &Path,
        label: &'static str,
        timeout: Duration,
    ) -> Result<(), RunError> {
        let deadline = Instant::now() + timeout;
        loop {
            if has_report_line(&read_report(report)?, label) {
                return Ok(());
            }
            if let Some(status) = self.child.try_wait().map_err(RunError::GamescopeUnknown)? {
                return Err(RunError::GamescopeExited { status, label });
            }
            if Instant::now() >= deadline {
                return Err(RunError::NoReportLine { label, timeout });
            }
            thread::sleep(POLL_INTERVAL);
        }
    }

    /// Waits until the session report at `report` holds the `startup` line, then the `window`
    /// line that gives the scale Shuriken drew at, for at most `timeout` each.
    fn await_shuriken(&mut self, report: &Path, timeout: Duration) -> Result<(), RunError> {
        self.await_report_line(report, STARTUP_LABEL, timeout)?;
        self.await_report_line(report, WINDOW_LABEL, timeout)
    }
}

impl Drop for Gamescope {
    fn drop(&mut self) {
        // Drop cannot return an error, and nothing else here could stop Gamescope.
        let _ = self.child.kill();
        let _ = self.child.wait();
        for name in KEPT_FILES {
            if let Err(error) = keep_file(name, &self.shuriken_data, &self.evidence) {
                eprintln!("ui-evidence: {error}");
            }
        }
    }
}

/// Copies the file `name` from `shuriken_data` into `evidence`, unless Shuriken never wrote it.
fn keep_file(name: &str, shuriken_data: &Path, evidence: &Path) -> Result<(), RunError> {
    let file = shuriken_data.join(name);
    match fs::copy(&file, evidence.join(name)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound && !file.exists() => Ok(()),
        copied => copied.map(drop).map_err(|source| RunError::KeepFile {
            file,
            evidence: evidence.to_owned(),
            source,
        }),
    }
}

/// Prepares a `cargo xtask ui-evidence` run of the profiles `names`, or of every profile when
/// `names` is empty: checks the tools, builds Shuriken and empties each profile's evidence folder.
/// Then starts Shuriken in headless Gamescope at each profile in turn.
///
/// # Errors
///
/// Returns [`RunError`] for an unknown profile name before anything else, then for a missing
/// tool before the build, then for a failed build or an evidence folder it cannot recreate, then
/// for a profile at which Shuriken does not start.
pub fn evidence(names: &[String]) -> Result<(), RunError> {
    let profiles = selected_profiles(names)?;
    let lavapipe_icd = preflight::check(&env::var_os("PATH").unwrap_or_default())?;
    let cargo = cargo_program(env::var_os("CARGO"));
    build_shuriken(&cargo)?;
    let xtask = env::current_exe().map_err(RunError::NoExecutable)?;
    let outputs = BuildOutputs::of(&xtask)?;
    for profile in &profiles {
        recreate_folder(&evidence_folder(&outputs.target, profile))?;
    }
    for profile in profiles {
        let evidence = evidence_folder(&outputs.target, profile);
        start_shuriken(profile, &outputs.shuriken, &lavapipe_icd, &evidence)?;
        println!("{}: started", profile.name);
    }
    Ok(())
}

/// Starts Shuriken in a private headless Gamescope at `profile` and waits until it has drawn its
/// list and reported its window, then stops it, keeping the run's logs in `evidence`.
fn start_shuriken(
    profile: &Profile,
    shuriken: &Path,
    lavapipe_icd: &Path,
    evidence: &Path,
) -> Result<(), RunError> {
    let folders = RunFolders::create()?;
    let mut gamescope = Gamescope::spawn(
        gamescope_command(profile, shuriken, &folders, lavapipe_icd),
        &folders.shuriken_data(),
        evidence,
    )?;
    gamescope.await_shuriken(&folders.session_report(), REPORT_LINE_TIMEOUT)
}

/// Gamescope's headless backend at the profile's size, running Shuriken through [`LAUNCHER`] at
/// the profile's `Xft.dpi` on the test library, with only the run's own folders and Mesa's
/// software drivers (FR-12, FR-16 and FR-17).
fn gamescope_command(
    profile: &Profile,
    shuriken: &Path,
    folders: &RunFolders,
    lavapipe_icd: &Path,
) -> Command {
    let width = profile.width.to_string();
    let height = profile.height.to_string();
    let mut command = Command::new(GAMESCOPE);
    command
        .args(["--backend", "headless"])
        .args(["-W", &width, "-H", &height, "-w", &width, "-h", &height])
        .args(["--", "sh", "-c", LAUNCHER, LAUNCHER_NAME])
        .arg(folders.display_file())
        .arg(profile.xft_dpi().to_string())
        .arg(shuriken)
        .arg(folders.library())
        .env("XDG_RUNTIME_DIR", folders.runtime())
        .env("XDG_DATA_HOME", folders.data())
        .env("SHURIKEN_X11", "1")
        .env("LIBGL_ALWAYS_SOFTWARE", "1")
        .env("VK_DRIVER_FILES", lavapipe_icd)
        .env("VK_ICD_FILENAMES", lavapipe_icd);
    for variable in CLEARED_VARIABLES {
        command.env_remove(variable);
    }
    command
}

/// The session report at `report`, empty while Shuriken has not created it yet.
fn read_report(report: &Path) -> Result<String, RunError> {
    match fs::read_to_string(report) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        read => read.map_err(|source| RunError::Report {
            report: report.to_owned(),
            source,
        }),
    }
}

/// Whether a line of `report`, after its `HH:MM:SS UTC  ` timestamp, starts with `label:`.
fn has_report_line(report: &str, label: &str) -> bool {
    report.lines().any(|line| {
        line.split_once("  ")
            .and_then(|(_, entry)| entry.strip_prefix(label))
            .is_some_and(|rest| rest.starts_with(':'))
    })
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
    use std::iter;
    use std::os::unix::fs::PermissionsExt;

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

    fn legion_go_2() -> &'static Profile {
        profiles::profile("legion-go-2").unwrap()
    }

    fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    fn environment(command: &Command) -> Vec<(String, Option<String>)> {
        command
            .get_envs()
            .map(|(name, value)| {
                (
                    name.to_string_lossy().into_owned(),
                    value.map(|value| value.to_string_lossy().into_owned()),
                )
            })
            .collect()
    }

    #[test]
    fn run_folders_hold_the_runtime_data_and_test_library() {
        let folders = RunFolders::create().unwrap();

        for folder in [folders.runtime(), folders.data()] {
            let mode = fs::metadata(&folder).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "{}", folder.display());
        }
        let first = library::entries().unwrap().remove(0);
        assert!(folders.library().join(first.path).is_file());
        assert_eq!(folders.shuriken_data(), folders.data().join("shuriken"));
        assert_eq!(
            folders.session_report(),
            folders.data().join("shuriken/session-report.txt")
        );
        assert_eq!(folders.display_file(), folders.runtime().join("display"));
    }

    #[test]
    fn run_folders_are_removed_when_the_run_ends() {
        let folders = RunFolders::create().unwrap();
        let root = folders.root.path().to_owned();

        drop(folders);

        assert!(!root.exists());
    }

    #[test]
    fn gamescope_runs_headless_at_the_profiles_size_on_the_test_library() {
        let folders = RunFolders::create().unwrap();

        let command = gamescope_command(
            legion_go_2(),
            Path::new("/work/target/debug/shuriken"),
            &folders,
            Path::new("/mesa/lvp_icd.x86_64.json"),
        );

        assert_eq!(command.get_program(), "gamescope");
        let library = folders.library();
        let display_file = folders.display_file();
        let expected = [
            "--backend",
            "headless",
            "-W",
            "1920",
            "-H",
            "1200",
            "-w",
            "1920",
            "-h",
            "1200",
            "--",
            "sh",
            "-c",
            LAUNCHER,
            "shuriken-launcher",
            display_file.to_str().unwrap(),
            "256",
            "/work/target/debug/shuriken",
            library.to_str().unwrap(),
        ];
        assert!(command.get_args().eq(expected), "{command:?}");
    }

    /// Writes an executable `sh` script named `name` into `folder`.
    fn write_script(folder: &Path, name: &str, body: &str) -> PathBuf {
        let script = folder.join(name);
        fs::write(&script, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        script
    }

    /// `PATH` with `tools` first, so stand-ins hide the real tools.
    fn path_with(tools: PathBuf) -> OsString {
        let path = env::var_os("PATH").unwrap_or_default();
        env::join_paths(iter::once(tools).chain(env::split_paths(&path))).unwrap()
    }

    /// Gamescope's command for `legion-go-2` without Gamescope: the launcher alone, with a
    /// stand-in `xrdb` that exits with `xrdb_status`, and a stand-in Shuriken. Both record their
    /// input and arguments in `record`.
    fn launcher_without_gamescope(folders: &RunFolders, record: &Path, xrdb_status: u8) -> Command {
        let tools = record.join("bin");
        fs::create_dir(&tools).unwrap();
        write_script(
            &tools,
            "xrdb",
            &format!(
                "echo \"$@\" > '{0}/xrdb.args'; cat > '{0}/xrdb.input'; exit {xrdb_status}",
                record.display()
            ),
        );
        let shuriken = write_script(
            record,
            "shuriken",
            &format!("echo \"$@\" > '{}/shuriken.args'", record.display()),
        );
        let gamescope = gamescope_command(legion_go_2(), &shuriken, folders, Path::new("icd"));
        let mut arguments = gamescope
            .get_args()
            .skip_while(|argument| *argument != "--");
        let mut launcher = Command::new(arguments.nth(1).unwrap());
        launcher
            .args(arguments)
            .env("PATH", path_with(tools))
            .env("DISPLAY", ":1")
            .env("GAMESCOPE_WAYLAND_DISPLAY", "gamescope-0");
        launcher
    }

    #[test]
    fn the_launcher_sets_xft_dpi_then_runs_shuriken_on_the_library() {
        let folders = RunFolders::create().unwrap();
        let record = TempDir::new().unwrap();

        let status = launcher_without_gamescope(&folders, record.path(), 0)
            .status()
            .unwrap();

        assert!(status.success(), "{status}");
        let read = |name: &str| fs::read_to_string(record.path().join(name)).unwrap();
        assert_eq!(read("xrdb.args"), "-nocpp -merge\n");
        assert_eq!(read("xrdb.input"), "Xft.dpi: 256\n");
        assert_eq!(
            read("shuriken.args"),
            format!("{}\n", folders.library().display())
        );
    }

    #[test]
    fn the_launcher_writes_the_runs_displays_to_the_display_file() {
        let folders = RunFolders::create().unwrap();
        let record = TempDir::new().unwrap();

        let status = launcher_without_gamescope(&folders, record.path(), 0)
            .status()
            .unwrap();

        assert!(status.success(), "{status}");
        assert_eq!(
            fs::read_to_string(folders.display_file()).unwrap(),
            ":1\ngamescope-0\n"
        );
    }

    #[test]
    fn the_launcher_does_not_run_shuriken_when_xrdb_fails() {
        let folders = RunFolders::create().unwrap();
        let record = TempDir::new().unwrap();

        let status = launcher_without_gamescope(&folders, record.path(), 1)
            .status()
            .unwrap();

        assert!(!status.success(), "{status}");
        assert!(record.path().join("xrdb.input").exists());
        assert!(!record.path().join("shuriken.args").exists());
    }

    #[test]
    fn gamescope_gets_the_runs_folders_and_software_drivers() {
        let folders = RunFolders::create().unwrap();
        let icd = "/mesa/lvp_icd.x86_64.json";

        let command = gamescope_command(
            legion_go_2(),
            Path::new("shuriken"),
            &folders,
            Path::new(icd),
        );

        let environment = environment(&command);
        let runtime = folders.runtime().to_string_lossy().into_owned();
        let data = folders.data().to_string_lossy().into_owned();
        for (name, value) in [
            ("XDG_RUNTIME_DIR", runtime.as_str()),
            ("XDG_DATA_HOME", data.as_str()),
            ("SHURIKEN_X11", "1"),
            ("LIBGL_ALWAYS_SOFTWARE", "1"),
            ("VK_DRIVER_FILES", icd),
            ("VK_ICD_FILENAMES", icd),
        ] {
            assert!(
                environment.contains(&(name.to_owned(), Some(value.to_owned()))),
                "{name} is not {value}: {environment:?}"
            );
        }
    }

    #[test]
    fn gamescope_gets_none_of_the_developers_display_or_scale_variables() {
        let folders = RunFolders::create().unwrap();

        let command = gamescope_command(
            legion_go_2(),
            Path::new("shuriken"),
            &folders,
            Path::new("icd"),
        );

        let environment = environment(&command);
        for name in [
            "WAYLAND_DISPLAY",
            "WAYLAND_SOCKET",
            "DISPLAY",
            "SHURIKEN_NO_FIT",
            "SLINT_SCALE_FACTOR",
            "WINIT_X11_SCALE_FACTOR",
        ] {
            assert!(
                environment.contains(&(name.to_owned(), None)),
                "{name} is not removed: {environment:?}"
            );
        }
    }

    #[test]
    fn a_report_line_is_found_by_its_label() {
        let report = "22:25:21 UTC  scan: files=1 errors=0\n\
                      22:25:21 UTC  startup: list_ready_ms=178 files=1\n";

        assert!(has_report_line(report, "startup"));
        assert!(has_report_line(report, "scan"));
        assert!(!has_report_line(report, "window"));
    }

    #[test]
    fn a_report_line_matches_its_whole_label_only() {
        let report = "22:25:21 UTC  startups: files=1\n\
                      22:25:21 UTC  error: message=\"startup: failed\"\n\
                      startup: no timestamp\n";

        assert!(!has_report_line(report, "startup"));
    }

    #[test]
    fn a_missing_report_reads_as_empty() {
        let folder = TempDir::new().unwrap();

        assert_eq!(
            read_report(&folder.path().join("session-report.txt")).unwrap(),
            ""
        );
    }

    #[test]
    fn an_unreadable_report_is_named() {
        let folder = TempDir::new().unwrap();

        let error = read_report(folder.path()).unwrap_err();

        assert!(
            matches!(&error, RunError::Report { report, .. } if report == folder.path()),
            "{error:?}"
        );
    }

    /// A folder holding Shuriken's data folder and an evidence folder, for Gamescope stand-ins.
    struct StandInFolders {
        root: TempDir,
    }

    impl StandInFolders {
        fn create() -> Self {
            let folders = Self {
                root: TempDir::new().unwrap(),
            };
            fs::create_dir(folders.shuriken_data()).unwrap();
            fs::create_dir(folders.evidence()).unwrap();
            folders
        }

        fn shuriken_data(&self) -> PathBuf {
            self.root.path().join("shuriken")
        }

        fn evidence(&self) -> PathBuf {
            self.root.path().join("evidence")
        }

        fn session_report(&self) -> PathBuf {
            self.shuriken_data().join("session-report.txt")
        }

        fn spawn(&self, script: &str) -> Gamescope {
            Gamescope::spawn(shell(script), &self.shuriken_data(), &self.evidence()).unwrap()
        }
    }

    #[test]
    fn a_gamescope_that_cannot_start_fails_the_run() {
        let folders = StandInFolders::create();

        let error = Gamescope::spawn(
            Command::new("/nonexistent/gamescope"),
            &folders.shuriken_data(),
            &folders.evidence(),
        )
        .unwrap_err();

        assert!(
            matches!(&error, RunError::GamescopeNotStarted(_)),
            "{error:?}"
        );
    }

    #[test]
    fn gamescope_writes_its_output_to_gamescope_log_in_the_evidence_folder() {
        let folders = StandInFolders::create();
        let mut gamescope = folders.spawn("echo to stdout; echo to stderr >&2");

        gamescope.child.wait().unwrap();

        let log = fs::read_to_string(folders.evidence().join("gamescope.log")).unwrap();
        assert!(log.contains("to stdout"), "{log}");
        assert!(log.contains("to stderr"), "{log}");
    }

    #[test]
    fn a_missing_evidence_folder_fails_before_gamescope_starts() {
        let folders = StandInFolders::create();
        let evidence = folders.root.path().join("missing");

        let error =
            Gamescope::spawn(shell("exit 0"), &folders.shuriken_data(), &evidence).unwrap_err();

        assert!(
            matches!(&error, RunError::GamescopeLog { log, .. } if *log == evidence.join("gamescope.log")),
            "{error:?}"
        );
    }

    #[test]
    fn the_wait_ends_when_the_report_gains_the_line() {
        let folders = StandInFolders::create();
        let report = folders.session_report();
        let mut gamescope = folders.spawn(&format!(
            "sleep 0.2; echo '00:00:01 UTC  startup: files=1' > '{}'; exec sleep 30",
            report.display()
        ));

        let waited = gamescope.await_report_line(&report, "startup", Duration::from_secs(10));

        assert!(waited.is_ok(), "{waited:?}");
    }

    #[test]
    fn the_wait_fails_when_gamescope_exits() {
        let folders = StandInFolders::create();
        let mut gamescope = folders.spawn("exit 3");

        let error = gamescope
            .await_report_line(
                &folders.session_report(),
                "startup",
                Duration::from_secs(10),
            )
            .unwrap_err();

        assert!(
            matches!(&error, RunError::GamescopeExited { status, label: "startup" } if status.code() == Some(3)),
            "{error:?}"
        );
    }

    #[test]
    fn the_wait_fails_after_its_timeout() {
        let folders = StandInFolders::create();
        let mut gamescope = folders.spawn("exec sleep 30");
        let started = Instant::now();

        let error = gamescope
            .await_report_line(
                &folders.session_report(),
                "startup",
                Duration::from_millis(200),
            )
            .unwrap_err();

        assert!(
            matches!(
                &error,
                RunError::NoReportLine {
                    label: "startup",
                    ..
                }
            ),
            "{error:?}"
        );
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn shuriken_has_started_once_the_report_gains_its_window_line() {
        let folders = StandInFolders::create();
        let report = folders.session_report();
        let mut gamescope = folders.spawn(&format!(
            "echo '00:00:01 UTC  startup: files=1' > '{0}'; sleep 0.2; \
             echo '00:00:01 UTC  window: scale=2.6667' >> '{0}'; exec sleep 30",
            report.display()
        ));

        let waited = gamescope.await_shuriken(&report, Duration::from_secs(10));

        assert!(waited.is_ok(), "{waited:?}");
    }

    #[test]
    fn shuriken_has_not_started_without_its_window_line() {
        let folders = StandInFolders::create();
        let report = folders.session_report();
        let mut gamescope = folders.spawn(&format!(
            "echo '00:00:01 UTC  startup: files=1' > '{}'; exec sleep 30",
            report.display()
        ));

        let error = gamescope
            .await_shuriken(&report, Duration::from_millis(200))
            .unwrap_err();

        assert!(
            matches!(
                &error,
                RunError::NoReportLine {
                    label: "window",
                    ..
                }
            ),
            "{error:?}"
        );
    }

    #[test]
    fn shuriken_has_not_started_without_its_startup_line() {
        let folders = StandInFolders::create();
        let report = folders.session_report();
        let mut gamescope = folders.spawn(&format!(
            "echo '00:00:01 UTC  window: scale=2.6667' > '{}'; exec sleep 30",
            report.display()
        ));

        let error = gamescope
            .await_shuriken(&report, Duration::from_millis(200))
            .unwrap_err();

        assert!(
            matches!(
                &error,
                RunError::NoReportLine {
                    label: "startup",
                    ..
                }
            ),
            "{error:?}"
        );
    }

    #[test]
    fn dropping_gamescope_stops_and_reaps_it() {
        let folders = StandInFolders::create();
        let gamescope = folders.spawn("exec sleep 30");
        let process = PathBuf::from(format!("/proc/{}", gamescope.child.id()));
        assert!(process.exists());

        drop(gamescope);

        assert!(!process.exists());
    }

    #[test]
    fn dropping_gamescope_keeps_the_session_report_and_mpv_log() {
        let folders = StandInFolders::create();
        let report = folders.session_report();
        let mut gamescope = folders.spawn(&format!(
            "echo 'mpv says hello' > '{}'; echo '00:00:01 UTC  startup: files=1' > '{}'; exec sleep 30",
            folders.shuriken_data().join("mpv.log").display(),
            report.display()
        ));
        gamescope
            .await_report_line(&report, "startup", Duration::from_secs(10))
            .unwrap();

        drop(gamescope);

        let evidence = folders.evidence();
        assert_eq!(
            fs::read_to_string(evidence.join("session-report.txt")).unwrap(),
            "00:00:01 UTC  startup: files=1\n"
        );
        assert_eq!(
            fs::read_to_string(evidence.join("mpv.log")).unwrap(),
            "mpv says hello\n"
        );
    }

    #[test]
    fn the_session_report_is_kept_when_the_startup_wait_fails() {
        let folders = StandInFolders::create();
        let report = folders.session_report();
        let mut gamescope = folders.spawn(&format!(
            "echo '00:00:01 UTC  error: message=crash' > '{}'; exit 3",
            report.display()
        ));
        let waited = gamescope.await_report_line(&report, "startup", Duration::from_secs(10));
        assert!(
            matches!(waited, Err(RunError::GamescopeExited { .. })),
            "{waited:?}"
        );

        drop(gamescope);

        assert_eq!(
            fs::read_to_string(folders.evidence().join("session-report.txt")).unwrap(),
            "00:00:01 UTC  error: message=crash\n"
        );
    }

    #[test]
    fn keep_file_skips_a_file_shuriken_never_wrote() {
        let folders = StandInFolders::create();

        keep_file("mpv.log", &folders.shuriken_data(), &folders.evidence()).unwrap();

        assert!(!folders.evidence().join("mpv.log").exists());
    }

    #[test]
    fn keep_file_names_a_file_it_cannot_copy() {
        let folders = StandInFolders::create();
        fs::write(folders.shuriken_data().join("mpv.log"), "log").unwrap();
        let evidence = folders.root.path().join("missing");

        let error = keep_file("mpv.log", &folders.shuriken_data(), &evidence).unwrap_err();

        assert!(
            matches!(&error, RunError::KeepFile { file, evidence: named, .. }
                if *file == folders.shuriken_data().join("mpv.log") && *named == evidence),
            "{error:?}"
        );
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
