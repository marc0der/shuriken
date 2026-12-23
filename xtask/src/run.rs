//! A Layer B run: the profiles it covers, the tools it needs, the Shuriken it builds, the
//! evidence folders it prepares, and Shuriken started in headless Gamescope at each profile's
//! size and scale, two profiles at a time, driven through the repository steps with a screenshot
//! after each, then quit, or stopped when the run is interrupted
//! (`specs/003-ui-test-harness.md`, FR-10, FR-12, FR-13, FR-16 and FR-17, and FR-15 as
//! `specs/005-browse-screen.md` overrides it). Each run's test library holds the playable clip,
//! encoded once per command (`specs/006-playback-overlays.md`, its override of 003 FR-3, with its
//! NFR-3). A profile whose first video frame is black (its UT-9) runs again, at most twice; one
//! whose stop is not partway at the clip's 10 s frame fails at once (`specs/007-watch-progress.md`,
//! Layer B playback).

use std::any::Any;
use std::env;
use std::ffi::OsString;
use std::fs::{self, DirBuilder, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, BufReader};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use xtask::library::{self, GenerateError};
use xtask::preflight::{self, PreflightError};
use xtask::profiles::{self, PROFILES, Profile, UnknownProfile};
use xtask::steps::{self, Step, StepsError};

use crate::clip::{self, ClipError};
use crate::steel_thread;
use crate::tool::{self, ToolError};

const EVIDENCE_FOLDER: &str = "ui-evidence";
const SHURIKEN: &str = "shuriken";
/// Cargo's `dev` profile builds into `debug`; `release` and custom profiles into their own name.
const DEV_PROFILE: &str = "dev";
const DEV_PROFILE_FOLDER: &str = "debug";
const GAMESCOPE: &str = "gamescope";
const RUNTIME_FOLDER: &str = "runtime";
const DATA_FOLDER: &str = "data";
const LIBRARY_FOLDER: &str = "library";
const DISPLAY_FILE: &str = "display";
/// The variable that turns on Shuriken's first-frame probe (`src/main.rs`).
const PROBE_VARIABLE: &str = "SHURIKEN_PROBE";
pub(crate) const SESSION_REPORT: &str = "session-report.txt";
const MPV_LOG: &str = "mpv.log";
/// The watch progress Shuriken saves (`specs/007-watch-progress.md`, FR-2).
pub(crate) const PROGRESS_FILE: &str = "progress.json";
/// The files of a run that Shuriken writes, kept as evidence (FR-13).
const KEPT_FILES: [&str; 3] = [SESSION_REPORT, MPV_LOG, PROGRESS_FILE];
const GAMESCOPE_LOG: &str = "gamescope.log";
const STARTUP_LABEL: &str = "startup";
pub(crate) const WINDOW_LABEL: &str = "window";
/// The line Shuriken writes once the tracks of a file it plays are known (`src/main.rs`).
pub(crate) const TRACKS_LABEL: &str = "tracks";
/// The line Shuriken writes after each frame the test redraw key asked for (`src/main.rs`).
const REDRAW_LABEL: &str = "redraw";
/// The line the first-frame probe writes for the first new video frame of a playback
/// (`src/video.rs`).
const FIRST_FRAME_LABEL: &str = "first_frame";
const BLACK_FIRST_FRAME: &str = "black=yes";
/// The lines Shuriken writes when it reads the progress store, when an episode stops and when a
/// card is marked (`src/main.rs`).
pub(crate) const PROGRESS_LABEL: &str = "progress";
/// The key only the `progress:` line of a stop holds (`specs/007-watch-progress.md`, FR-20).
const STOP_KEY: &str = "unfinished=";
/// The field of the stop's `progress:` line when the clip stopped partway
/// (`specs/007-watch-progress.md`, Layer B playback).
const STOP_PARTWAY: &str = "unfinished=yes";
/// The field of the stop's `progress:` line when the clip stopped on its 10 s frame
/// (`specs/007-watch-progress.md`, UT-14).
const STOP_AT_TEN_SECONDS: &str = "position=10";
/// How many times a profile runs again after a run whose first frame is black
/// (`specs/006-playback-overlays.md`, UT-9).
const PROFILE_RERUNS: usize = 2;
const REPORT_LINE_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a step waits after its keys, and again after the first video frame of a playback they
/// started, before it asks Shuriken to redraw. Without a GPU, Xwayland draws into shared-memory
/// buffers and frees one idle for 1 s; Gamescope keeps the texture it copied from a buffer when
/// first shown, so a frame drawn into a reused buffer shows that buffer's first frame.
const BUFFER_EXPIRY_TIME: Duration = Duration::from_millis(1500);
/// The variable that turns on Shuriken's test redraw key (`src/main.rs`).
const TEST_REDRAW_VARIABLE: &str = "SHURIKEN_TEST_REDRAW";
/// The variable that gives Shuriken mpv's null audio output, which plays the clip's audio in real
/// time where the run has no audio server (`src/player.rs`).
const TEST_NULL_AUDIO_VARIABLE: &str = "SHURIKEN_TEST_NULL_AUDIO";
/// The `xdotool` name of the test redraw key, F12 (`src/input.rs`).
const TEST_REDRAW_KEY: &str = "F12";
const REDRAW_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a step waits after its last `redraw` line before its screenshot: at 4K, Gamescope
/// shows a frame some time after Shuriken has written its `redraw` line.
const DISPLAY_TIME: Duration = Duration::from_secs(1);
const SCREENSHOT_TIMEOUT: Duration = Duration::from_secs(10);
/// How many times a step takes its screenshot again while it has the pixels of an earlier step's
/// or is all black: at times headless Gamescope still shows an earlier step's frame, or none,
/// after both redraws.
const STALE_RETAKES: usize = 2;
/// The key that quits Shuriken (`src/input.rs`), pressed after the last step.
const QUIT_KEY: &str = "q";
const QUIT_TIMEOUT: Duration = Duration::from_secs(5);
const POLL_INTERVAL: Duration = Duration::from_millis(50);
const XDOTOOL: &str = "xdotool";
const GAMESCOPECTL: &str = "gamescopectl";
/// The `xdotool search --name` pattern of Shuriken's window title, `Shuriken` in `ui/app.slint`.
const SHURIKEN_WINDOW_NAME: &str = "^Shuriken$";
/// What Gamescope logs, before the path, once it has written or failed to write a screenshot.
const SCREENSHOT_SAVED: &str = "Screenshot saved to ";
const SCREENSHOT_NOT_SAVED: &str = "Failed to save screenshot to ";
/// The XDG base directory specification requires a runtime folder only its owner can use.
const PRIVATE_FOLDER_MODE: u32 = 0o700;
/// Profiles run side by side, so that all of them fit in NFR-3's 5 minutes
/// (`specs/006-playback-overlays.md`).
const PROFILES_AT_ONCE: usize = 2;
const NO_PANIC_MESSAGE: &str = "no message";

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
pub(crate) enum RunError {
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
    #[error(transparent)]
    Clip(#[from] ClipError),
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
    #[error("cannot read the steps: {0}")]
    Steps(#[from] StepsError),
    #[error("cannot read the run's displays from {}: {source}", file.display())]
    DisplayFile { file: PathBuf, source: io::Error },
    #[error("the display file {} names no X and Wayland display", file.display())]
    NoDisplays { file: PathBuf },
    #[error("step `{step}`: {source}")]
    Step { step: String, source: Box<RunError> },
    #[error("the run failed at {}", profiles.join(", "))]
    ProfilesFailed { profiles: Vec<&'static str> },
    #[error("the run panicked: {message}")]
    RunPanicked { message: String },
    #[error(
        "the session report's `{}:` line said `{}` in the last of {runs} runs",
        FIRST_FRAME_LABEL,
        BLACK_FIRST_FRAME
    )]
    BlackFirstFrame { runs: usize },
    #[error(
        "the session report's stop `{}:` line did not hold both `{}` and `{}`",
        PROGRESS_LABEL,
        STOP_PARTWAY,
        STOP_AT_TEN_SECONDS
    )]
    StopNotPartwayAtTenSeconds,
    #[error("gamescope exited ({0})")]
    GamescopeStopped(ExitStatus),
    #[error("gamescope still runs {} s after Shuriken was asked to quit", timeout.as_secs())]
    NotQuit { timeout: Duration },
    #[error("the run was interrupted")]
    Interrupted,
    #[error(transparent)]
    Tool(#[from] ToolError),
    #[error("the window {focused} holds the keyboard focus, not Shuriken's window {shuriken}")]
    NotFocused { focused: String, shuriken: String },
    #[error("cannot read gamescope's log {}: {source}", log.display())]
    UnreadableGamescopeLog { log: PathBuf, source: io::Error },
    #[error("gamescope failed to save the screenshot {}", screenshot.display())]
    ScreenshotNotSaved { screenshot: PathBuf },
    #[error("gamescope saved no screenshot {} within {} s", screenshot.display(), timeout.as_secs())]
    NoScreenshot {
        screenshot: PathBuf,
        timeout: Duration,
    },
    #[error("cannot read the screenshot {}: {source}", screenshot.display())]
    UnreadableScreenshot {
        screenshot: PathBuf,
        source: png::DecodingError,
    },
    #[error(
        "the screenshot {} still has the pixels of `{earlier}` after {retakes} retakes",
        screenshot.display()
    )]
    StaleScreenshot {
        screenshot: PathBuf,
        earlier: String,
        retakes: usize,
    },
    #[error("the screenshot {} is still all black after {retakes} retakes", screenshot.display())]
    BlackScreenshot { screenshot: PathBuf, retakes: usize },
    #[error("cannot move the retaken screenshot {} to {}: {source}", retake.display(), screenshot.display())]
    RetakeNotKept {
        retake: PathBuf,
        screenshot: PathBuf,
        source: io::Error,
    },
    #[error(
        "the screenshot {} is {width}x{height}, not the {profile} screen size {expected_width}x{expected_height}",
        screenshot.display()
    )]
    ScreenshotSize {
        screenshot: PathBuf,
        width: u32,
        height: u32,
        profile: &'static str,
        expected_width: u32,
        expected_height: u32,
    },
}

impl RunError {
    /// Whether the run ended because it was interrupted, also when a step reports it.
    #[must_use]
    pub(crate) fn is_interrupted(&self) -> bool {
        match self {
            Self::Interrupted => true,
            Self::Step { source, .. } => source.is_interrupted(),
            _ => false,
        }
    }
}

/// The folders of the build that made the running `xtask`, which Shuriken is built into.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BuildFolders {
    pub(crate) target: PathBuf,
    profile: PathBuf,
    /// The `cargo --profile` whose outputs land in `profile`.
    cargo_profile: OsString,
}

impl BuildFolders {
    /// Finds the folders of the build that made `xtask`, at `<target>/<profile>/xtask`.
    pub(crate) fn of(xtask: &Path) -> Result<Self, RunError> {
        let no_build_folder = || RunError::NoBuildFolder {
            xtask: xtask.to_owned(),
        };
        let profile = xtask.parent().ok_or_else(no_build_folder)?;
        let target = profile.parent().ok_or_else(no_build_folder)?;
        let profile_name = profile.file_name().ok_or_else(no_build_folder)?;
        let cargo_profile = if profile_name == DEV_PROFILE_FOLDER {
            OsString::from(DEV_PROFILE)
        } else {
            profile_name.to_owned()
        };
        Ok(Self {
            target: target.to_owned(),
            profile: profile.to_owned(),
            cargo_profile,
        })
    }
}

/// The private folders of one run: Gamescope's runtime folder, Shuriken's data folder and the test library with the playable clip installed,
/// removed when the run ends (FR-16).
#[derive(Debug)]
struct RunFolders {
    root: TempDir,
    /// The playable clip's file in the test library.
    clip: PathBuf,
}

impl RunFolders {
    /// Creates the folders, generates the test library in them and installs `clip` in it.
    fn create(clip: &Path) -> Result<Self, RunError> {
        let mut folders = Self {
            root: temp_folder()?,
            clip: PathBuf::new(),
        };
        for folder in [folders.runtime(), folders.data()] {
            DirBuilder::new()
                .mode(PRIVATE_FOLDER_MODE)
                .create(&folder)
                .map_err(|source| RunError::RunFolder { folder, source })?;
        }
        library::generate(&folders.library())?;
        folders.clip = clip::install(clip, &folders.library())?;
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

    /// Where Shuriken writes its session report, `mpv.log` and `progress.json`, below
    /// `XDG_DATA_HOME`.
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
/// report, `mpv.log` and `progress.json` in the evidence folder, on every exit path (FR-13). Its
/// waits end the run once `interrupted` is set (FR-16).
#[derive(Debug)]
struct Gamescope {
    child: Child,
    shuriken_data: PathBuf,
    evidence: PathBuf,
    interrupted: Arc<AtomicBool>,
}

impl Gamescope {
    /// Spawns `command` with its output in `gamescope.log` in `evidence`, keeping the files
    /// Shuriken writes to `shuriken_data` when dropped.
    fn spawn(
        mut command: Command,
        shuriken_data: &Path,
        evidence: &Path,
        interrupted: Arc<AtomicBool>,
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
                interrupted,
            })
            .map_err(RunError::GamescopeNotStarted)
    }

    fn ensure_not_interrupted(&self) -> Result<(), RunError> {
        if self.interrupted.load(Ordering::Relaxed) {
            return Err(RunError::Interrupted);
        }
        Ok(())
    }

    /// Waits until the session report at `report` holds a `label` line, for at most `timeout`.
    fn await_report_line(
        &mut self,
        report: &Path,
        label: &'static str,
        timeout: Duration,
    ) -> Result<(), RunError> {
        self.await_report_lines(report, label, 1, timeout)
    }

