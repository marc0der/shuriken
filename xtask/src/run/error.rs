//! The ways a Layer B run fails.

use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::time::Duration;

use xtask::library::GenerateError;
use xtask::preflight::PreflightError;
use xtask::profiles::UnknownProfile;
use xtask::steps::StepsError;

use super::{
    BLACK_FIRST_FRAME, FIRST_FRAME_LABEL, PROGRESS_LABEL, STOP_AT_TEN_SECONDS, STOP_PARTWAY,
};
use crate::clip::ClipError;
use crate::tool::ToolError;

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
