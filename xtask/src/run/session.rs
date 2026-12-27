//! A Layer B session: the repository steps taken in Shuriken's window, each with its waits, its
//! redraws and its screenshot, then the quit (`specs/003-ui-test-harness.md`, FR-13, and
//! `rules/ui-testing.md`, RULE-008).

use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use xtask::profiles::Profile;
use xtask::steps::Step;

use super::{
    Displays, FIRST_FRAME_LABEL, Gamescope, REDRAW_LABEL, REPORT_LINE_TIMEOUT, RunError,
    TRACKS_LABEL, count_report_lines, read_report, report_line_count, step_name,
};
use crate::{steel_thread, tool};

/// How long a step waits after its keys, and again after the first video frame of a playback they
/// started, before it asks Shuriken to redraw. Without a GPU, Xwayland draws into shared-memory
/// buffers and frees one idle for 1 s; Gamescope keeps the texture it copied from a buffer when
/// first shown, so a frame drawn into a reused buffer shows that buffer's first frame.
pub(super) const BUFFER_EXPIRY_TIME: Duration = Duration::from_millis(1500);
/// How long a step that presses an arrow during playback waits after its keys in place of
/// [`BUFFER_EXPIRY_TIME`]:
/// the 1.5 s `PILL_TIME` of the seek pill an arrow shows (`src/app/pill.rs`), then
/// [`BUFFER_EXPIRY_TIME`] after the frame that hides it, so that no redraw lands in a buffer that
/// first held the pill (`specs/027-chapter-seeks.md`, Layer B).
const PILL_WAIT: Duration = Duration::from_secs(3);
/// The `xdotool` names of the arrow keys, each of which seeks during playback.
const ARROW_KEYS: [&str; 4] = ["Left", "Right", "Up", "Down"];
/// The line Shuriken writes when a playback stops (`src/main.rs`).
const STOP_LABEL: &str = "stop";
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
const XDOTOOL: &str = "xdotool";
const GAMESCOPECTL: &str = "gamescopectl";
/// The `xdotool search --name` pattern of Shuriken's window title, `Shuriken` in `ui/app.slint`.
const SHURIKEN_WINDOW_NAME: &str = "^Shuriken$";

/// The programs a run drives Shuriken and takes screenshots with.
#[derive(Debug)]
pub(super) struct Tools {
    pub(super) xdotool: PathBuf,
    pub(super) gamescopectl: PathBuf,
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
pub(super) struct Session<'run> {
    pub(super) gamescope: &'run mut Gamescope,
    pub(super) tools: &'run Tools,
    pub(super) displays: Displays,
    pub(super) runtime: PathBuf,
    pub(super) report: PathBuf,
    pub(super) profile: &'static Profile,
    /// The name of each step taken, with the hash of its screenshot's pixels.
    pub(super) screens: Vec<(String, u64)>,
}

impl Session<'_> {
    /// Takes each step in turn, leaving `<NN>-<step>.png` in the evidence folder (FR-13).
    pub(super) fn take_steps(&mut self, steps: &[Step]) -> Result<(), RunError> {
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
        let report = read_report(&self.report)?;
        let first_frames = count_report_lines(&report, FIRST_FRAME_LABEL);
        let wait = first_wait(
            keys,
            count_report_lines(&report, TRACKS_LABEL),
            count_report_lines(&report, STOP_LABEL),
        );
        self.press_keys(keys)?;
        let screenshot = self.gamescope.evidence.join(format!("{name}.png"));
        let mut screen = self.shoot(&screenshot, wait, first_frames)?;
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
    /// pixels show. Its first wait is [`BUFFER_EXPIRY_TIME`], as any seek pill hid before the
    /// step's first screenshot.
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
        let screen = self.shoot(&retaken, BUFFER_EXPIRY_TIME, first_frames)?;
        fs::rename(&retaken, screenshot).map_err(|source| RunError::RetakeNotKept {
            retake: retaken,
            screenshot: screenshot.to_owned(),
            source,
        })?;
        Ok(screen)
    }

    /// Waits `first_wait`, at least [`BUFFER_EXPIRY_TIME`], so that Xwayland frees its idle
    /// buffers, then until each playback has drawn its first video frame. When the session report
    /// holds more `first_frame` lines than the `first_frames` it held before the step's keys, waits
    /// for Xwayland again, as the frames that start playback kept it from freeing them. Then has
    /// Shuriken redraw twice, so that Gamescope shows the first redraw's frame, waits until it is
    /// on screen, and takes the screenshot `screenshot`, which must have the profile's screen size
    /// (FR-15 as `specs/005-browse-screen.md` overrides it). Returns what its pixels show.
    fn shoot(
        &mut self,
        screenshot: &Path,
        first_wait: Duration,
        first_frames: usize,
    ) -> Result<Screen, RunError> {
        self.gamescope.settle(first_wait)?;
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
    pub(super) fn quit(&mut self, timeout: Duration) -> Result<(), RunError> {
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

/// How long a step that presses `keys` waits after them before its redraws: [`PILL_WAIT`] when
/// they hold an arrow and a clip plays, as the session report held more `tracks` lines than
/// `stop` lines before them, else [`BUFFER_EXPIRY_TIME`], as an arrow in browse shows no pill.
fn first_wait(keys: &[String], tracks_lines: usize, stop_lines: usize) -> Duration {
    let playing = tracks_lines > stop_lines;
    if playing && keys.iter().any(|key| ARROW_KEYS.contains(&key.as_str())) {
        PILL_WAIT
    } else {
        BUFFER_EXPIRY_TIME
    }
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
pub(super) fn require_screen_size(
    screenshot: &Path,
    profile: &'static Profile,
) -> Result<(), RunError> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_that_presses_an_arrow_during_playback_first_waits_out_the_seek_pill() {
        for arrow in ARROW_KEYS {
            let keys = ["y", arrow].map(String::from);
            assert_eq!(first_wait(&keys, 1, 0), PILL_WAIT, "{arrow}");
            assert_eq!(first_wait(&keys, 3, 2), PILL_WAIT, "{arrow} after a stop");
        }
    }

    #[test]
    fn a_step_that_presses_an_arrow_in_browse_first_waits_for_xwaylands_buffers() {
        for arrow in ARROW_KEYS {
            let keys = [arrow.to_owned()];
            assert_eq!(first_wait(&keys, 0, 0), BUFFER_EXPIRY_TIME, "{arrow}");
            assert_eq!(
                first_wait(&keys, 2, 2),
                BUFFER_EXPIRY_TIME,
                "{arrow} after a stop"
            );
        }
    }

    #[test]
    fn a_step_without_an_arrow_first_waits_for_xwaylands_buffers() {
        let browse = ["Page_Down", "Escape", "space", "w"].map(String::from);
        for (tracks_lines, stop_lines) in [(0, 0), (1, 0)] {
            assert_eq!(
                first_wait(&[], tracks_lines, stop_lines),
                BUFFER_EXPIRY_TIME
            );
            assert_eq!(
                first_wait(&["Return".to_owned()], tracks_lines, stop_lines),
                BUFFER_EXPIRY_TIME
            );
            assert_eq!(
                first_wait(&browse, tracks_lines, stop_lines),
                BUFFER_EXPIRY_TIME
            );
        }
    }
}