    /// Waits until the session report at `report` holds one `redraw` line more than the `seen`
    /// it held before the redraw was asked for, for at most `timeout`.
    fn await_redraw(
        &mut self,
        report: &Path,
        seen: usize,
        timeout: Duration,
    ) -> Result<(), RunError> {
        self.await_report_lines(report, REDRAW_LABEL, seen + 1, timeout)
    }

    /// Waits until the session report at `report` holds `count` `label` lines, for at most
    /// `timeout`.
    fn await_report_lines(
        &mut self,
        report: &Path,
        label: &'static str,
        count: usize,
        timeout: Duration,
    ) -> Result<(), RunError> {
        let deadline = Instant::now() + timeout;
        loop {
            self.ensure_not_interrupted()?;
            if report_line_count(report, label)? >= count {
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

    fn ensure_running(&mut self) -> Result<(), RunError> {
        match self.child.try_wait().map_err(RunError::GamescopeUnknown)? {
            Some(status) => Err(RunError::GamescopeStopped(status)),
            None => Ok(()),
        }
    }

    /// Waits for `duration`, failing as soon as Gamescope exits.
    fn settle(&mut self, duration: Duration) -> Result<(), RunError> {
        let deadline = Instant::now() + duration;
        loop {
            self.ensure_not_interrupted()?;
            self.ensure_running()?;
            let now = Instant::now();
            if now >= deadline {
                return Ok(());
            }
            thread::sleep(POLL_INTERVAL.min(deadline - now));
        }
    }

    /// Waits until Gamescope logs that it has saved `screenshot`, for at most `timeout`.
    fn await_screenshot(&mut self, screenshot: &Path, timeout: Duration) -> Result<(), RunError> {
        let log = self.evidence.join(GAMESCOPE_LOG);
        let deadline = Instant::now() + timeout;
        loop {
            self.ensure_not_interrupted()?;
            let text = fs::read(&log).map_err(|source| RunError::UnreadableGamescopeLog {
                log: log.clone(),
                source,
            })?;
            match screenshot_outcome(&String::from_utf8_lossy(&text), screenshot) {
                Some(ScreenshotOutcome::Saved) => return Ok(()),
                Some(ScreenshotOutcome::NotSaved) => {
                    return Err(RunError::ScreenshotNotSaved {
                        screenshot: screenshot.to_owned(),
                    });
                }
                None => {}
            }
            self.ensure_running()?;
            if Instant::now() >= deadline {
                return Err(RunError::NoScreenshot {
                    screenshot: screenshot.to_owned(),
                    timeout,
                });
            }
            thread::sleep(POLL_INTERVAL);
        }
    }

    /// Waits until Gamescope exits, for at most `timeout`.
    fn await_exit(&mut self, timeout: Duration) -> Result<(), RunError> {
        let deadline = Instant::now() + timeout;
        loop {
            self.ensure_not_interrupted()?;
            if self
                .child
                .try_wait()
                .map_err(RunError::GamescopeUnknown)?
                .is_some()
            {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(RunError::NotQuit { timeout });
            }
            thread::sleep(POLL_INTERVAL);
        }
    }
}

impl Drop for Gamescope {
    fn drop(&mut self) {
        // Drop cannot return an error, and nothing else here could stop Gamescope.
        let _ = self.child.kill();
        let _ = self.child.wait();
        for name in KEPT_FILES {
            if let Err(error) = keep_file(name, &self.shuriken_data, &self.evidence) {
                eprintln!("xtask: {error}");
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

#[derive(Debug, PartialEq, Eq)]
enum ScreenshotOutcome {
    Saved,
    NotSaved,
}

/// What Gamescope's `log` says about `screenshot`, if it has logged it yet.
fn screenshot_outcome(log: &str, screenshot: &Path) -> Option<ScreenshotOutcome> {
    let screenshot = screenshot.to_string_lossy();
    let names = |line: &str, marker: &str| {
        line.split_once(marker)
            .is_some_and(|(_, path)| path == screenshot)
    };
    log.lines().find_map(|line| {
        if names(line, SCREENSHOT_SAVED) {
            Some(ScreenshotOutcome::Saved)
        } else if names(line, SCREENSHOT_NOT_SAVED) {
            Some(ScreenshotOutcome::NotSaved)
        } else {
            None
        }
    })
}

/// The X and Wayland displays of a run, as the launcher writes them to the display file.
#[derive(Debug, PartialEq, Eq)]
struct Displays {
    x11: String,
    wayland: String,
}

impl Displays {
    fn read(file: &Path) -> Result<Self, RunError> {
        let text = fs::read_to_string(file).map_err(|source| RunError::DisplayFile {
            file: file.to_owned(),
            source,
        })?;
        Self::parse(&text).ok_or_else(|| RunError::NoDisplays {
            file: file.to_owned(),
        })
    }

    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines().filter(|line| !line.is_empty());
        Some(Self {
            x11: lines.next()?.to_owned(),
            wayland: lines.next()?.to_owned(),
        })
    }
}

/// The programs a run drives Shuriken and takes screenshots with.
#[derive(Debug)]
struct Tools {
    xdotool: PathBuf,
    gamescopectl: PathBuf,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            xdotool: PathBuf::from(XDOTOOL),
            gamescopectl: PathBuf::from(GAMESCOPECTL),
        }
    }
}

/// Shuriken started in Gamescope at a profile, and what its steps need to drive it.
#[derive(Debug)]
struct Session<'run> {
    gamescope: &'run mut Gamescope,
    tools: &'run Tools,
    displays: Displays,
    runtime: PathBuf,
    report: PathBuf,
    profile: &'static Profile,
    /// The name of each step taken, with the hash of its screenshot's pixels.
    screens: Vec<(String, u64)>,
}

impl Session<'_> {
    /// Takes each step in turn, leaving `<NN>-<step>.png` in the evidence folder (FR-13).
    fn take_steps(&mut self, steps: &[Step]) -> Result<(), RunError> {
        for (index, step) in steps.iter().enumerate() {
            let name = step_name(index + 1, &step.name);
            self.take_step(&name, &step.keys)
                .map_err(|source| RunError::Step {
                    step: name,
                    source: Box::new(source),
                })?;
        }
        Ok(())
    }

    /// Presses `keys` in Shuriken's window one key per call, then shoots the step's screenshot.
    /// While it is all black or has the pixels of an earlier step's screenshot, shoots it again,
    /// at most [`STALE_RETAKES`] times, then fails.
    fn take_step(&mut self, name: &str, keys: &[String]) -> Result<(), RunError> {
        let first_frames = report_line_count(&self.report, FIRST_FRAME_LABEL)?;
        self.press_keys(keys)?;
        let screenshot = self.gamescope.evidence.join(format!("{name}.png"));
        let mut screen = self.shoot(&screenshot, first_frames)?;
        let mut retakes = 0;
        while let Some(error) = self.unsettled(&screenshot, &screen, retakes) {
            if retakes == STALE_RETAKES {
                return Err(error);
            }
            retakes += 1;
            screen = self.retake(name, retakes, &screenshot, first_frames)?;
        }
        self.screens.push((name.to_owned(), screen.hash));
        Ok(())
    }

    /// The error `screenshot` fails its step with once its retakes are spent: `screen` is all
    /// black or shows the pixels of an earlier step's. `None` when it is neither.
    fn unsettled(&self, screenshot: &Path, screen: &Screen, retakes: usize) -> Option<RunError> {
        if screen.black {
            return Some(RunError::BlackScreenshot {
                screenshot: screenshot.to_owned(),
                retakes,
            });
        }
        self.step_showing(screen.hash)
            .map(|earlier| RunError::StaleScreenshot {
                screenshot: screenshot.to_owned(),
                earlier: earlier.to_owned(),
                retakes,
            })
    }

    /// The name of the earlier step whose screenshot's pixels have the hash `screen`.
    fn step_showing(&self, screen: u64) -> Option<&str> {
        self.screens
            .iter()
            .find(|(_, shown)| *shown == screen)
            .map(|(name, _)| name.as_str())
    }

    /// Shoots the step `name`'s screenshot again into a path of its own, as Gamescope's log names
    /// each screenshot it saves by its path, then moves it to `screenshot`. Returns what its
    /// pixels show.
    fn retake(
        &mut self,
        name: &str,
        retake: usize,
        screenshot: &Path,
        first_frames: usize,
    ) -> Result<Screen, RunError> {
        let retaken = self
            .gamescope
            .evidence
            .join(format!("{name}-retake-{retake}.png"));
        let screen = self.shoot(&retaken, first_frames)?;
        fs::rename(&retaken, screenshot).map_err(|source| RunError::RetakeNotKept {
            retake: retaken,
            screenshot: screenshot.to_owned(),
            source,
        })?;
        Ok(screen)
    }

    /// Waits until Xwayland has freed its idle buffers and each playback has drawn its first video
    /// frame. When the session report holds more `first_frame` lines than the `first_frames` it
    /// held before the step's keys, waits for Xwayland again, as the frames that start playback
    /// kept it from freeing them. Then has Shuriken redraw twice, so that Gamescope shows the
    /// first redraw's frame, waits until it is on screen, and takes the screenshot `screenshot`,
    /// which must have the profile's screen size (FR-15 as `specs/005-browse-screen.md` overrides
    /// it). Returns what its pixels show.
    fn shoot(&mut self, screenshot: &Path, first_frames: usize) -> Result<Screen, RunError> {
        self.gamescope.settle(BUFFER_EXPIRY_TIME)?;
        if self.await_first_frames()? > first_frames {
            self.gamescope.settle(BUFFER_EXPIRY_TIME)?;
        }
        self.redraw()?;
        self.redraw()?;
        self.gamescope.settle(DISPLAY_TIME)?;
        self.request_screenshot(screenshot)?;
        self.gamescope
            .await_screenshot(screenshot, SCREENSHOT_TIMEOUT)?;
        require_screen_size(screenshot, self.profile)?;
        read_screen(screenshot)
    }

    /// Waits until the session report holds a `first_frame` line for each `tracks` line, one each
    /// per playback, for at most [`REPORT_LINE_TIMEOUT`]. Returns how many `first_frame` lines it
    /// holds.
    fn await_first_frames(&mut self) -> Result<usize, RunError> {
        let playbacks = report_line_count(&self.report, TRACKS_LABEL)?;
        self.gamescope.await_report_lines(
            &self.report,
            FIRST_FRAME_LABEL,
            playbacks,
            REPORT_LINE_TIMEOUT,
        )?;
        report_line_count(&self.report, FIRST_FRAME_LABEL)
    }

    /// Presses `q` in Shuriken's window and waits until Gamescope exits with it, for at most
    /// `timeout`.
    fn quit(&mut self, timeout: Duration) -> Result<(), RunError> {
        self.press_key(QUIT_KEY)?;
        self.gamescope.await_exit(timeout)
    }

    /// Presses `keys` one key per call, with no wait between them.
    fn press_keys(&self, keys: &[String]) -> Result<(), RunError> {
        keys.iter().try_for_each(|key| self.press_key(key))
    }

    /// Presses the test redraw key and waits until the session report gains the `redraw` line
    /// of the frame it asked for.
    fn redraw(&mut self) -> Result<(), RunError> {
        let seen = report_line_count(&self.report, REDRAW_LABEL)?;
        self.press_key(TEST_REDRAW_KEY)?;
        self.gamescope
            .await_redraw(&self.report, seen, REDRAW_TIMEOUT)
    }

    /// Sends `key` in its own `xdotool key` call, once Shuriken's window holds the keyboard focus.
    fn press_key(&self, key: &str) -> Result<(), RunError> {
        self.require_shuriken_focus()?;
        self.xdotool(&["key", key]).map(drop)
    }

    /// Fails unless one of the windows titled `Shuriken` holds the keyboard focus, so keys reach it.
    fn require_shuriken_focus(&self) -> Result<(), RunError> {
        let focused = self.xdotool(&["getwindowfocus"])?;
        let focused = focused.trim();
        let shuriken = self.xdotool(&["search", "--name", SHURIKEN_WINDOW_NAME])?;
        if shuriken.split_whitespace().any(|window| window == focused) {
            return Ok(());
        }
        Err(RunError::NotFocused {
            focused: focused.to_owned(),
            shuriken: shuriken.split_whitespace().collect::<Vec<_>>().join(", "),
        })
    }

    /// Runs `xdotool` on the run's X display and returns what it prints.
    fn xdotool(&self, arguments: &[&str]) -> Result<String, RunError> {
        let mut command = Command::new(&self.tools.xdotool);
        command
            .args(arguments)
            .env("DISPLAY", &self.displays.x11)
            .env_remove("WAYLAND_DISPLAY");
        Ok(tool::run(command)?)
    }

    /// Asks the run's Gamescope to save its screen to `screenshot`, which it does after returning.
    fn request_screenshot(&self, screenshot: &Path) -> Result<(), RunError> {
        let mut command = Command::new(&self.tools.gamescopectl);
        command
            .arg("screenshot")
            .arg(screenshot)
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env("GAMESCOPE_WAYLAND_DISPLAY", &self.displays.wayland)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY");
        tool::run(command)?;
        Ok(())
    }
}

/// A step's screenshot name without `.png`: its number from 1, two digits wide, and its name.
pub(crate) fn step_name(number: usize, step: &str) -> String {
    format!("{number:02}-{step}")
}

/// What the pixels of a screenshot show.
#[derive(Debug)]
struct Screen {
    /// The [`DefaultHasher`] hash of the pixels.
    hash: u64,
    black: bool,
}

/// What the pixels of the PNG at `screenshot` show.
fn read_screen(screenshot: &Path) -> Result<Screen, RunError> {
    let pixels =
        steel_thread::pixels(screenshot).map_err(|source| RunError::UnreadableScreenshot {
            screenshot: screenshot.to_owned(),
            source,
        })?;
    let mut hasher = DefaultHasher::new();
    pixels.hash(&mut hasher);
    Ok(Screen {
        hash: hasher.finish(),
        black: pixels.is_black(),
    })
}

/// Fails unless the PNG at `screenshot` has the profile's screen size.
fn require_screen_size(screenshot: &Path, profile: &'static Profile) -> Result<(), RunError> {
    let unreadable = |source| RunError::UnreadableScreenshot {
        screenshot: screenshot.to_owned(),
        source,
    };
    let file = File::open(screenshot)
        .map_err(png::DecodingError::from)
        .map_err(unreadable)?;
    let reader = png::Decoder::new(BufReader::new(file))
        .read_info()
        .map_err(unreadable)?;
    let (width, height) = (reader.info().width, reader.info().height);
    if (width, height) != (profile.width, profile.height) {
        return Err(RunError::ScreenshotSize {
            screenshot: screenshot.to_owned(),
            width,
            height,
            profile: profile.name,
            expected_width: profile.width,
            expected_height: profile.height,
        });
    }
    Ok(())
}

/// Prepares a `cargo xtask ui-evidence` run of the profiles `names`, or of every profile when
/// `names` is empty: checks the tools, encodes the playable clip, builds Shuriken and empties each
/// profile's evidence folder. Then starts Shuriken in headless Gamescope at [`PROFILES_AT_ONCE`]
/// profiles at a time, on a test library holding the clip, takes the repository steps and quits
/// it, printing each profile's result. A profile whose first frame was black runs again in an
/// emptied evidence folder, at most [`PROFILE_RERUNS`] times. Once `interrupted` is set, the run
/// stops Gamescope and ends. Returns each profile with its evidence folder, in the run's order.
///
/// # Errors
///
/// Returns [`RunError`] for an unknown profile name or unreadable steps before anything else,
/// then for a missing tool, a clip it cannot encode or an `xtask` outside a build folder before
/// the build, then for a failed build, a build without Shuriken or an evidence folder it cannot
/// recreate. After the last profile, returns [`RunError::ProfilesFailed`] when the run failed at
/// any profile, also at its clip's install or check, at a black first frame in the last of its
/// runs, or at a stop that lacks [`STOP_PARTWAY`] or [`STOP_AT_TEN_SECONDS`]. When `interrupted`
/// is set during a wait, returns at once an error whose [`RunError::is_interrupted`] holds:
/// [`RunError::Interrupted`], which comes wrapped in [`RunError::Step`] when the interruption
/// falls during a step.
pub(crate) fn evidence(
    names: &[String],
    interrupted: &Arc<AtomicBool>,
) -> Result<Vec<(&'static Profile, PathBuf)>, RunError> {
    let profiles = selected_profiles(names)?;
    let steps = steps::repository()?;
    let lavapipe_icd = preflight::check(&env::var_os("PATH").unwrap_or_default())?;
    let clip_folder = temp_folder()?;
    let clip = clip::encode(clip_folder.path())?;
    let (shuriken, build) = build_shuriken_of_running_xtask()?;
    for profile in &profiles {
        recreate_folder(&evidence_folder(&build.target, profile))?;
    }
    run_each_profile(
        &profiles,
        &build.target,
        |profile, evidence| {
            run_until_playback_passes(evidence, || {
                run_profile(
                    profile,
                    &shuriken,
                    &clip,
                    &lavapipe_icd,
                    evidence,
                    &steps,
                    interrupted,
                )
            })
        },
        |line| println!("{line}"),
    )?;
    Ok(profiles
        .into_iter()
        .map(|profile| (profile, evidence_folder(&build.target, profile)))
        .collect())
}

/// Runs `run` at each of `profiles` with its evidence folder below `target`, in chunks of
/// [`PROFILES_AT_ONCE`] profiles that run side by side. Once a chunk's runs have ended, passes one
/// line per profile of the chunk to `print`, in profile order. A failed or panicked profile does
/// not stop the others; an interrupted one ends the run once its chunk has ended.
fn run_each_profile(
    profiles: &[&'static Profile],
    target: &Path,
    run: impl Fn(&'static Profile, &Path) -> Result<(), RunError> + Sync,
    mut print: impl FnMut(&str),
) -> Result<(), RunError> {
    let mut failed = Vec::new();
    for chunk in profiles.chunks(PROFILES_AT_ONCE) {
        let mut interruption = None;
        for (&profile, (evidence, outcome)) in
            chunk.iter().zip(run_side_by_side(chunk, target, &run))
        {
            print(&profile_line(profile, &evidence, &outcome));
            match outcome {
                Err(error) if error.is_interrupted() => {
                    interruption.get_or_insert(error);
                }
                Err(_) => failed.push(profile.name),
                Ok(()) => {}
            }
        }
        if let Some(error) = interruption {
            return Err(error);
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(RunError::ProfilesFailed { profiles: failed })
    }
}

/// Runs `run` at each of `profiles` on a thread of its own, with its evidence folder below
/// `target`, and returns each profile's evidence folder and outcome, in profile order, once every
/// run has ended. A run that panics ends in [`RunError::RunPanicked`].
fn run_side_by_side(
    profiles: &[&'static Profile],
    target: &Path,
    run: &(impl Fn(&'static Profile, &Path) -> Result<(), RunError> + Sync),
) -> Vec<(PathBuf, Result<(), RunError>)> {
    let folders: Vec<PathBuf> = profiles
        .iter()
        .map(|profile| evidence_folder(target, profile))
        .collect();
    let outcomes: Vec<Result<(), RunError>> = thread::scope(|scope| {
        let handles: Vec<_> = profiles
            .iter()
            .zip(&folders)
            .map(|(&profile, evidence)| scope.spawn(move || run(profile, evidence)))
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle.join().unwrap_or_else(|payload| {
                    Err(RunError::RunPanicked {
                        message: panic_message(&*payload),
                    })
                })
            })
            .collect()
    });
    folders.into_iter().zip(outcomes).collect()
}

/// The text a panic carried, or [`NO_PANIC_MESSAGE`] when it carried none.
fn panic_message(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|message| (*message).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| NO_PANIC_MESSAGE.to_owned())
}

/// A profile's result line: `<profile>: ok <evidence folder>` or `<profile>: failed: <error>`.
fn profile_line(profile: &Profile, evidence: &Path, outcome: &Result<(), RunError>) -> String {
    match outcome {
        Ok(()) => format!("{}: ok {}", profile.name, evidence.display()),
        Err(error) => format!("{}: failed: {error}", profile.name),
    }
}

/// Runs `run`, which keeps its session report in `evidence`, again while that report's first
/// frame is black, at most [`PROFILE_RERUNS`] times. Empties `evidence` before each run again, so
/// it holds the last run's evidence alone. A run that fails, also when interrupted, ends it with
/// its own error, and a run whose first frame shows ends it with the check of its stop.
///
/// # Errors
///
/// Returns the error of a failed run, [`RunError::Report`] for a kept report it cannot read and
/// [`RunError::EvidenceFolder`] for an evidence folder it cannot empty. When the last run's
/// first frame was black, returns [`RunError::BlackFirstFrame`]. When a run's first frame showed
/// but its stop lacked [`STOP_PARTWAY`] or [`STOP_AT_TEN_SECONDS`], returns
/// [`RunError::StopNotPartwayAtTenSeconds`] at once.
fn run_until_playback_passes(
    evidence: &Path,
    mut run: impl FnMut() -> Result<(), RunError>,
) -> Result<(), RunError> {
    let runs = PROFILE_RERUNS + 1;
    let mut run_number = 1;
    loop {
        run()?;
        let report = read_report(&evidence.join(SESSION_REPORT))?;
        if !first_frame_black(&report) {
            return if stop_not_partway_at_ten_seconds(&report) {
                Err(RunError::StopNotPartwayAtTenSeconds)
            } else {
                Ok(())
            };
        }
        if run_number == runs {
            return Err(RunError::BlackFirstFrame { runs });
        }
        recreate_folder(evidence)?;
        run_number += 1;
    }
}

/// Installs `clip` in the run's test library and checks it, then starts Shuriken in a private
/// headless Gamescope at `profile`, waits for the `startup` and `window` lines of its session
/// report, takes `steps` and quits it. Gamescope is stopped on every exit path, keeping the run's
/// logs and screenshots in `evidence`.
#[expect(
    clippy::too_many_arguments,
    reason = "debt: a struct for the run's paths: shuriken, clip, lavapipe_icd and evidence"
)]
fn run_profile(
    profile: &'static Profile,
    shuriken: &Path,
    clip: &Path,
    lavapipe_icd: &Path,
    evidence: &Path,
    steps: &[Step],
    interrupted: &Arc<AtomicBool>,
) -> Result<(), RunError> {
    let folders = RunFolders::create(clip)?;
    clip::check(&folders.clip)?;
    let mut gamescope = Gamescope::spawn(
        gamescope_command(profile, shuriken, &folders, lavapipe_icd),
        &folders.shuriken_data(),
        evidence,
        Arc::clone(interrupted),
    )?;
    gamescope.await_shuriken(&folders.session_report(), REPORT_LINE_TIMEOUT)?;
    let mut session = Session {
        displays: Displays::read(&folders.display_file())?,
        gamescope: &mut gamescope,
        tools: &Tools::default(),
        runtime: folders.runtime(),
        report: folders.session_report(),
        profile,
        screens: Vec::new(),
    };
    session.take_steps(steps)?;
    session.quit(QUIT_TIMEOUT)
}

/// Gamescope's headless backend at the profile's size, running Shuriken through [`LAUNCHER`] at
/// the profile's `Xft.dpi` on the test library, with its test redraw key and first-frame probe
/// on, only the run's own folders, mpv's null audio output and Mesa's software drivers (FR-12,
/// FR-16 and FR-17, `specs/006-playback-overlays.md`, UT-9, and `specs/007-watch-progress.md`,
/// Layer B playback).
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
        .env(TEST_REDRAW_VARIABLE, "1")
        .env(PROBE_VARIABLE, "1")
        .env(TEST_NULL_AUDIO_VARIABLE, "1")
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

/// How many `label` lines the session report at `report` holds.
fn report_line_count(report: &Path, label: &str) -> Result<usize, RunError> {
    Ok(count_report_lines(&read_report(report)?, label))
}

/// How many lines of `report`, after their `HH:MM:SS UTC  ` timestamp, start with `label:`.
fn count_report_lines(report: &str, label: &str) -> usize {
    report_entries(report, label).count()
}

/// What follows `label:` on the first line of `report` that starts with it after its
/// `HH:MM:SS UTC  ` timestamp.
#[must_use]
pub(crate) fn report_entry<'report>(report: &'report str, label: &str) -> Option<&'report str> {
    report_entries(report, label).next()
}

/// The `key=value` fields of a report `entry`, split at each space outside double quotes, as
/// Shuriken quotes a value that holds a space (`sub_title="Full Subtitles"`).
pub(crate) fn entry_fields(entry: &str) -> impl Iterator<Item = &str> {
    let mut quoted = false;
    entry
        .split(move |character| {
            if character == '"' {
                quoted = !quoted;
            }
            character == ' ' && !quoted
        })
        .filter(|field| !field.is_empty())
}

/// Whether the first `first_frame` line of `report` holds the field `black=yes`. A report without
/// one, as a run that plays nothing keeps, has no black first frame.
fn first_frame_black(report: &str) -> bool {
    report_entry(report, FIRST_FRAME_LABEL)
        .is_some_and(|entry| entry_fields(entry).any(|field| field == BLACK_FIRST_FRAME))
}

/// Whether the `fields` of a `progress:` entry are a stop's, the only ones holding [`STOP_KEY`].
#[must_use]
pub(crate) fn is_stop(fields: &[&str]) -> bool {
    fields.iter().any(|field| field.starts_with(STOP_KEY))
}

/// Whether the first stop `progress:` line of `report` lacks the whole field [`STOP_PARTWAY`] or
/// [`STOP_AT_TEN_SECONDS`]: false for a report without one, as a run that plays nothing keeps.
fn stop_not_partway_at_ten_seconds(report: &str) -> bool {
    report_entries(report, PROGRESS_LABEL)
        .map(|entry| entry_fields(entry).collect::<Vec<_>>())
        .find(|fields| is_stop(fields))
        .is_some_and(|fields| {
            !fields.contains(&STOP_PARTWAY) || !fields.contains(&STOP_AT_TEN_SECONDS)
        })
}

/// What follows `label:` on each line of `report` that starts with it after its
/// `HH:MM:SS UTC  ` timestamp.
pub(crate) fn report_entries<'report>(
    report: &'report str,
    label: &str,
) -> impl Iterator<Item = &'report str> {
    report.lines().filter_map(move |line| {
        line.split_once("  ")?
            .1
            .strip_prefix(label)?
            .strip_prefix(':')
    })
}

/// The profiles `names` selects, each once, in the order of its first name, or every profile
/// when `names` is empty.
fn selected_profiles(names: &[String]) -> Result<Vec<&'static Profile>, UnknownProfile> {
    if names.is_empty() {
        return Ok(PROFILES.iter().collect());
    }
    let mut selected = Vec::new();
    for name in names {
        let profile = profiles::profile(name)?;
        if !selected.contains(&profile) {
            selected.push(profile);
        }
    }
    Ok(selected)
}

/// The `cargo` that runs this command, as `cargo run` sets `CARGO`, else the one on `PATH`.
pub(crate) fn cargo_program(cargo_variable: Option<OsString>) -> PathBuf {
    cargo_variable
        .filter(|value| !value.is_empty())
        .map_or_else(|| PathBuf::from("cargo"), PathBuf::from)
}

/// Builds Shuriken with the `cargo` of this process into the folders of the running `xtask`, and
/// returns its path with those folders.
pub(crate) fn build_shuriken_of_running_xtask() -> Result<(PathBuf, BuildFolders), RunError> {
    let xtask = env::current_exe().map_err(RunError::NoExecutable)?;
    let build = BuildFolders::of(&xtask)?;
    let shuriken = build_shuriken(&cargo_program(env::var_os("CARGO")), &build)?;
    Ok((shuriken, build))
}

/// Builds Shuriken into the folders of `build`, so the run starts the Shuriken built with this
/// `xtask`, also under `--release` or another `--target-dir`, and returns its path.
fn build_shuriken(cargo: &Path, build: &BuildFolders) -> Result<PathBuf, RunError> {
    let status = Command::new(cargo)
        .args(["build", "--package", SHURIKEN, "--bin", SHURIKEN])
        .arg("--target-dir")
        .arg(&build.target)
        .arg("--profile")
        .arg(&build.cargo_profile)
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
    let shuriken = build.profile.join(SHURIKEN);
    if !shuriken.is_file() {
        return Err(RunError::NoShuriken { shuriken });
    }
    Ok(shuriken)
}

fn evidence_folder(target: &Path, profile: &Profile) -> PathBuf {
    target.join(EVIDENCE_FOLDER).join(profile.name)
}

/// A new folder below the system's temporary folder, removed when dropped.
fn temp_folder() -> Result<TempDir, RunError> {
    TempDir::new().map_err(|source| RunError::RunFolder {
        folder: env::temp_dir(),
        source,
    })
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
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::clip::tests::{FAKE_CLIP, listed, read_at, write_fake_clip};
    use crate::steel_thread::tests::size_text;
    use crate::tool::tests::{shell, write_script};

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
    fn a_repeated_name_selects_its_profile_once() {
        let selected = selected_profiles(&names(&["tv-720", "deck-lcd", "tv-720"])).unwrap();

        assert_eq!(profile_names(&selected), ["tv-720", "deck-lcd"]);
    }

    #[test]
    fn an_unknown_name_fails_the_run_listing_every_profile() {
        let error = evidence(
            &names(&["tv-720", "nope"]),
            &Arc::new(AtomicBool::new(false)),
        )
        .unwrap_err();

        let RunError::UnknownProfile(unknown) = &error else {
            panic!("expected an unknown profile, got {error:?}");
        };
        assert_eq!(unknown.name, "nope");
        assert!(error.to_string().contains("legion-go-2"), "{error}");
    }

    /// What [`run_each`] saw: the run's result, each profile run with its evidence folder, in
    /// profile order, and the printed lines.
    struct EachRun {
        result: Result<(), RunError>,
        runs: Vec<(&'static str, PathBuf)>,
        lines: Vec<String>,
    }

    impl EachRun {
        fn profiles_run(&self) -> Vec<&'static str> {
            self.runs.iter().map(|(name, _)| *name).collect()
        }
    }

    /// Runs `profiles` below `/work/target`, failing each with the error `fail` gives for its
    /// name.
    fn run_each(profiles: &[&str], fail: impl Fn(&str) -> Option<RunError> + Sync) -> EachRun {
        let profiles = selected_profiles(&names(profiles)).unwrap();
        let runs = Mutex::new(Vec::new());
        let mut lines = Vec::new();
        let result = run_each_profile(
            &profiles,
            Path::new("/work/target"),
            |profile, evidence| {
                runs.lock()
                    .unwrap()
                    .push((profile.name, evidence.to_owned()));
                fail(profile.name).map_or(Ok(()), Err)
            },
            |line| lines.push(line.to_owned()),
        );
        let mut runs = runs.into_inner().unwrap();
        runs.sort_by_key(|(name, _)| profiles.iter().position(|profile| profile.name == *name));
        EachRun {
            result,
            runs,
            lines,
        }
    }

    #[test]
    fn each_profile_runs_in_its_evidence_folder_and_prints_ok_with_it() {
        let each = run_each(&["tv-720", "deck-lcd"], |_| None);

        each.result.unwrap();
        assert_eq!(
            each.runs,
            [
                ("tv-720", PathBuf::from("/work/target/ui-evidence/tv-720")),
                (
                    "deck-lcd",
                    PathBuf::from("/work/target/ui-evidence/deck-lcd")
                ),
            ]
        );
        assert_eq!(
            each.lines,
            [
                "tv-720: ok /work/target/ui-evidence/tv-720",
                "deck-lcd: ok /work/target/ui-evidence/deck-lcd",
            ]
        );
    }

    #[test]
    fn the_run_continues_after_a_failed_profile_and_fails_naming_it() {
        let each = run_each(&["tv-720", "deck-lcd", "tv-4k"], |name| {
            (name == "deck-lcd").then_some(RunError::NoReportLine {
                label: STARTUP_LABEL,
                timeout: REPORT_LINE_TIMEOUT,
            })
        });

        let error = each.result.as_ref().unwrap_err();
        assert!(
            matches!(error, RunError::ProfilesFailed { profiles } if *profiles == ["deck-lcd"]),
            "{error:?}"
        );
        assert_eq!(error.to_string(), "the run failed at deck-lcd");
        assert_eq!(each.profiles_run(), ["tv-720", "deck-lcd", "tv-4k"]);
        assert_eq!(
            each.lines,
            [
                "tv-720: ok /work/target/ui-evidence/tv-720",
                "deck-lcd: failed: the session report gained no `startup:` line within 30 s",
                "tv-4k: ok /work/target/ui-evidence/tv-4k",
            ]
        );
    }

    #[test]
    fn a_run_failed_at_several_profiles_names_each() {
        let each = run_each(&["tv-720", "deck-lcd", "tv-4k"], |name| {
            (name != "deck-lcd").then_some(RunError::NotQuit {
                timeout: QUIT_TIMEOUT,
            })
        });

        assert_eq!(
            each.result.unwrap_err().to_string(),
            "the run failed at tv-720, tv-4k"
        );
    }

    #[test]
    fn an_interrupted_profile_ends_the_run_as_interrupted() {
        let each = run_each(&["tv-720", "deck-lcd", "tv-4k"], |name| {
            (name == "deck-lcd").then(|| RunError::Step {
                step: "02-move-down".to_owned(),
                source: Box::new(RunError::Interrupted),
            })
        });

        assert!(each.result.as_ref().unwrap_err().is_interrupted());
        assert_eq!(each.profiles_run(), ["tv-720", "deck-lcd"]);
        assert_eq!(
            each.lines.last().unwrap(),
            "deck-lcd: failed: step `02-move-down`: the run was interrupted"
        );
    }

    #[test]
    fn an_interrupted_run_lets_its_chunk_end_and_starts_no_later_chunk() {
        let each = run_each(&["tv-720", "deck-lcd", "tv-4k"], |name| {
            (name == "tv-720").then_some(RunError::Interrupted)
        });

        assert!(
            matches!(each.result, Err(RunError::Interrupted)),
            "{:?}",
            each.result
        );
        assert_eq!(each.profiles_run(), ["tv-720", "deck-lcd"]);
        assert_eq!(
            each.lines,
            [
                "tv-720: failed: the run was interrupted",
                "deck-lcd: ok /work/target/ui-evidence/deck-lcd",
            ]
        );
    }

    /// Polls `condition` until it holds, for at most `timeout`, and says whether it held.
    fn wait_for(timeout: Duration, condition: impl Fn() -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        while !condition() {
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
        true
    }

    #[test]
    fn two_profiles_run_at_once() {
        let started = AtomicUsize::new(0);
        let met = AtomicUsize::new(0);

        let each = run_each(&["tv-720", "deck-lcd"], |_| {
            started.fetch_add(1, Ordering::SeqCst);
            if wait_for(Duration::from_secs(5), || {
                started.load(Ordering::SeqCst) == 2
            }) {
                met.fetch_add(1, Ordering::SeqCst);
            }
            None
        });

        each.result.unwrap();
        assert_eq!(
            met.load(Ordering::SeqCst),
            2,
            "each run saw the other start"
        );
    }

    #[test]
    fn no_more_than_two_profiles_run_at_once() {
        let running = AtomicUsize::new(0);
        let most = AtomicUsize::new(0);

        let each = run_each(&["tv-720", "deck-lcd", "tv-4k"], |_| {
            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
            most.fetch_max(now, Ordering::SeqCst);
            wait_for(Duration::from_millis(500), || {
                running.load(Ordering::SeqCst) > 2
            });
            running.fetch_sub(1, Ordering::SeqCst);
            None
        });

        assert_eq!(each.profiles_run(), ["tv-720", "deck-lcd", "tv-4k"]);
        each.result.unwrap();
        let most = most.load(Ordering::SeqCst);
        assert!(most <= 2, "{most} profiles ran at once");
    }

    #[test]
    fn a_chunks_lines_come_in_profile_order_once_both_its_runs_end() {
        let profiles = selected_profiles(&names(&["tv-720", "deck-lcd"])).unwrap();
        for (waiting, awaited) in [("tv-720", "deck-lcd"), ("deck-lcd", "tv-720")] {
            let ended = Mutex::new(Vec::new());
            let mut lines = Vec::new();

            run_each_profile(
                &profiles,
                Path::new("/work/target"),
                |profile, _| {
                    if profile.name == waiting {
                        wait_for(Duration::from_secs(5), || {
                            ended.lock().unwrap().contains(&awaited)
                        });
                    }
                    ended.lock().unwrap().push(profile.name);
                    Ok(())
                },
                |line| lines.push((line.to_owned(), ended.lock().unwrap().len())),
            )
            .unwrap();

            assert_eq!(
                lines,
                [
                    ("tv-720: ok /work/target/ui-evidence/tv-720".to_owned(), 2),
                    (
                        "deck-lcd: ok /work/target/ui-evidence/deck-lcd".to_owned(),
                        2
                    ),
                ],
                "each line with the runs ended when it was printed, while {waiting} waited for \
                 {awaited} to end"
            );
        }
    }

    #[test]
    fn a_panicked_run_fails_its_profile_and_the_others_still_run() {
        let each = run_each(&["tv-720", "deck-lcd", "tv-4k"], |name| {
            if name == "deck-lcd" {
                panic!("the stand-in run broke");
            }
            None
        });

        let error = each.result.as_ref().unwrap_err();
        assert!(
            matches!(error, RunError::ProfilesFailed { profiles } if *profiles == ["deck-lcd"]),
            "{error:?}"
        );
        assert_eq!(each.profiles_run(), ["tv-720", "deck-lcd", "tv-4k"]);
        assert_eq!(
            each.lines,
            [
                "tv-720: ok /work/target/ui-evidence/tv-720",
                "deck-lcd: failed: the run panicked: the stand-in run broke",
                "tv-4k: ok /work/target/ui-evidence/tv-4k",
            ]
        );
    }

    #[test]
    fn a_panics_message_is_the_text_it_carried() {
        let text: Box<dyn Any + Send> = Box::new("broke");
        let string: Box<dyn Any + Send> = Box::new(String::from("broke too"));
        let number: Box<dyn Any + Send> = Box::new(3);

        assert_eq!(panic_message(&*text), "broke");
        assert_eq!(panic_message(&*string), "broke too");
        assert_eq!(panic_message(&*number), "no message");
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

    fn debug_build() -> BuildFolders {
        BuildFolders::of(Path::new("/work/target/debug/xtask")).unwrap()
    }

    #[test]
    fn a_failing_build_fails_the_run() {
        let error = build_shuriken(Path::new("false"), &debug_build()).unwrap_err();

        assert!(
            matches!(&error, RunError::BuildFailed { cargo, .. } if cargo == Path::new("false")),
            "{error:?}"
        );
    }

    #[test]
    fn a_build_that_cannot_start_names_the_cargo_it_tried() {
        let error = build_shuriken(Path::new("/nonexistent/cargo"), &debug_build()).unwrap_err();

        assert!(
            matches!(&error, RunError::BuildNotStarted { .. }),
            "{error:?}"
        );
        assert!(error.to_string().contains("/nonexistent/cargo"), "{error}");
    }

    #[test]
    fn the_build_folders_of_a_debug_xtask_lie_above_it_and_use_the_dev_profile() {
        assert_eq!(
            debug_build(),
            BuildFolders {
                target: PathBuf::from("/work/target"),
                profile: PathBuf::from("/work/target/debug"),
                cargo_profile: OsString::from("dev"),
            }
        );
    }

    #[test]
    fn the_build_folders_of_another_profile_use_the_cargo_profile_of_its_name() {
        for name in ["release", "profiling"] {
            let xtask = Path::new("/work/target").join(name).join("xtask");

            let build = BuildFolders::of(&xtask).unwrap();

            assert_eq!(build.profile, Path::new("/work/target").join(name));
            assert_eq!(build.cargo_profile, name);
        }
    }

    #[test]
    fn build_shuriken_builds_into_the_target_and_profile_folders_of_xtask() {
        let target = TempDir::new().unwrap();
        let debug = target.path().join("debug");
        fs::create_dir(&debug).unwrap();
        let record = TempDir::new().unwrap();
        let arguments = record.path().join("cargo.args");
        let cargo = write_script(
            record.path(),
            "cargo",
            &format!(
                "printf '%s\\n' \"$@\" > '{}'; : > '{}'",
                arguments.display(),
                debug.join("shuriken").display()
            ),
        );

        let shuriken = build_shuriken(&cargo, &BuildFolders::of(&debug.join("xtask")).unwrap());

        assert_eq!(shuriken.unwrap(), debug.join("shuriken"));
        let logged = fs::read_to_string(arguments).unwrap();
        let target_dir = target.path().to_str().unwrap();
        assert_eq!(
            logged.lines().collect::<Vec<_>>(),
            [
                "build",
                "--package",
                "shuriken",
                "--bin",
                "shuriken",
                "--target-dir",
                target_dir,
                "--profile",
                "dev",
            ]
        );
    }

    #[test]
    fn a_build_without_shuriken_names_where_it_looked() {
        let target = TempDir::new().unwrap();
        let debug = target.path().join("debug");

        let error = build_shuriken(
            Path::new("true"),
            &BuildFolders::of(&debug.join("xtask")).unwrap(),
        )
        .unwrap_err();

        let shuriken = debug.join("shuriken");
        assert!(
            matches!(&error, RunError::NoShuriken { shuriken: named } if *named == shuriken),
            "{error:?}"
        );
    }

    #[test]
    fn an_xtask_outside_a_build_folder_is_named() {
        let error = BuildFolders::of(Path::new("/xtask")).unwrap_err();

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

    /// The folders of a run whose test library holds the fake clip of `clip::tests`.
    fn run_folders() -> RunFolders {
        let clip_folder = TempDir::new().unwrap();
        RunFolders::create(&write_fake_clip(clip_folder.path())).unwrap()
    }

    #[test]
    fn run_folders_hold_the_runtime_data_and_test_library() {
        let folders = run_folders();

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
    fn run_folders_hold_the_clip_at_its_listed_size() {
        let folders = run_folders();

        assert_eq!(folders.clip, folders.library().join(clip::CLIP_PATH));
        assert_eq!(fs::metadata(&folders.clip).unwrap().len(), listed());
        assert_eq!(read_at(&folders.clip, 0, FAKE_CLIP.len()), FAKE_CLIP);
    }

    #[test]
    fn run_folders_fail_naming_a_clip_they_cannot_install() {
        let folder = TempDir::new().unwrap();
        let missing = folder.path().join("clip.mkv");

        let error = RunFolders::create(&missing).unwrap_err();

        assert!(
            matches!(&error, RunError::Clip(ClipError::Read { file, .. }) if *file == missing),
            "{error:?}"
        );
        assert!(error.to_string().contains("clip.mkv"), "{error}");
    }

    #[test]
    fn run_folders_are_removed_when_the_run_ends() {
        let folders = run_folders();
        let root = folders.root.path().to_owned();

        drop(folders);

        assert!(!root.exists());
    }

    #[test]
    fn gamescope_runs_headless_at_the_profiles_size_on_the_test_library() {
        let folders = run_folders();
        let profile = legion_go_2();

        let command = gamescope_command(
            profile,
            Path::new("/work/target/debug/shuriken"),
            &folders,
            Path::new("/mesa/lvp_icd.x86_64.json"),
        );

        assert_eq!(command.get_program(), "gamescope");
        let library = folders.library();
        let display_file = folders.display_file();
        let width = profile.width.to_string();
        let height = profile.height.to_string();
        let xft_dpi = profile.xft_dpi().to_string();
        let expected = [
            "--backend",
            "headless",
            "-W",
            &width,
            "-H",
            &height,
            "-w",
            &width,
            "-h",
            &height,
            "--",
            "sh",
            "-c",
            LAUNCHER,
            "shuriken-launcher",
            display_file.to_str().unwrap(),
            &xft_dpi,
            "/work/target/debug/shuriken",
            library.to_str().unwrap(),
        ];
        assert!(command.get_args().eq(expected), "{command:?}");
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
        let folders = run_folders();
        let record = TempDir::new().unwrap();

        let status = launcher_without_gamescope(&folders, record.path(), 0)
            .status()
            .unwrap();

        assert!(status.success(), "{status}");
        let read = |name: &str| fs::read_to_string(record.path().join(name)).unwrap();
        assert_eq!(read("xrdb.args"), "-nocpp -merge\n");
        assert_eq!(
            read("xrdb.input"),
            format!("Xft.dpi: {}\n", legion_go_2().xft_dpi())
        );
        assert_eq!(
            read("shuriken.args"),
            format!("{}\n", folders.library().display())
        );
    }

    #[test]
    fn the_launcher_writes_the_runs_displays_to_the_display_file() {
        let folders = run_folders();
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
        let folders = run_folders();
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
        let folders = run_folders();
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
            ("SHURIKEN_TEST_REDRAW", "1"),
            ("SHURIKEN_PROBE", "1"),
            ("SHURIKEN_TEST_NULL_AUDIO", "1"),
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
        let folders = run_folders();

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

        assert_eq!(count_report_lines(report, "startup"), 1);
        assert_eq!(count_report_lines(report, "scan"), 1);
        assert_eq!(count_report_lines(report, "window"), 0);
    }

    #[test]
    fn every_report_line_with_the_label_is_counted() {
        let report = "22:25:21 UTC  redraw: count=1\n\
                      22:25:22 UTC  scan: files=1 errors=0\n\
                      22:25:23 UTC  redraw: count=2\n";

        assert_eq!(count_report_lines(report, "redraw"), 2);
    }

    #[test]
    fn a_report_entry_is_the_text_after_the_first_line_with_its_label() {
        let (first, second) = (size_text(tv_720()), size_text(legion_go_2()));
        let report = format!(
            "22:25:21 UTC  scan: files=1 errors=0\n\
             22:25:21 UTC  window: screen={first}\n\
             22:25:22 UTC  window: screen={second}\n"
        );

        assert_eq!(
            report_entry(&report, "window"),
            Some(format!(" screen={first}").as_str())
        );
        assert_eq!(report_entry(&report, "startup"), None);
    }

    #[test]
    fn an_entry_splits_into_fields_at_spaces_outside_double_quotes() {
        let entry = " rule=japanese sub_title=\"Full Subtitles\"  sub_external=no";

        assert_eq!(
            entry_fields(entry).collect::<Vec<_>>(),
            [
                "rule=japanese",
                "sub_title=\"Full Subtitles\"",
                "sub_external=no"
            ]
        );
    }

    #[test]
    fn a_report_line_matches_its_whole_label_only() {
        let report = "22:25:21 UTC  startups: files=1\n\
                      22:25:21 UTC  error: message=\"startup: failed\"\n\
                      startup: no timestamp\n";

        assert_eq!(count_report_lines(report, "startup"), 0);
    }

    /// A session report of a run that played a file, whose `first_frame:` line says `black`.
    fn first_frame_report(black: &str) -> String {
        format!(
            "22:32:10 UTC  startup: list_ready_ms=178 files=12\n\
             22:32:14 UTC  first_frame: black={black}\n"
        )
    }

    #[test]
    fn a_first_frame_line_saying_black_yes_is_a_black_first_frame() {
        assert!(first_frame_black(&first_frame_report("yes")));
    }

    #[test]
    fn a_first_frame_line_saying_black_no_is_no_black_first_frame() {
        assert!(!first_frame_black(&first_frame_report("no")));
    }

    #[test]
    fn a_report_without_a_first_frame_line_has_no_black_first_frame() {
        let report = "22:32:10 UTC  startup: list_ready_ms=178 files=12\n\
                      22:32:11 UTC  error: message=\"first_frame: black=yes\"\n";

        assert!(!first_frame_black(report));
        assert!(!first_frame_black(""));
    }

    #[test]
    fn only_a_whole_black_yes_field_makes_the_first_frame_black() {
        assert!(!first_frame_black(&first_frame_report("yesterday")));
        assert!(!first_frame_black(
            "22:32:14 UTC  first_frame: not_black=yes\n"
        ));
    }

    /// A session report of a run whose first frame showed and whose clip stopped at `position`,
    /// then was marked watched.
    fn stop_report(position: &str) -> String {
        format!(
            "22:32:09 UTC  progress: entries=0 load_ms=0 status=missing\n\
             22:32:14 UTC  first_frame: black=no\n\
             22:32:40 UTC  progress: watched=no unfinished=yes position={position} duration=90\n\
             22:32:43 UTC  progress: mark=watched\n"
        )
    }

    #[test]
    fn an_unfinished_stop_line_at_position_10_is_a_stop_partway_at_ten_seconds() {
        assert!(!stop_not_partway_at_ten_seconds(&stop_report("10")));
    }

    #[test]
    fn a_finished_stop_line_at_position_10_is_not_a_stop_partway() {
        let finished = stop_report("10").replace("unfinished=yes", "unfinished=no");

        assert!(stop_not_partway_at_ten_seconds(&finished));
    }

    #[test]
    fn only_a_whole_unfinished_yes_field_makes_the_stop_partway() {
        let yesterday = stop_report("10").replace("unfinished=yes", "unfinished=yesterday");

        assert!(stop_not_partway_at_ten_seconds(&yesterday));
    }

    #[test]
    fn a_stop_line_at_another_position_is_not_a_stop_at_ten_seconds() {
        for position in ["20", "0", "9", "unknown"] {
            assert!(
                stop_not_partway_at_ten_seconds(&stop_report(position)),
                "{position}"
            );
        }
    }

    #[test]
    fn only_a_whole_position_10_field_puts_the_stop_at_ten_seconds() {
        assert!(stop_not_partway_at_ten_seconds(&stop_report("100")));
        assert!(stop_not_partway_at_ten_seconds(
            "22:32:40 UTC  progress: unfinished=yes last_position=10\n"
        ));
    }

    #[test]
    fn a_report_without_a_stop_line_has_no_stop_to_fail() {
        let without_stop = "22:32:09 UTC  progress: entries=0 load_ms=0 status=missing\n\
                            22:32:41 UTC  error: message=\"progress: unfinished=yes position=20\"\n\
                            22:32:43 UTC  progress: mark=watched position=20\n";

        assert!(!stop_not_partway_at_ten_seconds(without_stop));
        assert!(!stop_not_partway_at_ten_seconds(&first_frame_report("no")));
        assert!(!stop_not_partway_at_ten_seconds(""));
    }

    #[test]
    fn only_the_first_stop_line_counts() {
        let second_stop = "22:33:02 UTC  progress: watched=no unfinished=yes position=20\n";
        let at_ten_then_later = format!("{}{second_stop}", stop_report("10"));
        let later_then_at_ten = format!(
            "{}22:33:02 UTC  progress: watched=no unfinished=yes position=10\n",
            stop_report("20")
        );

        assert!(!stop_not_partway_at_ten_seconds(&at_ten_then_later));
        assert!(stop_not_partway_at_ten_seconds(&later_then_at_ten));
    }

    #[test]
    fn only_progress_fields_with_unfinished_are_a_stop() {
        assert!(is_stop(&["watched=yes", "unfinished=no", "position=90"]));
        assert!(!is_stop(&["mark=watched"]));
        assert!(!is_stop(&["entries=0", "load_ms=0", "status=missing"]));
    }

    #[test]
    fn only_the_first_first_frame_line_counts() {
        let report = format!(
            "{}22:33:02 UTC  first_frame: black=yes\n",
            first_frame_report("no")
        );

        assert!(!first_frame_black(&report));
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
            Gamescope::spawn(
                shell(script),
                &self.shuriken_data(),
                &self.evidence(),
                Arc::new(AtomicBool::new(false)),
            )
            .unwrap()
        }

        /// Spawns `script` as Gamescope for a run that has already been interrupted.
        fn spawn_interrupted(&self, script: &str) -> Gamescope {
            let gamescope = self.spawn(script);
            gamescope.interrupted.store(true, Ordering::Relaxed);
            gamescope
        }
    }

    #[test]
    fn a_gamescope_that_cannot_start_fails_the_run() {
        let folders = StandInFolders::create();

        let error = Gamescope::spawn(
            Command::new("/nonexistent/gamescope"),
            &folders.shuriken_data(),
            &folders.evidence(),
            Arc::new(AtomicBool::new(false)),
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

        let error = Gamescope::spawn(
            shell("exit 0"),
            &folders.shuriken_data(),
            &evidence,
            Arc::new(AtomicBool::new(false)),
        )
        .unwrap_err();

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
    fn the_redraw_wait_ends_when_the_report_gains_one_more_redraw_line() {
        let folders = StandInFolders::create();
        let report = folders.session_report();
        fs::write(&report, "00:00:01 UTC  redraw: count=1\n").unwrap();
        let mut gamescope = folders.spawn(&format!(
            "sleep 0.2; echo '00:00:02 UTC  redraw: count=2' >> '{}'; exec sleep 30",
            report.display()
        ));

        let waited = gamescope.await_redraw(&report, 1, Duration::from_secs(10));

        assert!(waited.is_ok(), "{waited:?}");
    }

    #[test]
    fn the_redraw_wait_fails_after_its_timeout_without_a_new_redraw_line() {
        let folders = StandInFolders::create();
        let report = folders.session_report();
        fs::write(&report, "00:00:01 UTC  redraw: count=1\n").unwrap();
        let mut gamescope = folders.spawn("exec sleep 30");
        let started = Instant::now();

        let error = gamescope
            .await_redraw(&report, 1, Duration::from_millis(200))
            .unwrap_err();

        assert!(
            matches!(
                &error,
                RunError::NoReportLine {
                    label: "redraw",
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
             echo '00:00:01 UTC  window: scale={1}' >> '{0}'; exec sleep 30",
            report.display(),
            legion_go_2().scale_text()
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
            "echo '00:00:01 UTC  window: scale={}' > '{}'; exec sleep 30",
            legion_go_2().scale_text(),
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
        let started = Instant::now();

        drop(gamescope);

        let took = started.elapsed();
        assert!(took < Duration::from_secs(5), "the drop took {took:?}");
        assert!(!process.exists());
    }

    #[test]
    fn dropping_gamescope_keeps_the_session_report_mpv_log_and_progress_file() {
        let folders = StandInFolders::create();
        let report = folders.session_report();
        let mut gamescope = folders.spawn(&format!(
            "echo 'mpv says hello' > '{}'; echo '{{}}' > '{}'; \
             echo '00:00:01 UTC  startup: files=1' > '{}'; exec sleep 30",
            folders.shuriken_data().join("mpv.log").display(),
            folders.shuriken_data().join("progress.json").display(),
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
        assert_eq!(
            fs::read_to_string(evidence.join("progress.json")).unwrap(),
            "{}\n"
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
    fn step_names_number_steps_from_one_two_digits_wide() {
        assert_eq!(step_name(1, "start"), "01-start");
        assert_eq!(step_name(12, "move-up"), "12-move-up");
    }

    #[test]
    fn the_display_file_gives_the_x_then_the_wayland_display() {
        assert_eq!(
            Displays::parse(":2\ngamescope-0\n"),
            Some(Displays {
                x11: ":2".to_owned(),
                wayland: "gamescope-0".to_owned(),
            })
        );
    }

    #[test]
    fn a_display_file_without_a_wayland_display_names_no_displays() {
        let folder = TempDir::new().unwrap();
        let file = folder.path().join("display");
        fs::write(&file, ":2\n\n").unwrap();

        let error = Displays::read(&file).unwrap_err();

        assert!(
            matches!(&error, RunError::NoDisplays { file: named } if *named == file),
            "{error:?}"
        );
    }

    #[test]
    fn a_missing_display_file_is_named() {
        let folder = TempDir::new().unwrap();
        let file = folder.path().join("display");

        let error = Displays::read(&file).unwrap_err();

        assert!(
            matches!(&error, RunError::DisplayFile { file: named, .. } if *named == file),
            "{error:?}"
        );
    }

    #[test]
    fn gamescopes_log_tells_whether_it_saved_a_screenshot() {
        let screenshot = Path::new("/target/ui-evidence/tv-720/01-start.png");
        let saved = "[gamescope] [\u{1b}[0;34mInfo\u{1b}[0m]  \u{1b}[0;37mxwm:\u{1b}[0m \
                     Screenshot saved to /target/ui-evidence/tv-720/01-start.png";
        let not_saved = "[gamescope] [Error] xwm: Failed to save screenshot to \
                         /target/ui-evidence/tv-720/01-start.png";

        assert_eq!(
            screenshot_outcome(saved, screenshot),
            Some(ScreenshotOutcome::Saved)
        );
        assert_eq!(
            screenshot_outcome(not_saved, screenshot),
            Some(ScreenshotOutcome::NotSaved)
        );
        assert_eq!(screenshot_outcome("xwm: started", screenshot), None);
    }

    #[test]
    fn gamescopes_log_of_another_screenshot_says_nothing_of_this_one() {
        let screenshot = Path::new("/evidence/01-start.png");
        let log = "xwm: Screenshot saved to /evidence/01-start.png.old\n\
                   xwm: Screenshot saved to /evidence/01-start.pn\n\
                   xwm: Screenshot saved to /other/01-start.png\n";

        assert_eq!(screenshot_outcome(log, screenshot), None);
    }

    fn tv_720() -> &'static Profile {
        profiles::profile("tv-720").unwrap()
    }

    /// Writes a PNG of `profile`'s screen size to `path`, with every channel of every pixel at
    /// `value`.
    fn write_png(path: &Path, profile: &Profile, value: u8) {
        let (width, height) = (profile.width, profile.height);
        let mut encoder = png::Encoder::new(File::create(path).unwrap(), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![value; (width * height * 4) as usize])
            .unwrap();
        writer.finish().unwrap();
    }

    /// Writes the `frame-<n>.png` the stand-in `gamescopectl` saves as its n-th screenshot, from
    /// 1, at `profile`'s screen size, with the n-th of `values` in every channel.
    fn write_frames(folders: &StandInFolders, profile: &Profile, values: &[u8]) {
        for (index, value) in values.iter().enumerate() {
            let frame = folders.root.path().join(format!("frame-{}.png", index + 1));
            write_png(&frame, profile, *value);
        }
    }

    #[test]
    fn a_screenshot_of_the_profiles_screen_size_passes() {
        let folder = TempDir::new().unwrap();
        let screenshot = folder.path().join("01-start.png");
        write_png(&screenshot, tv_720(), 0);

        let checked = require_screen_size(&screenshot, tv_720());

        assert!(checked.is_ok(), "{checked:?}");
    }

    #[test]
    fn a_screenshot_of_another_size_fails_naming_both_sizes() {
        let folder = TempDir::new().unwrap();
        let screenshot = folder.path().join("01-start.png");
        let (expected, other) = (tv_720(), legion_go_2());
        write_png(&screenshot, other, 0);

        let error = require_screen_size(&screenshot, expected).unwrap_err();

        let RunError::ScreenshotSize {
            width,
            height,
            profile,
            expected_width,
            expected_height,
            ..
        } = &error
        else {
            panic!("expected a screenshot size error, got {error:?}");
        };
        assert_eq!((*width, *height), (other.width, other.height));
        assert_eq!(*profile, expected.name);
        assert_eq!(
            (*expected_width, *expected_height),
            (expected.width, expected.height)
        );
        assert!(error.to_string().contains(&size_text(other)), "{error}");
        assert!(error.to_string().contains(&size_text(expected)), "{error}");
    }

    #[test]
    fn a_screenshot_that_is_no_png_or_missing_is_named() {
        let folder = TempDir::new().unwrap();
        let not_png = folder.path().join("01-start.png");
        fs::write(&not_png, "not a png").unwrap();
        let missing = folder.path().join("02-move-down.png");

        for screenshot in [not_png, missing] {
            let error = require_screen_size(&screenshot, tv_720()).unwrap_err();

            assert!(
                matches!(&error, RunError::UnreadableScreenshot { screenshot: named, .. } if *named == screenshot),
                "{error:?}"
            );
        }
    }

    #[test]
    fn settling_waits_while_gamescope_runs() {
        let folders = StandInFolders::create();
        let mut gamescope = folders.spawn("exec sleep 30");
        let started = Instant::now();

        gamescope.settle(Duration::from_millis(300)).unwrap();

        assert!(started.elapsed() >= Duration::from_millis(300));
    }

    #[test]
    fn settling_fails_when_gamescope_exits() {
        let folders = StandInFolders::create();
        let mut gamescope = folders.spawn("exit 3");

        let error = gamescope.settle(Duration::from_secs(10)).unwrap_err();

        assert!(
            matches!(&error, RunError::GamescopeStopped(status) if status.code() == Some(3)),
            "{error:?}"
        );
    }

    #[test]
    fn the_screenshot_wait_ends_when_gamescope_logs_it_saved() {
        let folders = StandInFolders::create();
        let screenshot = folders.evidence().join("01-start.png");
        let mut gamescope = folders.spawn(&format!(
            "sleep 0.2; echo 'xwm: Screenshot saved to {}'; exec sleep 30",
            screenshot.display()
        ));

        let waited = gamescope.await_screenshot(&screenshot, Duration::from_secs(10));

        assert!(waited.is_ok(), "{waited:?}");
    }

    #[test]
    fn the_screenshot_wait_fails_when_gamescope_cannot_save_it() {
        let folders = StandInFolders::create();
        let screenshot = folders.evidence().join("01-start.png");
        let mut gamescope = folders.spawn(&format!(
            "echo 'xwm: Failed to save screenshot to {}'; exec sleep 30",
            screenshot.display()
        ));

        let error = gamescope
            .await_screenshot(&screenshot, Duration::from_secs(10))
            .unwrap_err();

        assert!(
            matches!(&error, RunError::ScreenshotNotSaved { screenshot: named } if *named == screenshot),
            "{error:?}"
        );
    }

    #[test]
    fn the_screenshot_wait_fails_when_gamescope_exits() {
        let folders = StandInFolders::create();
        let mut gamescope = folders.spawn("exit 3");

        let error = gamescope
            .await_screenshot(
                &folders.evidence().join("01-start.png"),
                Duration::from_secs(10),
            )
            .unwrap_err();

        assert!(
            matches!(&error, RunError::GamescopeStopped(status) if status.code() == Some(3)),
            "{error:?}"
        );
    }

    #[test]
    fn the_screenshot_wait_fails_after_its_timeout() {
        let folders = StandInFolders::create();
        let mut gamescope = folders.spawn("exec sleep 30");

        let error = gamescope
            .await_screenshot(
                &folders.evidence().join("01-start.png"),
                Duration::from_millis(200),
            )
            .unwrap_err();

        assert!(matches!(&error, RunError::NoScreenshot { .. }), "{error:?}");
    }

    /// Stand-in tools that log their calls beside `folders`' evidence folder, and the times of
    /// key presses in `key.times`, of F12 presses in `f12.times`, of redraw lines in
    /// `redraw.times` and of screenshots in `screenshot.times`. `xdotool` reports `focused` as
    /// the focused window and 7 and 9 as Shuriken's, and exits `key_status` on `key`. On `key F12`
    /// it appends `redraw: count=<n>` to the session report 0.3 s later, as Shuriken does once the
    /// redraw's frame is drawn. On its n-th call, `gamescopectl` copies `frame-<n>.png` to the
    /// screenshot path and logs it as saved.
    fn stand_in_tools(folders: &StandInFolders, focused: &str, key_status: u8) -> Tools {
        let root = folders.root.path();
        let xdotool = write_script(
            root,
            "xdotool",
            &format!(
                "echo \"$DISPLAY ${{WAYLAND_DISPLAY-unset}} $*\" >> '{0}/xdotool.calls'\n\
                 case \"$1\" in\n\
                   getwindowfocus) echo {focused} ;;\n\
                   search) printf '7\\n9\\n' ;;\n\
                   key)\n\
                     if [ \"$2\" = F12 ]; then\n\
                       date +%s%N >> '{0}/f12.times'\n\
                       (\n\
                         sleep 0.3\n\
                         count=$(( $(cat '{1}' 2>/dev/null | grep -c '  redraw: ') + 1 ))\n\
                         date +%s%N >> '{0}/redraw.times'\n\
                         echo \"00:00:01 UTC  redraw: count=$count\" >> '{1}'\n\
                       ) > /dev/null 2>&1 &\n\
                     else\n\
                       date +%s%N >> '{0}/key.times'\n\
                     fi\n\
                     exit {key_status} ;;\n\
                 esac",
                root.display(),
                folders.session_report().display()
            ),
        );
        let gamescopectl = write_script(
            root,
            "gamescopectl",
            &format!(
                "echo \"$XDG_RUNTIME_DIR $GAMESCOPE_WAYLAND_DISPLAY ${{DISPLAY-unset}} $*\" \
                 >> '{0}/gamescopectl.calls'\n\
                 date +%s%N >> '{0}/screenshot.times'\n\
                 n=$(grep -c '' '{0}/gamescopectl.calls')\n\
                 cp \"{0}/frame-$n.png\" \"$2\"\n\
                 echo \"xwm: Screenshot saved to $2\" >> '{1}'",
                root.display(),
                folders.evidence().join("gamescope.log").display()
            ),
        );
        Tools {
            xdotool,
            gamescopectl,
        }
    }

    fn session<'run>(gamescope: &'run mut Gamescope, tools: &'run Tools) -> Session<'run> {
        let report = gamescope.shuriken_data.join(SESSION_REPORT);
        Session {
            gamescope,
            tools,
            displays: Displays {
                x11: ":2".to_owned(),
                wayland: "gamescope-0".to_owned(),
            },
            runtime: PathBuf::from("/run/runtime"),
            report,
            profile: tv_720(),
            screens: Vec::new(),
        }
    }

    fn step(name: &str, keys: &[&str]) -> Step {
        Step {
            name: name.to_owned(),
            keys: keys.iter().map(|key| (*key).to_owned()).collect(),
        }
    }

    /// The calls a stand-in tool logged, one per line; empty when it was never called.
    fn calls(folders: &StandInFolders, tool: &str) -> Vec<String> {
        fs::read_to_string(folders.root.path().join(format!("{tool}.calls")))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn each_step_leaves_a_numbered_screenshot_in_the_evidence_folder() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 2]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[]), step("move-down", &["Down", "Down"])])
            .unwrap();

        let evidence = folders.evidence();
        assert!(evidence.join("01-start.png").is_file());
        assert!(evidence.join("02-move-down.png").is_file());
        assert_eq!(
            calls(&folders, "gamescopectl"),
            [
                format!(
                    "/run/runtime gamescope-0 unset screenshot {}",
                    evidence.join("01-start.png").display()
                ),
                format!(
                    "/run/runtime gamescope-0 unset screenshot {}",
                    evidence.join("02-move-down.png").display()
                ),
            ]
        );
    }

    #[test]
    fn a_steps_keys_go_to_the_focused_shuriken_window_one_call_per_key() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 2]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[
                step("start", &[]),
                step("move-down", &["Down", "Page_Down"]),
            ])
            .unwrap();

        assert_eq!(
            calls(&folders, "xdotool"),
            [
                ":2 unset getwindowfocus",
                ":2 unset search --name ^Shuriken$",
                ":2 unset key F12",
                ":2 unset getwindowfocus",
                ":2 unset search --name ^Shuriken$",
                ":2 unset key F12",
                ":2 unset getwindowfocus",
                ":2 unset search --name ^Shuriken$",
                ":2 unset key Down",
                ":2 unset getwindowfocus",
                ":2 unset search --name ^Shuriken$",
                ":2 unset key Page_Down",
                ":2 unset getwindowfocus",
                ":2 unset search --name ^Shuriken$",
                ":2 unset key F12",
                ":2 unset getwindowfocus",
                ":2 unset search --name ^Shuriken$",
                ":2 unset key F12",
            ]
        );
    }

    /// The times, in nanoseconds since the epoch, a stand-in tool logged to `<name>.times`.
    fn times(folders: &StandInFolders, name: &str) -> Vec<u128> {
        fs::read_to_string(folders.root.path().join(format!("{name}.times")))
            .unwrap()
            .lines()
            .map(|line| line.parse().unwrap())
            .collect()
    }

    /// Nanoseconds since the epoch, as the stand-in tools log them.
    fn now_nanos() -> u128 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    }

    #[test]
    fn a_steps_keys_go_one_after_another_without_waits() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("move-down", &["Down", "Down"])])
            .unwrap();

        let keys = times(&folders, "key");
        assert_eq!(keys.len(), 2);
        let gap = keys[1].saturating_sub(keys[0]);
        assert!(
            gap < BUFFER_EXPIRY_TIME.as_nanos(),
            "the second key came {} ms after the first",
            gap / 1_000_000
        );
    }

    #[test]
    fn a_steps_redraw_key_waits_until_xwayland_frees_its_idle_buffers() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 2]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        let steps_began = now_nanos();
        session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[]), step("move-down", &["Down"])])
            .unwrap();

        let f12 = times(&folders, "f12");
        assert_eq!(f12.len(), 4, "two redraw keys per step");
        for (step, wait) in [
            ("start", f12[0].saturating_sub(steps_began)),
            (
                "move-down",
                f12[2].saturating_sub(times(&folders, "key")[0]),
            ),
        ] {
            assert!(
                wait >= RULE_008_BUFFER_WAIT.as_nanos(),
                "the {step} redraw key came {} ms after its step's keys",
                wait / 1_000_000
            );
        }
    }

    #[test]
    fn a_steps_screenshot_is_taken_after_its_own_redraw() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 2]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[]), step("move-down", &["Down"])])
            .unwrap();

        let f12 = times(&folders, "f12");
        let redraws = times(&folders, "redraw");
        let screenshots = times(&folders, "screenshot");
        assert_eq!(
            (f12.len(), redraws.len(), screenshots.len()),
            (4, 4, 2),
            "two redraw keys, two redraw lines and one screenshot per step"
        );
        for (step, screenshot) in screenshots.iter().enumerate() {
            let (first, second) = (2 * step, 2 * step + 1);
            assert!(
                f12[second] >= redraws[first],
                "step {step}'s second redraw key came before its first redraw line"
            );
            assert!(
                *screenshot >= redraws[second],
                "step {step}'s screenshot came {} ms before its second redraw line",
                redraws[second].saturating_sub(*screenshot) / 1_000_000
            );
        }
    }

    #[test]
    fn a_redraw_line_written_before_its_key_returns_ends_the_wait() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1]);
        let stand_ins = stand_in_tools(&folders, "9", 0);
        let report = folders.session_report();
        let tools = Tools {
            xdotool: write_script(
                folders.root.path(),
                "early-redraw-xdotool",
                &format!(
                    "if [ \"$*\" = 'key F12' ]; then\n\
                       count=$(( $(cat '{0}' 2>/dev/null | grep -c '  redraw: ') + 1 ))\n\
                       echo \"00:00:01 UTC  redraw: count=$count\" >> '{0}'\n\
                       exit 0\n\
                     fi\n\
                     exec '{1}' \"$@\"",
                    report.display(),
                    stand_ins.xdotool.display()
                ),
            ),
            gamescopectl: stand_ins.gamescopectl,
        };
        let mut gamescope = folders.spawn("exec sleep 30");

        let taken = session(&mut gamescope, &tools).take_steps(&[step("start", &[])]);

        assert!(taken.is_ok(), "{taken:?}");
        assert_eq!(
            count_report_lines(&read_report(&report).unwrap(), REDRAW_LABEL),
            2,
            "the stand-in wrote a redraw line for each of the step's two redraw keys"
        );
        assert!(folders.evidence().join("01-start.png").is_file());
    }

    /// RULE-008's least wait before a step's first redraw, written out so that a shorter wait fails.
    const RULE_008_BUFFER_WAIT: Duration = Duration::from_millis(1500);

    /// RULE-008's least wait after a step's last redraw, written out so that a shorter wait fails.
    const RULE_008_WAIT_AFTER_REDRAW: Duration = Duration::from_secs(1);

    #[test]
    fn a_steps_screenshot_waits_display_time_after_its_last_redraw() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 2]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[]), step("move-down", &["Down"])])
            .unwrap();

        let redraws = times(&folders, "redraw");
        let screenshots = times(&folders, "screenshot");
        assert_eq!((redraws.len(), screenshots.len()), (4, 2));
        for (step, screenshot) in screenshots.iter().enumerate() {
            let wait = screenshot.saturating_sub(redraws[2 * step + 1]);
            assert!(
                wait >= RULE_008_WAIT_AFTER_REDRAW.as_nanos(),
                "step {step}'s screenshot came {} ms after its last redraw line",
                wait / 1_000_000
            );
        }
    }

    /// Stand-in tools as [`stand_in_tools`] gives, whose `xdotool` on `key Return` starts a
    /// playback as Shuriken does: it appends a `tracks:` line to the session report at once and a
    /// `first_frame:` line `first_frame_delay` seconds later, logging that line's time in
    /// `first_frame.times`.
    fn playback_tools(folders: &StandInFolders, first_frame_delay: &str) -> Tools {
        let stand_ins = stand_in_tools(folders, "9", 0);
        let root = folders.root.path();
        Tools {
            xdotool: write_script(
                root,
                "playing-xdotool",
                &format!(
                    "if [ \"$*\" = 'key Return' ]; then\n\
                       echo '00:00:01 UTC  tracks: rule=japanese' >> '{1}'\n\
                       (\n\
                         sleep {first_frame_delay}\n\
                         echo '00:00:02 UTC  first_frame: black=no' >> '{1}'\n\
                         date +%s%N >> '{0}/first_frame.times'\n\
                       ) > /dev/null 2>&1 &\n\
                     fi\n\
                     exec '{2}' \"$@\"",
                    root.display(),
                    folders.session_report().display(),
                    stand_ins.xdotool.display()
                ),
            ),
            gamescopectl: stand_ins.gamescopectl,
        }
    }

    #[test]
    fn a_step_that_starts_playback_redraws_only_after_its_first_video_frame() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1]);
        let tools = playback_tools(&folders, "2");
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("play", &["Return"])])
            .unwrap();

        let first_frame = times(&folders, "first_frame")[0];
        let redraw_key = times(&folders, "f12")[0];
        assert!(
            redraw_key >= first_frame,
            "the play redraw key came {} ms before the first_frame line",
            first_frame.saturating_sub(redraw_key) / 1_000_000
        );
    }

    #[test]
    fn a_step_that_starts_playback_waits_for_xwayland_again_after_its_first_video_frame() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1]);
        let tools = playback_tools(&folders, "0.5");
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("play", &["Return"])])
            .unwrap();

        let wait = times(&folders, "f12")[0].saturating_sub(times(&folders, "first_frame")[0]);
        assert!(
            wait >= RULE_008_BUFFER_WAIT.as_nanos(),
            "the play redraw key came {} ms after the first_frame line",
            wait / 1_000_000
        );
    }

    #[test]
    fn a_retake_of_a_step_that_started_playback_waits_for_xwayland_again() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 1, 2]);
        let tools = playback_tools(&folders, "0");
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[]), step("play", &["Return"])])
            .unwrap();

        let screenshots = times(&folders, "screenshot");
        let f12 = times(&folders, "f12");
        assert_eq!(
            (screenshots.len(), f12.len()),
            (3, 6),
            "a take of start, then a take and a retake of play, each with two redraw keys"
        );
        let wait = f12[4].saturating_sub(screenshots[1]);
        assert!(
            wait >= (2 * RULE_008_BUFFER_WAIT).as_nanos(),
            "the retake's redraw key came {} ms after the stale screenshot",
            wait / 1_000_000
        );
    }

    #[test]
    fn a_step_after_a_playbacks_first_video_frame_waits_for_xwayland_once() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1]);
        fs::write(
            folders.session_report(),
            "00:00:01 UTC  tracks: rule=japanese\n00:00:02 UTC  first_frame: black=no\n",
        )
        .unwrap();
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("pause", &["space"])])
            .unwrap();

        let wait = times(&folders, "f12")[0].saturating_sub(times(&folders, "key")[0]);
        assert!(
            wait < (2 * RULE_008_BUFFER_WAIT).as_nanos(),
            "the pause redraw key came {} ms after its key",
            wait / 1_000_000
        );
    }

    /// FR-15's least wait before a screenshot, written out so that a shorter wait fails.
    const FR_15_SETTLE_TIME: Duration = Duration::from_millis(300);

    #[test]
    fn a_steps_screenshot_waits_for_shuriken_to_settle_after_its_last_key() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 2]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[]), step("move-down", &["Down"])])
            .unwrap();

        let wait = times(&folders, "screenshot")[1].saturating_sub(times(&folders, "key")[0]);
        assert!(
            wait >= FR_15_SETTLE_TIME.as_nanos(),
            "the move-down screenshot came {} ms after its key",
            wait / 1_000_000
        );
    }

    #[test]
    fn the_start_screenshot_waits_for_shuriken_to_settle() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        let steps_began = now_nanos();
        session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[])])
            .unwrap();

        let wait = times(&folders, "screenshot")[0].saturating_sub(steps_began);
        assert!(
            wait >= FR_15_SETTLE_TIME.as_nanos(),
            "the start screenshot came {} ms after the steps began",
            wait / 1_000_000
        );
    }

    #[test]
    fn no_key_is_sent_when_shuriken_lacks_the_focus() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1]);
        let tools = stand_in_tools(&folders, "5", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        let error = session(&mut gamescope, &tools)
            .take_steps(&[step("move-down", &["Down"])])
            .unwrap_err();

        let RunError::Step { step, source } = &error else {
            panic!("expected a failed step, got {error:?}");
        };
        assert_eq!(step, "01-move-down");
        assert!(
            matches!(&**source, RunError::NotFocused { focused, shuriken }
                if focused == "5" && shuriken == "7, 9"),
            "{source:?}"
        );
        assert_eq!(
            calls(&folders, "xdotool"),
            [
                ":2 unset getwindowfocus",
                ":2 unset search --name ^Shuriken$"
            ]
        );
        assert!(!folders.evidence().join("01-move-down.png").exists());
    }

    #[test]
    fn a_failing_key_press_fails_its_step() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1]);
        let tools = stand_in_tools(&folders, "9", 1);
        let mut gamescope = folders.spawn("exec sleep 30");

        let error = session(&mut gamescope, &tools)
            .take_steps(&[step("move-down", &["Down"])])
            .unwrap_err();

        let RunError::Step { step, source } = &error else {
            panic!("expected a failed step, got {error:?}");
        };
        assert_eq!(step, "01-move-down");
        assert!(
            matches!(&**source, RunError::Tool(ToolError::Failed { command, .. }) if command.ends_with("key Down")),
            "{source:?}"
        );
    }

    #[test]
    fn a_screenshot_not_of_the_screen_size_fails_its_step() {
        let folders = StandInFolders::create();
        write_frames(&folders, legion_go_2(), &[1]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        let error = session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[])])
            .unwrap_err();

        assert!(
            matches!(&error, RunError::Step { step, source }
                if step == "01-start" && matches!(**source, RunError::ScreenshotSize { .. })),
            "{error:?}"
        );
    }

    /// The names of the PNG files in `folder`, in name order.
    fn png_names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".png"))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_stale_screenshot_is_taken_again() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 1, 2]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[]), step("move-down", &["Down"])])
            .unwrap();

        let evidence = folders.evidence();
        assert_eq!(
            calls(&folders, "gamescopectl").last().unwrap(),
            &format!(
                "/run/runtime gamescope-0 unset screenshot {}",
                evidence.join("02-move-down-retake-1.png").display()
            )
        );
        assert_eq!(
            times(&folders, "f12").len(),
            6,
            "the retake redraws twice, as each take does"
        );
        assert_eq!(
            fs::read(evidence.join("02-move-down.png")).unwrap(),
            fs::read(folders.root.path().join("frame-3.png")).unwrap(),
            "the step keeps its retaken screenshot"
        );
        assert_eq!(png_names(&evidence), ["01-start.png", "02-move-down.png"]);
    }

    #[test]
    fn a_screenshot_that_stays_stale_fails_its_step() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 2, 1, 2, 1]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        let error = session(&mut gamescope, &tools)
            .take_steps(&[
                step("start", &[]),
                step("move-down", &["Down"]),
                step("move-up", &["Up"]),
            ])
            .unwrap_err();

        let RunError::Step { step, source } = &error else {
            panic!("expected a failed step, got {error:?}");
        };
        assert_eq!(step, "03-move-up");
        assert!(
            matches!(&**source, RunError::StaleScreenshot { screenshot, earlier, retakes: 2 }
                if *screenshot == folders.evidence().join("03-move-up.png")
                    && earlier == "01-start"),
            "{source:?}"
        );
        assert_eq!(
            calls(&folders, "gamescopectl").len(),
            5,
            "one take each of start and move-down, then a take and two retakes of move-up"
        );
    }

    #[test]
    fn an_all_black_screenshot_is_taken_again() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[0, 2]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[])])
            .unwrap();

        let evidence = folders.evidence();
        assert_eq!(
            calls(&folders, "gamescopectl").last().unwrap(),
            &format!(
                "/run/runtime gamescope-0 unset screenshot {}",
                evidence.join("01-start-retake-1.png").display()
            )
        );
        assert_eq!(
            fs::read(evidence.join("01-start.png")).unwrap(),
            fs::read(folders.root.path().join("frame-2.png")).unwrap(),
            "the step keeps its retaken screenshot"
        );
        assert_eq!(png_names(&evidence), ["01-start.png"]);
    }

    #[test]
    fn a_screenshot_that_stays_black_fails_its_step() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 0, 0, 0]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        let error = session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[]), step("move-down", &["Down"])])
            .unwrap_err();

        let RunError::Step { step, source } = &error else {
            panic!("expected a failed step, got {error:?}");
        };
        assert_eq!(step, "02-move-down");
        assert!(
            matches!(&**source, RunError::BlackScreenshot { screenshot, retakes: 2 }
                if *screenshot == folders.evidence().join("02-move-down.png")),
            "{source:?}"
        );
        assert_eq!(
            calls(&folders, "gamescopectl").len(),
            4,
            "one take of start, then a take and two retakes of move-down"
        );
    }

    #[test]
    fn a_screenshot_that_shows_after_two_black_ones_passes_its_step() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[0, 0, 3]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[])])
            .unwrap();

        assert_eq!(
            fs::read(folders.evidence().join("01-start.png")).unwrap(),
            fs::read(folders.root.path().join("frame-3.png")).unwrap()
        );
        assert_eq!(calls(&folders, "gamescopectl").len(), 3);
    }

    #[test]
    fn a_retake_that_cannot_replace_its_screenshot_fails_its_step() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1, 1, 2]);
        let stand_ins = stand_in_tools(&folders, "9", 0);
        let tools = Tools {
            gamescopectl: write_script(
                folders.root.path(),
                "blocking-gamescopectl",
                &format!(
                    "'{}' \"$@\"\n\
                     case \"$2\" in\n\
                       *-retake-1.png)\n\
                         screenshot=\"${{2%-retake-1.png}}.png\"\n\
                         rm \"$screenshot\" && mkdir -p \"$screenshot/blocked\" ;;\n\
                     esac",
                    stand_ins.gamescopectl.display()
                ),
            ),
            xdotool: stand_ins.xdotool,
        };
        let mut gamescope = folders.spawn("exec sleep 30");

        let error = session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[]), step("move-down", &["Down"])])
            .unwrap_err();

        let evidence = folders.evidence();
        assert!(
            matches!(&error, RunError::Step { step, source } if step == "02-move-down"
                && matches!(&**source, RunError::RetakeNotKept { retake, screenshot, .. }
                    if *retake == evidence.join("02-move-down-retake-1.png")
                        && *screenshot == evidence.join("02-move-down.png"))),
            "{error:?}"
        );
    }

    #[test]
    fn a_step_fails_when_gamescope_has_exited() {
        let folders = StandInFolders::create();
        write_frames(&folders, tv_720(), &[1]);
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exit 3");
        gamescope.child.wait().unwrap();

        let error = session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[])])
            .unwrap_err();

        assert!(
            matches!(&error, RunError::Step { source, .. }
                if matches!(**source, RunError::GamescopeStopped(_))),
            "{error:?}"
        );
        assert!(calls(&folders, "gamescopectl").is_empty());
    }

    #[test]
    fn quitting_presses_q_in_shuriken_and_waits_for_gamescope_to_exit() {
        let folders = StandInFolders::create();
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn(&format!(
            "until grep -qs ' key q$' '{}/xdotool.calls'; do sleep 0.05; done",
            folders.root.path().display()
        ));

        session(&mut gamescope, &tools)
            .quit(Duration::from_secs(10))
            .unwrap();

        assert_eq!(
            calls(&folders, "xdotool"),
            [
                ":2 unset getwindowfocus",
                ":2 unset search --name ^Shuriken$",
                ":2 unset key q",
            ]
        );
        assert!(gamescope.child.try_wait().unwrap().is_some());
    }

    #[test]
    fn a_shuriken_that_does_not_quit_fails_the_run() {
        let folders = StandInFolders::create();
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn("exec sleep 30");

        let error = session(&mut gamescope, &tools)
            .quit(Duration::from_millis(200))
            .unwrap_err();

        assert!(matches!(&error, RunError::NotQuit { .. }), "{error:?}");
        assert!(gamescope.child.try_wait().unwrap().is_none());
    }

    /// Asserts that `wait` on an interrupted, still running Gamescope ends the run at once.
    fn assert_interrupts(
        wait: impl FnOnce(&mut Gamescope, &StandInFolders) -> Result<(), RunError>,
    ) {
        let folders = StandInFolders::create();
        let mut gamescope = folders.spawn_interrupted("exec sleep 30");
        let started = Instant::now();

        let error = wait(&mut gamescope, &folders).unwrap_err();

        assert!(matches!(&error, RunError::Interrupted), "{error:?}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn an_interruption_ends_the_report_wait() {
        assert_interrupts(|gamescope, folders| {
            gamescope.await_report_line(
                &folders.session_report(),
                "startup",
                Duration::from_secs(10),
            )
        });
    }

    #[test]
    fn an_interruption_ends_the_redraw_wait() {
        assert_interrupts(|gamescope, folders| {
            gamescope.await_redraw(&folders.session_report(), 0, Duration::from_secs(10))
        });
    }

    #[test]
    fn an_interruption_ends_the_settling() {
        assert_interrupts(|gamescope, _| gamescope.settle(Duration::from_secs(10)));
    }

    #[test]
    fn an_interruption_ends_the_screenshot_wait() {
        assert_interrupts(|gamescope, folders| {
            gamescope.await_screenshot(
                &folders.evidence().join("01-start.png"),
                Duration::from_secs(10),
            )
        });
    }

    #[test]
    fn an_interruption_ends_the_wait_for_shuriken_to_quit() {
        assert_interrupts(|gamescope, _| gamescope.await_exit(Duration::from_secs(10)));
    }

    #[test]
    fn an_interrupted_run_reports_the_interruption_when_gamescope_has_also_exited() {
        let folders = StandInFolders::create();
        let mut gamescope = folders.spawn_interrupted("exit 3");
        gamescope.child.wait().unwrap();

        let error = gamescope
            .await_report_line(
                &folders.session_report(),
                "startup",
                Duration::from_secs(10),
            )
            .unwrap_err();

        assert!(matches!(&error, RunError::Interrupted), "{error:?}");
    }

    #[test]
    fn an_interruption_during_a_step_is_an_interrupted_run() {
        let folders = StandInFolders::create();
        let tools = stand_in_tools(&folders, "9", 0);
        let mut gamescope = folders.spawn_interrupted("exec sleep 30");

        let error = session(&mut gamescope, &tools)
            .take_steps(&[step("start", &[])])
            .unwrap_err();

        assert!(
            matches!(&error, RunError::Step { step, .. } if step == "01-start"),
            "{error:?}"
        );
        assert!(error.is_interrupted());
        assert!(!RunError::GamescopeStopped(ExitStatus::default()).is_interrupted());
        assert!(
            !RunError::Step {
                step: "01-start".to_owned(),
                source: Box::new(RunError::NotQuit {
                    timeout: QUIT_TIMEOUT
                }),
            }
            .is_interrupted()
        );
    }

    /// What [`run_until_playback_passes`] gives for a stand-in run that keeps, in turn, each of
    /// `reports` as its session report, with how many times it ran.
    fn run_with_reports(reports: &[String]) -> (Result<(), RunError>, usize) {
        let evidence = TempDir::new().unwrap();
        let mut runs = 0;
        let result = run_until_playback_passes(evidence.path(), || {
            fs::write(evidence.path().join(SESSION_REPORT), &reports[runs]).unwrap();
            runs += 1;
            Ok(())
        });
        (result, runs)
    }

    /// [`run_with_reports`] with reports whose `first_frame:` line says each of `first_frames`.
    fn run_with_first_frames(first_frames: &[&str]) -> (Result<(), RunError>, usize) {
        let reports: Vec<String> = first_frames
            .iter()
            .map(|black| first_frame_report(black))
            .collect();
        run_with_reports(&reports)
    }

    /// [`run_with_reports`] with reports whose clip stopped at each of `positions`.
    fn run_with_stops(positions: &[&str]) -> (Result<(), RunError>, usize) {
        let reports: Vec<String> = positions
            .iter()
            .map(|position| stop_report(position))
            .collect();
        run_with_reports(&reports)
    }

    #[test]
    fn a_stop_at_ten_seconds_ends_the_profile_after_one_run() {
        let (result, runs) = run_with_stops(&["10"]);

        result.unwrap();
        assert_eq!(runs, 1);
    }

    #[test]
    fn a_stop_past_ten_seconds_fails_the_profile_after_one_run() {
        let (result, runs) = run_with_stops(&["20", "10"]);

        let error = result.unwrap_err();
        assert!(
            matches!(error, RunError::StopNotPartwayAtTenSeconds),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            "the session report's stop `progress:` line did not hold both `unfinished=yes` and \
             `position=10`"
        );
        assert_eq!(runs, 1);
    }

    #[test]
    fn a_finished_stop_at_ten_seconds_fails_the_profile_after_one_run() {
        let finished = stop_report("10").replace("unfinished=yes", "unfinished=no");

        let (result, runs) = run_with_reports(&[finished, stop_report("10")]);

        let error = result.unwrap_err();
        assert!(
            matches!(error, RunError::StopNotPartwayAtTenSeconds),
            "{error:?}"
        );
        assert_eq!(runs, 1);
    }

    #[test]
    fn the_evidence_of_a_stop_past_ten_seconds_stays() {
        let evidence = TempDir::new().unwrap();
        let report = evidence.path().join(SESSION_REPORT);

        run_until_playback_passes(evidence.path(), || {
            fs::write(&report, stop_report("20")).unwrap();
            Ok(())
        })
        .unwrap_err();

        assert_eq!(fs::read_to_string(&report).unwrap(), stop_report("20"));
    }

    #[test]
    fn a_black_first_frame_runs_the_profile_again_even_with_a_stop_at_ten_seconds() {
        let black_with_stop_at_ten = stop_report("10").replace("black=no", "black=yes");

        let (result, runs) = run_with_reports(&[black_with_stop_at_ten, stop_report("10")]);

        result.unwrap();
        assert_eq!(runs, 2);
    }

    #[test]
    fn a_stop_past_ten_seconds_after_a_black_first_frame_fails_the_profile_at_once() {
        let (result, runs) = run_with_reports(&[
            first_frame_report("yes"),
            stop_report("20"),
            stop_report("10"),
        ]);

        let error = result.unwrap_err();
        assert!(
            matches!(error, RunError::StopNotPartwayAtTenSeconds),
            "{error:?}"
        );
        assert_eq!(runs, 2);
    }

    #[test]
    fn a_black_first_frame_runs_the_profile_again_whatever_its_stop() {
        let black_with_late_stop = stop_report("20").replace("black=no", "black=yes");

        let (result, runs) = run_with_reports(&[black_with_late_stop, stop_report("10")]);

        result.unwrap();
        assert_eq!(runs, 2);
    }

    #[test]
    fn a_first_frame_that_shows_ends_the_profile_after_one_run() {
        let (result, runs) = run_with_first_frames(&["no"]);

        result.unwrap();
        assert_eq!(runs, 1);
    }

    #[test]
    fn a_black_first_frame_runs_the_profile_again() {
        let (result, runs) = run_with_first_frames(&["yes", "no"]);

        result.unwrap();
        assert_eq!(runs, 2);
    }

    #[test]
    fn a_frame_that_shows_after_two_black_ones_passes_the_profile() {
        let (result, runs) = run_with_first_frames(&["yes", "yes", "no"]);

        result.unwrap();
        assert_eq!(runs, 3);
    }

    #[test]
    fn three_black_first_frames_fail_the_profile() {
        let (result, runs) = run_with_first_frames(&["yes", "yes", "yes"]);

        let error = result.unwrap_err();
        assert!(
            matches!(error, RunError::BlackFirstFrame { runs: 3 }),
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            "the session report's `first_frame:` line said `black=yes` in the last of 3 runs"
        );
        assert_eq!(runs, 3);
    }

    #[test]
    fn a_run_again_starts_in_an_emptied_evidence_folder() {
        let target = TempDir::new().unwrap();
        let evidence = target.path().join("tv-720");
        fs::create_dir(&evidence).unwrap();
        let mut found_at_start = Vec::new();

        run_until_playback_passes(&evidence, || {
            found_at_start.push(fs::read_dir(&evidence).unwrap().count());
            let black = if found_at_start.len() == 1 {
                "yes"
            } else {
                "no"
            };
            fs::write(evidence.join("09-play.png"), "black").unwrap();
            fs::write(evidence.join(SESSION_REPORT), first_frame_report(black)).unwrap();
            Ok(())
        })
        .unwrap();

        assert_eq!(found_at_start, [0, 0]);
        assert!(evidence.join("09-play.png").is_file());
    }

    #[test]
    fn the_evidence_of_the_last_black_run_stays() {
        let evidence = TempDir::new().unwrap();
        let report = evidence.path().join(SESSION_REPORT);

        run_until_playback_passes(evidence.path(), || {
            fs::write(&report, first_frame_report("yes")).unwrap();
            Ok(())
        })
        .unwrap_err();

        assert_eq!(
            fs::read_to_string(&report).unwrap(),
            first_frame_report("yes")
        );
    }

    #[test]
    fn a_run_that_kept_no_session_report_ends_the_profile_after_one_run() {
        let evidence = TempDir::new().unwrap();
        let mut runs = 0;

        run_until_playback_passes(evidence.path(), || {
            runs += 1;
            Ok(())
        })
        .unwrap();

        assert_eq!(runs, 1);
    }

    #[test]
    fn a_failed_run_ends_the_profile_with_its_error_and_no_run_again() {
        let evidence = TempDir::new().unwrap();
        let mut runs = 0;

        let error = run_until_playback_passes(evidence.path(), || {
            runs += 1;
            fs::write(
                evidence.path().join(SESSION_REPORT),
                first_frame_report("yes"),
            )
            .unwrap();
            Err(RunError::Interrupted)
        })
        .unwrap_err();

        assert!(matches!(error, RunError::Interrupted), "{error:?}");
        assert_eq!(runs, 1);
    }

    #[test]
    fn a_kept_report_that_cannot_be_read_fails_the_profile() {
        let evidence = TempDir::new().unwrap();
        let report = evidence.path().join(SESSION_REPORT);
        fs::create_dir(&report).unwrap();

        let error = run_until_playback_passes(evidence.path(), || Ok(())).unwrap_err();

        assert!(
            matches!(&error, RunError::Report { report: named, .. } if *named == report),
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
