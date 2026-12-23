//! The mpv player: its options, commands, observed properties and events.

use std::cell::Cell;
use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, Once, PoisonError};

use libmpv2::events::{Event, PropertyData};
use libmpv2::{Format, Mpv};

use crate::app::frame::Margins;
use crate::app::{Command, USUAL_SUBTITLE_POSITION};
use crate::diag::{PlaybackStats, Report};
use crate::platform;
use crate::segments::{self, Chapter};
use crate::tracks::{self, Rule, TrackProps, TracksPlaying};

const DEFAULT_HWDEC: &str = "auto-safe";
const VIDEO_OUTPUT: &str = "libmpv";
const KEEP_OPEN: &str = "yes";
/// The variable with which only the Layer B harness asks for mpv's null audio output, which
/// takes the audio at the speed it plays (`specs/007-watch-progress.md`, Layer B playback).
const TEST_NULL_AUDIO_VARIABLE: &str = "SHURIKEN_TEST_NULL_AUDIO";
/// The variable with which only tests give the start check one more mpv option, as
/// `<name>=<value>`, to force a start mpv refuses (`specs/009-flatpak-package.md`, Decisions).
const TEST_MPV_OPTION_VARIABLE: &str = "SHURIKEN_TEST_MPV_OPTION";
const NULL_AUDIO_OUTPUT: &str = "null";
/// The report's `ao` value when mpv picks its own audio output.
const AUTO_AUDIO_OUTPUT: &str = "auto";

/// The `reply_userdata` of the `on_preloaded` hook's events.
const PRELOADED_HOOK: u64 = 1;
const PRELOADED_HOOK_NAME: &CStr = c"on_preloaded";

/// The reason of a process exit while mpv starts, when mpv logged no fatal message.
const EXIT_WITHOUT_MESSAGE: &str = "mpv ended the process";

// rules/rust.md, RULE-006 waived: `atexit` passes its handler nothing, so the starting mpv and
// the report are process-wide (`specs/009-flatpak-package.md`, Decisions).
/// The mpv whose `mpv_initialize` is running under the exit guard; null without one.
static STARTING: AtomicPtr<libmpv2_sys::mpv_handle> = AtomicPtr::new(std::ptr::null_mut());
/// The report of the exit guard; its lock also keeps `STARTING` from changing under the handler.
static START_REPORT: Mutex<Option<Report>> = Mutex::new(None);
static REGISTER_EXIT_GUARD: Once = Once::new();

/// Whether this thread runs a guarded start. glibc's `exit` runs the destructors of the exiting
/// thread's locals before any `atexit` handler, so this one reports the exit before the handlers
/// that libraries register while mpv starts, such as OpenSSL's on mpv's `curl` thread, free what
/// mpv's threads still use. The `atexit` handler catches an exit from any other thread.
#[derive(Debug)]
struct GuardedThread(Cell<bool>);

impl Drop for GuardedThread {
    fn drop(&mut self) {
        if self.0.get() {
            report_exit_while_starting();
        }
    }
}

thread_local! {
    static GUARDED_THREAD: GuardedThread = const { GuardedThread(Cell::new(false)) };
}

// SAFETY: both declarations match their C library signatures, in atexit(3) and _exit(2).
unsafe extern "C" {
    fn atexit(function: extern "C" fn()) -> c_int;
    fn _exit(status: c_int) -> !;
}

/// The observed mpv properties; each one's index is its observation id.
const PROPERTIES: [(&str, Format); 19] = [
    ("video-format", Format::String),
    ("video-params/w", Format::Int64),
    ("video-params/h", Format::Int64),
    ("video-params/pixelformat", Format::String),
    ("hwdec-current", Format::String),
    ("container-fps", Format::Double),
    ("eof-reached", Format::Flag),
    ("frame-drop-count", Format::Int64),
    ("decoder-frame-drop-count", Format::Int64),
    ("mistimed-frame-count", Format::Int64),
    ("vo-delayed-frame-count", Format::Int64),
    ("time-pos", Format::Double),
    ("duration", Format::Double),
    ("osd-dimensions/w", Format::Int64),
    ("osd-dimensions/h", Format::Int64),
    ("osd-dimensions/mt", Format::Int64),
    ("osd-dimensions/mb", Format::Int64),
    ("osd-dimensions/ml", Format::Int64),
    ("osd-dimensions/mr", Format::Int64),
];

/// Why mpv could not be created or could not take a command.
#[derive(Debug, thiserror::Error)]
pub enum PlayerError {
    #[error("mpv log path is not valid UTF-8: {0}")]
    LogPath(String),
    #[error("mpv could not start: {0}")]
    Create(String),
    #[error("mpv rejected `{command}`: {reason}")]
    Command { command: String, reason: String },
}

/// What happened in mpv that the rest of the app must act on.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    /// The file played to its end.
    Ended,
    /// The file failed to load or play, with the reason.
    Failed(String),
    /// mpv rejected a command, or a track job could not run, with its reason; playback continues.
    CommandFailed(String),
    /// The file shows its first frame.
    Started,
    /// The tracks the loaded file plays, and the rule that chose them.
    Tracks(TracksPlaying),
    /// The loaded file's chapters, in the order mpv lists them.
    Chapters(Vec<Chapter>),
    /// The file's `time-pos` in seconds; `None` while mpv has none.
    Position(Option<f64>),
    /// The file's `duration` in seconds; `None` while mpv does not know it.
    Duration(Option<f64>),
    /// Where mpv draws the picture; `None` until it reports all six values and a size above 0.
    Picture(Option<Margins>),
}

/// The process's single mpv instance (`rules/platform.md`, RULE-007).
pub struct Player {
    mpv: &'static Mpv,
    hwdec: String,
    null_audio: bool,
    playback: Playback,
    track_jobs: Sender<TrackJob>,
    track_replies: Receiver<TrackReply>,
    /// Counts each queued `Command::Play` and `Command::Stop`, to drop older `Describe` replies.
    load: u64,
}

/// Work for the `tracks` thread, which may wait for the mpv core (`rules/platform.md`, RULE-001).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TrackJob {
    /// Choose the tracks of the opened file, then continue the `on_preloaded` hook with this id.
    Choose(u64),
    /// Describe the tracks the loaded file plays, under the rule of the last `Choose`, and read its
    /// chapters, or find the video track mpv does not play, for the `Player::load` number the job
    /// was sent under.
    Describe(u64),
}

/// What the `tracks` thread hands back to the UI thread.
#[derive(Debug, Clone, PartialEq)]
enum TrackReply {
    /// mpv rejected a track selection, with the `PlayerError::Command` text.
    Rejected(String),
    /// The tracks the loaded file plays, with the load number of its `Describe`.
    Playing(u64, TracksPlaying),
    /// The chapters of the loaded file, with the load number of its `Describe`.
    Chapters(u64, Vec<Chapter>),
    /// The loaded file has a video track that mpv does not play, with the load number of its
    /// `Describe` and the track's codec.
    NoVideo(u64, String),
}

impl TrackReply {
    /// The load number of the `Describe` the reply answers, `None` for a reply to a `Choose`.
    fn load(&self) -> Option<u64> {
        match self {
            TrackReply::Rejected(_) => None,
            TrackReply::Playing(load, _)
            | TrackReply::Chapters(load, _)
            | TrackReply::NoVideo(load, _) => Some(*load),
        }
    }
}

impl From<TrackReply> for PlayerEvent {
    fn from(reply: TrackReply) -> Self {
        match reply {
            TrackReply::Rejected(reason) => PlayerEvent::CommandFailed(reason),
            TrackReply::Playing(_, playing) => PlayerEvent::Tracks(playing),
            TrackReply::Chapters(_, chapters) => PlayerEvent::Chapters(chapters),
            TrackReply::NoVideo(_, codec) => {
                PlayerEvent::Failed(format!("the {codec} video cannot play"))
            }
        }
    }
}

/// The mpv calls of a `TrackJob`, each of which waits for the mpv core.
trait TrackMpv: TrackProps {
    /// Sets property `name` to `value`, or gives mpv's reason for rejecting it.
    fn set(&self, name: &str, value: &str) -> Result<(), String>;

    /// Continues the hook with `id`, or gives mpv's reason for rejecting it.
    fn continue_hook(&self, id: u64) -> Result<(), String>;
}

/// Calls mpv synchronously for the track jobs, so only the `tracks` thread uses it.
struct MpvTrackProps(&'static Mpv);

impl TrackProps for MpvTrackProps {
    fn text(&self, name: &str) -> Option<String> {
        self.0.get_property(name).ok()
    }

    fn int(&self, name: &str) -> Option<i64> {
        self.0.get_property(name).ok()
    }

    fn float(&self, name: &str) -> Option<f64> {
        self.0.get_property(name).ok()
    }

    fn flag(&self, name: &str) -> Option<bool> {
        let name = CString::new(name).ok()?;
        let mut value: c_int = 0;
        // SAFETY: the handle lives for the whole process, the name is NUL-terminated, and for
        // `MPV_FORMAT_FLAG` mpv writes exactly one `int` to `value`.
        let result = unsafe {
            libmpv2_sys::mpv_get_property(
                self.0.ctx.as_ptr(),
                name.as_ptr(),
                libmpv2_sys::mpv_format_MPV_FORMAT_FLAG,
                (&raw mut value).cast(),
            )
        };
        (result >= 0).then_some(value != 0)
    }
}

impl TrackMpv for MpvTrackProps {
    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        self.0
            .set_property(name, value)
            .map_err(|error| describe(&error))
    }

    fn continue_hook(&self, id: u64) -> Result<(), String> {
        // SAFETY: the handle lives for the whole process and registered the hook, and each
        // `Choose` carries the id of one `on_preloaded` event, continued only here.
        let result = unsafe { libmpv2_sys::mpv_hook_continue(self.0.ctx.as_ptr(), id) };
        if result < 0 {
            return Err(mpv_error_text(result));
        }
        Ok(())
    }
}

/// What the player has learnt from mpv's events.
#[derive(Debug, Default)]
struct Playback {
    stats: PlaybackStats,
    picture: PictureValues,
    awaiting_start: bool,
}

/// The six `osd-dimensions` values, each `None` until mpv reports it and again while it has none.
#[derive(Debug, Default)]
struct PictureValues {
    width: Option<i64>,
    height: Option<i64>,
    top: Option<i64>,
    bottom: Option<i64>,
    left: Option<i64>,
    right: Option<i64>,
}

impl PictureValues {
    fn value_mut(&mut self, name: &str) -> Option<&mut Option<i64>> {
        match name {
            "osd-dimensions/w" => Some(&mut self.width),
            "osd-dimensions/h" => Some(&mut self.height),
            "osd-dimensions/mt" => Some(&mut self.top),
            "osd-dimensions/mb" => Some(&mut self.bottom),
            "osd-dimensions/ml" => Some(&mut self.left),
            "osd-dimensions/mr" => Some(&mut self.right),
            _ => None,
        }
    }

    fn margins(&self) -> Option<Margins> {
        let margins = Margins {
            width: self.width?,
            height: self.height?,
            top: self.top?,
            bottom: self.bottom?,
            left: self.left?,
            right: self.right?,
        };
        (margins.width > 0 && margins.height > 0).then_some(margins)
    }
}

impl Player {
    /// Creates mpv with `vo=libmpv`, `keep-open=yes`, the `hwdec` from `SHURIKEN_HWDEC` and
    /// `ao=null` when `SHURIKEN_TEST_NULL_AUDIO` is set, observing the playback properties and
    /// choosing each file's tracks at `on_preloaded`. First runs the start check with those
    /// options and the option of `TEST_MPV_OPTION_VARIABLE`, under the exit guard, which writes
    /// a process exit while that mpv starts to `report`.
    ///
    /// # Errors
    ///
    /// Returns `PlayerError::LogPath` for a log path that is not UTF-8, and
    /// `PlayerError::Create` when the start check fails, mpv rejects an option, fails to
    /// initialise, cannot observe a property or add the hook, or the `tracks` thread cannot start.
    pub fn new(log_file: Option<&Path>, report: &Report) -> Result<Self, PlayerError> {
        let hwdec = hwdec_option(std::env::var("SHURIKEN_HWDEC").ok().as_deref());
        let null_audio = platform::is_set(std::env::var_os(TEST_NULL_AUDIO_VARIABLE).as_deref());
        let test_value = std::env::var(TEST_MPV_OPTION_VARIABLE).ok();
        let mut options = start_options(&hwdec, null_audio);
        options.extend(test_option(test_value.as_deref()));
        check_start(&options, report)?;
        Self::create(log_file, hwdec, null_audio)
    }

    fn create(
        log_file: Option<&Path>,
        hwdec: String,
        null_audio: bool,
    ) -> Result<Self, PlayerError> {
        let log_file = log_file
            .map(|path| {
                path.to_str()
                    .ok_or_else(|| PlayerError::LogPath(path.display().to_string()))
            })
            .transpose()?;
        let options = start_options(&hwdec, null_audio);
        let mpv = Mpv::with_initializer(|init| {
            for (name, value) in &options {
                init.set_option(name, *value)?;
            }
            if let Some(log_file) = log_file {
                init.set_option("log-file", log_file)?;
            }
            Ok(())
        })
        .map_err(|error| PlayerError::Create(describe(&error)))?;
        for (id, (name, format)) in (0u64..).zip(PROPERTIES) {
            mpv.observe_property(name, format, id)
                .map_err(|error| PlayerError::Create(describe(&error)))?;
        }
        // SAFETY: the handle is valid until `mpv` is dropped, and the name is a NUL-terminated
        // string that mpv copies before it returns.
        let result = unsafe {
            libmpv2_sys::mpv_hook_add(
                mpv.ctx.as_ptr(),
                PRELOADED_HOOK,
                PRELOADED_HOOK_NAME.as_ptr(),
                0,
            )
        };
        if result < 0 {
            return Err(PlayerError::Create(mpv_error_text(result)));
        }
        // rules/rust.md, RULE-104: mpv lives for the whole process, and the render context borrows it.
        let mpv: &'static Mpv = Box::leak(Box::new(mpv));
        let (track_jobs, track_replies) = match spawn_tracks_thread(MpvTrackProps(mpv)) {
            Ok(channels) => channels,
            Err(error) => {
                // SAFETY: the `tracks` thread did not start and no `Player` exists, so no other
                // code calls mpv; the leaked `Mpv` is never dropped, so the handle is not freed twice.
                unsafe { libmpv2_sys::mpv_terminate_destroy(mpv.ctx.as_ptr()) };
                return Err(error);
            }
        };
        Ok(Self {
            mpv,
            hwdec,
            null_audio,
            playback: Playback::default(),
            track_jobs,
            track_replies,
            load: 0,
        })
    }

    /// Stops mpv and waits for its threads, for an exit before any render context exists.
    pub fn shutdown(self) {
        // SAFETY: `self` is consumed, so no command can follow; without a render context no other
        // code calls mpv, and the `tracks` thread has no job before the first `poll`; the leaked
        // `Mpv` is never dropped, so the handle is not freed twice.
        unsafe { libmpv2_sys::mpv_terminate_destroy(self.mpv_handle()) };
    }

    /// The `hwdec` value mpv was configured with.
    #[must_use]
    pub fn hwdec(&self) -> &str {
        &self.hwdec
    }

    /// The `vo`, `hwdec`, `keep_open` and `ao` fields of the report's `player:` line, as mpv was
    /// configured: `ao` is `null` with mpv's null audio output (`SHURIKEN_TEST_NULL_AUDIO`), else
    /// `auto`.
    #[must_use]
    pub fn report_fields(&self) -> [(&'static str, &str); 4] {
        let audio_output = if self.null_audio {
            NULL_AUDIO_OUTPUT
        } else {
            AUTO_AUDIO_OUTPUT
        };
        [
            ("vo", VIDEO_OUTPUT),
            ("hwdec", self.hwdec()),
            ("keep_open", KEEP_OPEN),
            ("ao", audio_output),
        ]
    }

    /// The raw handle, for creating the render context in `video`.
    #[must_use]
    pub fn mpv_handle(&self) -> *mut libmpv2_sys::mpv_handle {
        self.mpv.ctx.as_ptr()
    }

    /// The playback values mpv has reported so far.
    #[must_use]
    pub fn stats(&self) -> &PlaybackStats {
        &self.playback.stats
    }

    /// Queues the mpv commands for `command` without waiting for mpv (`rules/platform.md`, RULE-001).
    /// After a queued `Command::Play`, the next playback restart is reported as `PlayerEvent::Started`.
    /// A queued `Command::Play` or `Command::Stop` makes `poll` drop the tracks and chapters
    /// described before it.
    ///
    /// # Errors
    ///
    /// Returns `PlayerError::Command` when an argument holds a NUL byte or mpv cannot
    /// parse or queue a command. The commands after it are not sent.
    pub fn apply(&mut self, command: &Command) -> Result<(), PlayerError> {
        mpv_commands(command)
            .iter()
            .try_for_each(|args| self.send_async(args))?;
        if matches!(command, Command::Play(..)) {
            self.playback.awaiting_start = true;
        }
        if matches!(command, Command::Play(..) | Command::Stop) {
            self.load += 1;
        }
        Ok(())
    }

    /// Takes every event mpv has queued, without waiting for more (`rules/platform.md`, RULE-008),
    /// hands track work to the `tracks` thread and takes its replies.
    /// The replies to a `Describe` sent before the last `Command::Play` or `Command::Stop` are
    /// dropped.
    /// Each `PlayerEvent::Started` comes after the `PlayerEvent::Position` and
    /// `PlayerEvent::Duration` that follow it up to the next `PlayerEvent::Failed` or
    /// `PlayerEvent::Tracks`, and each `PlayerEvent::Ended` after all other events: mpv reports a
    /// file's first frame before the position and duration it shows, and may report its end before
    /// the position and duration it ends at.
    #[must_use]
    pub fn poll(&mut self) -> Vec<PlayerEvent> {
        let mpv = self.mpv;
        let mut events = Vec::new();
        while let Some(event) = mpv.wait_event(0.0) {
            events.extend(self.on_mpv_event(event));
        }
        events.extend(
            self.track_replies
                .try_iter()
                .filter(|reply| reply.load().is_none_or(|load| load == self.load))
                .map(PlayerEvent::from),
        );
        started_after_its_times_and_ended_last(&mut events);
        events
    }

    fn on_mpv_event(&mut self, event: libmpv2::Result<Event<'_>>) -> Vec<PlayerEvent> {
        let mut events = Vec::new();
        if let Some(job) = event
            .as_ref()
            .ok()
            .and_then(|event| track_job(event, self.load))
        {
            events.extend(self.send_track_job(job));
        }
        events.extend(self.playback.on_event(event));
        events
    }

    fn send_track_job(&self, job: TrackJob) -> Option<PlayerEvent> {
        let stopped = "the tracks thread has stopped";
        self.track_jobs.send(job).err().map(|_| match job {
            TrackJob::Choose(_) => PlayerEvent::Failed(format!("{stopped}; the file cannot start")),
            TrackJob::Describe(_) => PlayerEvent::CommandFailed(stopped.to_owned()),
        })
    }

    fn send_async(&self, args: &[OsString]) -> Result<(), PlayerError> {
        let rejected = |reason: String| PlayerError::Command {
            command: args
                .iter()
                .map(|arg| arg.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" "),
            reason,
        };
        let args = args
            .iter()
            .map(|arg| CString::new(arg.as_bytes()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| rejected("an argument contains a NUL byte".to_owned()))?;
        let mut pointers: Vec<*const c_char> = args.iter().map(|arg| arg.as_ptr()).collect();
        pointers.push(std::ptr::null());
        // SAFETY: the handle lives for the whole process, and `pointers` is a NULL-terminated
        // array of C strings owned by `args`, which mpv parses and copies before it returns.
        let result =
            unsafe { libmpv2_sys::mpv_command_async(self.mpv_handle(), 0, pointers.as_mut_ptr()) };
        if result < 0 {
            return Err(rejected(mpv_error_text(result)));
        }
        Ok(())
    }
}

/// The mpv options of the player and of its start check: `vo`, `keep-open`, `hwdec`, and `ao`
/// only for mpv's null audio output.
fn start_options(hwdec: &str, null_audio: bool) -> Vec<(&'static str, &str)> {
    let mut options = vec![
        ("vo", VIDEO_OUTPUT),
        ("keep-open", KEEP_OPEN),
        ("hwdec", hwdec),
    ];
    if null_audio {
        options.push(("ao", NULL_AUDIO_OUTPUT));
    }
    options
}

/// The `<name>=<value>` option of `TEST_MPV_OPTION_VARIABLE`, split at its first `=`; `None`
/// for no value, an empty value or a value without `=`.
fn test_option(value: Option<&str>) -> Option<(&str, &str)> {
    value
        .filter(|value| !value.is_empty())
        .and_then(|value| value.split_once('='))
}

/// Starts and stops a throwaway mpv with `options`, so that a start mpv refuses gives mpv's fatal
/// messages (`specs/009-flatpak-package.md`, FR-12). A process exit while that mpv starts is
/// written to `report` as a player error and ends the process with status 1.
///
/// # Errors
///
/// Returns `PlayerError::Create` when mpv cannot be created, rejects an option or refuses to
/// start, with the fatal messages it logged joined by `; `, or else its error text.
fn check_start(options: &[(&str, &str)], report: &Report) -> Result<(), PlayerError> {
    check_start_with(options, report, |probe| {
        // SAFETY: `check_start_with` passes a valid handle that is not initialised yet.
        unsafe { libmpv2_sys::mpv_initialize(probe) }
    })
}

/// `check_start` with `initialize` as the step that starts the throwaway mpv, the only step
/// under the exit guard. It gets a valid handle that is not initialised yet and gives mpv's
/// result code.
fn check_start_with(
    options: &[(&str, &str)],
    report: &Report,
    initialize: impl FnOnce(*mut libmpv2_sys::mpv_handle) -> c_int,
) -> Result<(), PlayerError> {
    let probe = create_probe(options)?;
    // SAFETY: `create_probe` gave a valid handle, and `end_guard` runs before it is freed.
    unsafe { guard_start(probe, report) };
    let result = initialize(probe);
    end_guard();
    let messages = fatal_messages(probe);
    // SAFETY: the handle is valid, and nothing uses it after this call frees it.
    unsafe { libmpv2_sys::mpv_terminate_destroy(probe) };
    if result >= 0 {
        return Ok(());
    }
    Err(refused_start(messages, || mpv_error_text(result)))
}

/// The error of a start mpv refused: its fatal messages joined by `; `, or `without_message`.
#[expect(
    clippy::needless_pass_by_value,
    reason = "debt: take `messages` as `&[String]`"
)]
fn refused_start(messages: Vec<String>, without_message: impl FnOnce() -> String) -> PlayerError {
    if messages.is_empty() {
        PlayerError::Create(without_message())
    } else {
        PlayerError::Create(messages.join("; "))
    }
}

/// Turns on the exit guard for `probe` on this thread, registering `report_exit_while_starting`
/// with `atexit` on the first call.
///
/// # Safety
///
/// `probe` is a valid handle asking for its fatal log messages, and `end_guard` runs before it
/// is freed.
unsafe fn guard_start(probe: *mut libmpv2_sys::mpv_handle, report: &Report) {
    REGISTER_EXIT_GUARD.call_once(|| {
        // SAFETY: the handler is an `extern "C"` function that lives for the whole process.
        if unsafe { atexit(report_exit_while_starting) } != 0 {
            report.error("player: the exit guard could not be registered");
        }
    });
    let mut guarded_report = START_REPORT.lock().unwrap_or_else(PoisonError::into_inner);
    *guarded_report = Some(report.clone());
    STARTING.store(probe, Ordering::SeqCst);
    GUARDED_THREAD.with(|guarded| guarded.0.set(true));
}

/// Turns off the exit guard, waiting for a handler that is reporting an exit.
fn end_guard() {
    GUARDED_THREAD.with(|guarded| guarded.0.set(false));
    let mut guarded_report = START_REPORT.lock().unwrap_or_else(PoisonError::into_inner);
    STARTING.store(std::ptr::null_mut(), Ordering::SeqCst);
    *guarded_report = None;
}

/// The exit handler of `GuardedThread` and `atexit`: during a guarded start, reports `player:`
/// with mpv's fatal messages, or `EXIT_WITHOUT_MESSAGE`, waits for the report and ends the
/// process with status 1. Only its call from `GuardedThread` runs before every `atexit` handler;
/// from `atexit`, the handlers registered after it have already run. It must never panic, as it
/// runs inside `exit`.
extern "C" fn report_exit_while_starting() {
    if STARTING.load(Ordering::SeqCst).is_null() {
        return;
    }
    let guarded_report = START_REPORT.lock().unwrap_or_else(PoisonError::into_inner);
    let probe = STARTING.load(Ordering::SeqCst);
    if probe.is_null() {
        return;
    }
    let error = refused_start(fatal_messages(probe), || EXIT_WITHOUT_MESSAGE.to_owned());
    if let Some(report) = guarded_report.as_ref() {
        report.error(&format!("player: {error}"));
        report.flush();
    }
    // SAFETY: `_exit` ends the process at once; the held lock and the probe are never used again.
    unsafe { _exit(1) }
}

/// A new mpv, not initialised, with `options` set and asking for its fatal log messages.
/// The caller frees it with `mpv_terminate_destroy`.
fn create_probe(options: &[(&str, &str)]) -> Result<*mut libmpv2_sys::mpv_handle, PlayerError> {
    // SAFETY: `mpv_create` takes no arguments and gives a new handle or null.
    let probe = unsafe { libmpv2_sys::mpv_create() };
    if probe.is_null() {
        return Err(PlayerError::Create("mpv_create gave no handle".to_owned()));
    }
    let configured = configure_probe(probe, options);
    if configured.is_err() {
        // SAFETY: the handle is valid, and nothing uses it after this call frees it.
        unsafe { libmpv2_sys::mpv_terminate_destroy(probe) };
    }
    configured.map(|()| probe)
}

fn configure_probe(
    probe: *mut libmpv2_sys::mpv_handle,
    options: &[(&str, &str)],
) -> Result<(), PlayerError> {
    for (name, value) in options {
        let rejected =
            |reason: &str| PlayerError::Create(format!("option {name}={value}: {reason}"));
        let (Ok(c_name), Ok(c_value)) = (CString::new(*name), CString::new(*value)) else {
            return Err(rejected("it contains a NUL byte"));
        };
        // SAFETY: the handle is valid and not initialised, and mpv copies both NUL-terminated
        // strings before it returns.
        let result =
            unsafe { libmpv2_sys::mpv_set_option_string(probe, c_name.as_ptr(), c_value.as_ptr()) };
        if result < 0 {
            return Err(rejected(&mpv_error_text(result)));
        }
    }
    // SAFETY: the handle is valid, and mpv copies the NUL-terminated level before it returns.
    let result = unsafe { libmpv2_sys::mpv_request_log_messages(probe, c"fatal".as_ptr()) };
    if result < 0 {
        return Err(PlayerError::Create(mpv_error_text(result)));
    }
    Ok(())
}

/// The trimmed text of each fatal message `probe` has queued, taken without waiting for more.
fn fatal_messages(probe: *mut libmpv2_sys::mpv_handle) -> Vec<String> {
    // Bound to a name so `rg "wait_event\([^0]"` finds only waits with a timeout.
    let wait_up_to = libmpv2_sys::mpv_wait_event;
    let mut messages = Vec::new();
    loop {
        // SAFETY: the handle is valid and only this thread waits on it; mpv keeps the event and
        // its data valid until the next wait, and both are read before it.
        let event = unsafe { &*wait_up_to(probe, 0.0) };
        match event.event_id {
            libmpv2_sys::mpv_event_id_MPV_EVENT_NONE
            | libmpv2_sys::mpv_event_id_MPV_EVENT_SHUTDOWN => return messages,
            libmpv2_sys::mpv_event_id_MPV_EVENT_LOG_MESSAGE if !event.data.is_null() => {
                // SAFETY: the data of an `MPV_EVENT_LOG_MESSAGE` event is an
                // `mpv_event_log_message` whose `text` is a NUL-terminated string.
                let text = unsafe {
                    let message = &*event.data.cast::<libmpv2_sys::mpv_event_log_message>();
                    CStr::from_ptr(message.text)
                };
                messages.push(text.to_string_lossy().trim().to_owned());
            }
            _ => {}
        }
    }
}

/// Starts the `tracks` thread, which runs each `TrackJob` until the `Player` drops its sender.
fn spawn_tracks_thread(
    mpv: impl TrackMpv + Send + 'static,
) -> Result<(Sender<TrackJob>, Receiver<TrackReply>), PlayerError> {
    let (job_sender, jobs) = mpsc::channel();
    let (replies, reply_receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("tracks".to_owned())
        .spawn(move || {
            let mut rule = Rule::Defaults;
            for job in jobs {
                for reply in run_track_job(&mpv, &mut rule, job) {
                    if replies.send(reply).is_err() {
                        return;
                    }
                }
            }
        })
        .map_err(|error| PlayerError::Create(format!("tracks thread: {error}")))?;
    Ok((job_sender, reply_receiver))
}

/// Runs `job` with calls that wait for the mpv core, so only the `tracks` thread calls it.
/// `rule` keeps the rule of the last `Choose` for the next `Describe`.
fn run_track_job(mpv: &impl TrackMpv, rule: &mut Rule, job: TrackJob) -> Vec<TrackReply> {
    match job {
        TrackJob::Choose(hook_id) => {
            let choice = tracks::choose(&tracks::read_track_list(mpv));
            *rule = Rule::from(choice);
            let mut replies = set_properties(mpv, &tracks::selection(&choice));
            if let Err(reason) = mpv.continue_hook(hook_id) {
                replies.push(rejected("continue on_preloaded", reason));
            }
            replies
        }
        TrackJob::Describe(load) => match tracks::lost_video(mpv) {
            Some(codec) => vec![TrackReply::NoVideo(load, codec)],
            None => vec![
                TrackReply::Playing(load, tracks::read_playing(mpv, *rule)),
                TrackReply::Chapters(load, segments::read_chapter_list(mpv)),
            ],
        },
    }
}

/// Sets each property, giving a `TrackReply::Rejected` for each one mpv rejects.
fn set_properties(mpv: &impl TrackMpv, pairs: &[(&str, String)]) -> Vec<TrackReply> {
    pairs
        .iter()
        .filter_map(|(name, value)| {
            let reason = mpv.set(name, value).err()?;
            Some(rejected(&format!("set {name} {value}"), reason))
        })
        .collect()
}

fn rejected(command: &str, reason: String) -> TrackReply {
    let error = PlayerError::Command {
        command: command.to_owned(),
        reason,
    };
    TrackReply::Rejected(error.to_string())
}

/// The track work an mpv event asks for: `Choose` for the `on_preloaded` hook, `Describe` under
/// `load` for `file-loaded`.
fn track_job(event: &Event<'_>, load: u64) -> Option<TrackJob> {
    let raw = match event {
        Event::FileLoaded => return Some(TrackJob::Describe(load)),
        Event::Deprecated(raw) => raw,
        _ => return None,
    };
    if raw.event_id != libmpv2_sys::mpv_event_id_MPV_EVENT_HOOK
        || raw.reply_userdata != PRELOADED_HOOK
        || raw.data.is_null()
    {
        return None;
    }
    // SAFETY: the data of an `MPV_EVENT_HOOK` event is an `mpv_event_hook`, which mpv keeps
    // valid until the next wait for an event.
    let hook = unsafe { &*raw.data.cast::<libmpv2_sys::mpv_event_hook>() };
    Some(TrackJob::Choose(hook.id))
}

impl Playback {
    fn on_event(&mut self, event: libmpv2::Result<Event<'_>>) -> Option<PlayerEvent> {
        match event {
            Ok(Event::PropertyChange { name, change, .. }) => match self.picture.value_mut(name) {
                Some(value) => {
                    *value = integer(change);
                    Some(PlayerEvent::Picture(self.picture.margins()))
                }
                None => apply_property(&mut self.stats, name, change),
            },
            Ok(Event::PlaybackRestart) if self.awaiting_start => {
                self.awaiting_start = false;
                Some(PlayerEvent::Started)
            }
            Err(libmpv2::Error::Raw(code)) => Some(error_event(code, mpv_error_text(code))),
            Ok(_) | Err(_) => None,
        }
    }
}

/// Moves each `PlayerEvent::Started` behind the last `PlayerEvent::Position` or
/// `PlayerEvent::Duration` after it that no `PlayerEvent::Failed` or `PlayerEvent::Tracks` comes
/// between, then each `PlayerEvent::Ended` behind the other events; the rest keep their order.
fn started_after_its_times_and_ended_last(events: &mut [PlayerEvent]) {
    let is_time =
        |event: &PlayerEvent| matches!(event, PlayerEvent::Position(_) | PlayerEvent::Duration(_));
    for run in
        events.split_mut(|event| matches!(event, PlayerEvent::Failed(_) | PlayerEvent::Tracks(_)))
    {
        if let Some(last_time) = run.iter().rposition(is_time) {
            run[..=last_time].sort_by_key(|event| *event == PlayerEvent::Started);
        }
    }
    events.sort_by_key(|event| *event == PlayerEvent::Ended);
}

/// mpv reports a rejected command as `MPV_ERROR_COMMAND`, and a file it cannot play with any other code.
fn error_event(code: c_int, text: String) -> PlayerEvent {
    if code == libmpv2_sys::mpv_error_MPV_ERROR_COMMAND {
        PlayerEvent::CommandFailed(text)
    } else {
        PlayerEvent::Failed(text)
    }
}

fn mpv_commands(command: &Command) -> Vec<Vec<OsString>> {
    let args = |parts: &[&OsStr]| parts.iter().map(|part| part.to_os_string()).collect();
    let pause = |paused: bool| {
        args(&[
            "set".as_ref(),
            "pause".as_ref(),
            if paused { "yes" } else { "no" }.as_ref(),
        ])
    };
    let sub_pos = |position: u32| {
        args(&[
            "set".as_ref(),
            "sub-pos".as_ref(),
            position.to_string().as_ref(),
        ])
    };
    let loadfile = |path: &Path, start: Option<u32>| {
        let mut loadfile: Vec<OsString> =
            args(&["loadfile".as_ref(), path.as_os_str(), "replace".as_ref()]);
        if let Some(seconds) = start {
            // The unused index -1 comes before the options, which mpv resets when the file ends.
            loadfile.push("-1".into());
            loadfile.push(format!("start={seconds}").into());
        }
        loadfile
    };
    match command {
        Command::Play(path, start) => vec![
            sub_pos(USUAL_SUBTITLE_POSITION),
            pause(false),
            loadfile(path, *start),
        ],
        Command::Pause(paused) => vec![pause(*paused)],
        Command::Seek(seconds) => vec![args(&[
            "seek".as_ref(),
            seconds.to_string().as_ref(),
            "relative".as_ref(),
        ])],
        Command::SeekTo(position) => vec![args(&[
            "seek".as_ref(),
            format!("{:.3}", position.as_secs_f64()).as_ref(),
            "absolute".as_ref(),
        ])],
        Command::Stop => vec![args(&["stop".as_ref()])],
        Command::SubtitlePosition(position) => vec![sub_pos(*position)],
        Command::Volume(level) => vec![args(&[
            "set".as_ref(),
            "volume".as_ref(),
            level.to_string().as_ref(),
        ])],
        Command::Snapshot
        | Command::SaveProgress
        | Command::ProgressStopped(_)
        | Command::ProgressMarked(_)
        | Command::SegmentsFound(_)
        | Command::Hint(_)
        | Command::HintEdge
        | Command::Quit => Vec::new(),
    }
}

fn apply_property(
    stats: &mut PlaybackStats,
    name: &str,
    data: PropertyData<'_>,
) -> Option<PlayerEvent> {
    match name {
        "video-format" => stats.codec = text(data),
        "video-params/w" => stats.width = integer(data),
        "video-params/h" => stats.height = integer(data),
        "video-params/pixelformat" => stats.pixfmt = text(data),
        "hwdec-current" => stats.hwdec = text(data),
        "container-fps" => stats.fps = float(data),
        "eof-reached" => {
            return matches!(data, PropertyData::Flag(true)).then_some(PlayerEvent::Ended);
        }
        "frame-drop-count" => stats.dropped_vo = integer(data),
        "decoder-frame-drop-count" => stats.dropped_decoder = integer(data),
        "mistimed-frame-count" => stats.mistimed = integer(data),
        "vo-delayed-frame-count" => stats.delayed = integer(data),
        "time-pos" => return Some(PlayerEvent::Position(float(data))),
        "duration" => return Some(PlayerEvent::Duration(float(data))),
        _ => {}
    }
    None
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "debt: take `data` as `&PropertyData<'_>`"
)]
fn text(data: PropertyData<'_>) -> Option<String> {
    match data {
        PropertyData::Str(value) | PropertyData::OsdStr(value) => Some(value.to_owned()),
        _ => None,
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "debt: take `data` as `&PropertyData<'_>`"
)]
fn integer(data: PropertyData<'_>) -> Option<i64> {
    match data {
        PropertyData::Int64(value) => Some(value),
        _ => None,
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "debt: take `data` as `&PropertyData<'_>`"
)]
fn float(data: PropertyData<'_>) -> Option<f64> {
    match data {
        PropertyData::Double(value) => Some(value),
        _ => None,
    }
}

fn hwdec_option(shuriken_hwdec: Option<&str>) -> String {
    shuriken_hwdec
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_HWDEC)
        .to_owned()
}

fn describe(error: &libmpv2::Error) -> String {
    match error {
        libmpv2::Error::Raw(code) => mpv_error_text(*code),
        other => other.to_string(),
    }
}

/// The text mpv gives for an error code.
#[must_use]
pub fn mpv_error_text(code: c_int) -> String {
    // SAFETY: mpv_error_string returns a pointer to a static NUL-terminated string for any code.
    let text = unsafe { CStr::from_ptr(libmpv2_sys::mpv_error_string(code)) };
    text.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{HintAction, HintKind, HintLine};
    use crate::progress::{Mark, Stopped};
    use crate::segments::{EndSource, Summary};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::time::Duration;

    #[test]
    fn hwdec_option_defaults_to_auto_safe() {
        assert_eq!(hwdec_option(None), "auto-safe");
    }

    #[test]
    fn hwdec_option_takes_the_shuriken_hwdec_value() {
        assert_eq!(hwdec_option(Some("vaapi-copy")), "vaapi-copy");
    }

    #[test]
    fn empty_shuriken_hwdec_counts_as_unset() {
        assert_eq!(hwdec_option(Some("")), "auto-safe");
    }

    #[test]
    fn mpv_error_text_names_the_error() {
        assert_eq!(
            mpv_error_text(libmpv2_sys::mpv_error_MPV_ERROR_COMMAND),
            "error running command"
        );
    }

    fn test_report() -> (tempfile::TempDir, Report) {
        let folder = tempfile::tempdir().unwrap();
        let report = Report::create(Some(folder.path()));
        (folder, report)
    }

    #[test]
    fn new_writes_the_mpv_log() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("mpv.log");
        let (_report_folder, report) = test_report();
        Player::new(Some(&log), &report).unwrap();
        assert!(log.exists());
    }

    #[test]
    fn non_utf8_log_path_is_rejected() {
        use std::os::unix::ffi::OsStrExt;
        let log = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/\xff.log"));
        let (_report_folder, report) = test_report();
        assert!(matches!(
            Player::new(Some(log), &report),
            Err(PlayerError::LogPath(_))
        ));
    }

    #[test]
    fn a_refused_start_gives_mpvs_fatal_message() {
        let mut options = start_options(DEFAULT_HWDEC, false);
        options.push(("o", "out.nosuchformat"));
        let (_report_folder, report) = test_report();
        let Err(PlayerError::Create(reason)) = check_start(&options, &report) else {
            panic!("the start check passed with an unknown output format");
        };
        assert!(
            reason.contains("format not found"),
            "reason without mpv's fatal message: {reason}"
        );
    }

    /// The variable that names the report folder of `exit_guard_child`; without it the test
    /// does nothing.
    const TEST_EXIT_GUARD_VARIABLE: &str = "SHURIKEN_TEST_EXIT_GUARD";

    /// Stands in for an exit handler a library registers while mpv starts, such as OpenSSL's
    /// on mpv's `curl` thread, which frees what mpv's threads still use.
    extern "C" fn end_with_status_4() {
        // SAFETY: `_exit` ends the process at once.
        unsafe { _exit(4) }
    }

    #[test]
    #[ignore = "child process of a_process_exit_while_mpv_starts_is_reported_with_status_1"]
    fn exit_guard_child() {
        let Some(folder) = std::env::var_os(TEST_EXIT_GUARD_VARIABLE) else {
            return;
        };
        let report = Report::create(Some(Path::new(&folder)));
        let mut options = start_options(DEFAULT_HWDEC, false);
        options.push(("o", "out.nosuchformat"));
        let outcome = check_start_with(&options, &report, |probe| {
            // SAFETY: `check_start_with` passes a valid handle that is not initialised yet.
            unsafe { libmpv2_sys::mpv_initialize(probe) };
            // SAFETY: the handler is an `extern "C"` function that lives for the whole process.
            if unsafe { atexit(end_with_status_4) } != 0 {
                // SAFETY: `_exit` ends the process at once.
                unsafe { _exit(5) }
            }
            std::process::exit(3)
        });
        panic!("the start check returned without starting mpv: {outcome:?}");
    }

    #[test]
    fn a_process_exit_while_mpv_starts_is_reported_with_status_1() {
        let folder = tempfile::tempdir().unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "player::tests::exit_guard_child", "--ignored"])
            .env(TEST_EXIT_GUARD_VARIABLE, folder.path())
            .output()
            .unwrap();
        assert_eq!(
            child.status.code(),
            Some(1),
            "signal: {:?}, stderr: {}",
            std::os::unix::process::ExitStatusExt::signal(&child.status),
            String::from_utf8_lossy(&child.stderr)
        );
        let report = std::fs::read_to_string(folder.path().join("session-report.txt")).unwrap();
        assert!(
            report.contains("player: mpv could not start: format not found"),
            "report without the player error: {report}"
        );
    }

    #[test]
    fn refused_start_joins_the_fatal_messages_else_gives_the_reason_without_one() {
        let joined = refused_start(vec!["a".to_owned(), "b".to_owned()], String::new);
        assert!(matches!(joined, PlayerError::Create(reason) if reason == "a; b"));
        let without = refused_start(Vec::new(), || EXIT_WITHOUT_MESSAGE.to_owned());
        assert!(
            matches!(without, PlayerError::Create(reason) if reason == "mpv ended the process")
        );
    }

    #[test]
    fn the_usual_options_pass_the_start_check() {
        let (_report_folder, report) = test_report();
        check_start(&start_options(DEFAULT_HWDEC, false), &report).unwrap();
    }

    #[test]
    fn test_option_splits_a_pair_at_its_first_equals_sign() {
        assert_eq!(test_option(Some("o=a=b")), Some(("o", "a=b")));
    }

    #[test]
    fn test_option_ignores_an_empty_value() {
        assert_eq!(test_option(Some("")), None);
        assert_eq!(test_option(None), None);
    }

    #[test]
    fn test_option_ignores_a_value_without_an_equals_sign() {
        assert_eq!(test_option(Some("out.nosuchformat")), None);
    }

    #[test]
    fn start_options_add_null_audio_only_when_asked() {
        assert_eq!(
            start_options("vaapi", false),
            vec![("vo", "libmpv"), ("keep-open", "yes"), ("hwdec", "vaapi")]
        );
        assert_eq!(start_options("vaapi", true).last(), Some(&("ao", "null")));
    }

    #[test]
    fn an_option_mpv_does_not_know_fails_the_start_check_with_its_name() {
        let (_report_folder, report) = test_report();
        let Err(PlayerError::Create(reason)) = check_start(&[("no-such-option", "1")], &report)
        else {
            panic!("the start check passed with an unknown option");
        };
        assert!(
            reason.starts_with("option no-such-option=1: "),
            "reason without the option: {reason}"
        );
    }

    fn strings(lists: Vec<Vec<OsString>>) -> Vec<Vec<String>> {
        lists
            .into_iter()
            .map(|list| {
                list.into_iter()
                    .map(|arg| arg.into_string().unwrap())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn play_sends_the_usual_sub_pos_unpause_then_loadfile() {
        let commands = mpv_commands(&Command::Play("/media/a b.mkv".into(), None));
        assert_eq!(
            strings(commands),
            vec![
                vec!["set", "sub-pos", "100"],
                vec!["set", "pause", "no"],
                vec!["loadfile", "/media/a b.mkv", "replace"],
            ]
        );
    }

    #[test]
    fn play_with_a_start_gives_loadfile_the_start_in_seconds() {
        let commands = mpv_commands(&Command::Play("/media/a b.mkv".into(), Some(749)));
        assert_eq!(
            strings(commands),
            vec![
                vec!["set", "sub-pos", "100"],
                vec!["set", "pause", "no"],
                vec!["loadfile", "/media/a b.mkv", "replace", "-1", "start=749"],
            ]
        );
    }

    #[test]
    fn play_keeps_a_non_utf8_path_unchanged() {
        let path = OsStr::from_bytes(b"/media/\xff.mkv");
        let commands = mpv_commands(&Command::Play(path.into(), None));
        assert_eq!(commands[2][1], path);
    }

    #[test]
    fn pause_true_sets_pause_yes() {
        assert_eq!(
            strings(mpv_commands(&Command::Pause(true))),
            vec![vec!["set", "pause", "yes"]]
        );
    }

    #[test]
    fn pause_false_sets_pause_no() {
        assert_eq!(
            strings(mpv_commands(&Command::Pause(false))),
            vec![vec!["set", "pause", "no"]]
        );
    }

    #[test]
    fn seek_back_sends_a_negative_relative_seek() {
        assert_eq!(
            strings(mpv_commands(&Command::Seek(-10))),
            vec![vec!["seek", "-10", "relative"]]
        );
    }

    #[test]
    fn seek_forward_sends_a_positive_relative_seek() {
        assert_eq!(
            strings(mpv_commands(&Command::Seek(60))),
            vec![vec!["seek", "60", "relative"]]
        );
    }

    #[test]
    fn seek_to_sends_an_absolute_seek_in_seconds_with_three_decimals() {
        assert_eq!(
            strings(mpv_commands(&Command::SeekTo(Duration::from_millis(
                152_500
            )))),
            vec![vec!["seek", "152.500", "absolute"]]
        );
    }

    #[test]
    fn seek_to_keeps_the_milliseconds_of_a_position_under_a_minute() {
        assert_eq!(
            strings(mpv_commands(&Command::SeekTo(Duration::from_millis(7_041)))),
            vec![vec!["seek", "7.041", "absolute"]]
        );
    }

    #[test]
    fn stop_sends_stop() {
        assert_eq!(strings(mpv_commands(&Command::Stop)), vec![vec!["stop"]]);
    }

    #[test]
    fn subtitle_position_sets_sub_pos() {
        assert_eq!(
            strings(mpv_commands(&Command::SubtitlePosition(83))),
            vec![vec!["set", "sub-pos", "83"]]
        );
    }

    #[test]
    fn volume_sets_mpvs_volume() {
        assert_eq!(
            strings(mpv_commands(&Command::Volume(70))),
            vec![vec!["set", "volume", "70"]]
        );
    }

    #[test]
    fn snapshot_sends_nothing_to_mpv() {
        assert!(mpv_commands(&Command::Snapshot).is_empty());
    }

    #[test]
    fn save_progress_sends_nothing_to_mpv() {
        assert!(mpv_commands(&Command::SaveProgress).is_empty());
    }

    #[test]
    fn progress_stopped_sends_nothing_to_mpv() {
        let stopped = Stopped {
            watched: false,
            unfinished: true,
            position: Some(300),
            duration: Some(1_400),
        };

        assert!(mpv_commands(&Command::ProgressStopped(stopped)).is_empty());
    }

    #[test]
    fn progress_marked_sends_nothing_to_mpv() {
        assert!(mpv_commands(&Command::ProgressMarked(Mark::Watched)).is_empty());
    }

    #[test]
    fn segments_found_sends_nothing_to_mpv() {
        let summary = Summary {
            chapters: 0,
            recap: None,
            intro: None,
            credits: Vec::new(),
            end: None,
            end_source: EndSource::None,
        };

        assert!(mpv_commands(&Command::SegmentsFound(summary)).is_empty());
    }

    #[test]
    fn hint_sends_nothing_to_mpv() {
        let line = HintLine {
            kind: HintKind::Intro,
            action: HintAction::Pressed,
            start: Duration::from_secs(90),
            end: Duration::from_secs(170),
            position: Duration::from_secs(100),
        };

        assert!(mpv_commands(&Command::Hint(line)).is_empty());
    }

    #[test]
    fn hint_edge_sends_nothing_to_mpv() {
        assert!(mpv_commands(&Command::HintEdge).is_empty());
    }

    #[test]
    fn quit_sends_nothing_to_mpv() {
        assert!(mpv_commands(&Command::Quit).is_empty());
    }

    fn test_player() -> Player {
        Player::create(None, "no".to_owned(), false).unwrap()
    }

    fn next_raw_event(player: &Player) -> libmpv2_sys::mpv_event {
        // Bound to a name so `rg "wait_event\([^0]"` finds only waits outside the tests.
        let wait_up_to = libmpv2_sys::mpv_wait_event;
        // SAFETY: the handle lives for the whole process; only the test thread waits for events
        // on it, and the event is copied out before the next wait frees it.
        unsafe { *wait_up_to(player.mpv_handle(), 1.0) }
    }

    fn wait_for_replies(player: &Player) {
        // SAFETY: the handle lives for the whole process.
        unsafe { libmpv2_sys::mpv_wait_async_requests(player.mpv_handle()) };
    }

    /// The error code of the next command reply mpv queues, `None` when none comes.
    fn next_command_reply(player: &Player) -> Option<c_int> {
        (0..100).find_map(|_| {
            let event = next_raw_event(player);
            (event.event_id == libmpv2_sys::mpv_event_id_MPV_EVENT_COMMAND_REPLY)
                .then_some(event.error)
        })
    }

    #[test]
    fn apply_queues_a_command_that_mpv_replies_to() {
        let mut player = test_player();
        player.apply(&Command::Stop).unwrap();
        assert_eq!(next_command_reply(&player), Some(0));
    }

    #[test]
    fn mpv_replies_0_to_each_command_of_a_play_with_a_start() {
        let mut player = test_player();
        let play = Command::Play("/no/such/file.mkv".into(), Some(749));
        player.apply(&play).unwrap();
        let replies: Vec<_> = mpv_commands(&play)
            .iter()
            .map(|_| next_command_reply(&player))
            .collect();
        assert_eq!(replies, vec![Some(0); 3]);
    }

    #[test]
    fn mpv_takes_a_subtitle_position() {
        let mut player = test_player();
        player.apply(&Command::SubtitlePosition(83)).unwrap();
        assert_eq!(next_command_reply(&player), Some(0));
        assert_eq!(player.mpv.get_property::<f64>("sub-pos").unwrap(), 83.0);
    }

    #[test]
    fn mpv_takes_a_volume() {
        let mut player = test_player();
        player.apply(&Command::Volume(70)).unwrap();
        assert_eq!(next_command_reply(&player), Some(0));
        assert_eq!(player.mpv.get_property::<f64>("volume").unwrap(), 70.0);
    }

    #[test]
    fn apply_rejects_a_path_with_a_nul_byte() {
        let mut player = test_player();
        let error = player
            .apply(&Command::Play("/media/a\0b.mkv".into(), None))
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "mpv rejected `loadfile /media/a\0b.mkv replace`: an argument contains a NUL byte"
        );
    }

    #[test]
    fn send_async_reports_mpv_error_text_for_an_unknown_command() {
        let player = test_player();
        let error = player
            .send_async(&[OsString::from("no-such-command")])
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            format!(
                "mpv rejected `no-such-command`: {}",
                mpv_error_text(libmpv2_sys::mpv_error_MPV_ERROR_INVALID_PARAMETER)
            )
        );
    }

    fn applied(name: &str, data: PropertyData<'_>) -> (PlaybackStats, Option<PlayerEvent>) {
        let mut stats = PlaybackStats::default();
        let event = apply_property(&mut stats, name, data);
        (stats, event)
    }

    #[test]
    fn apply_property_sets_codec() {
        let (stats, _) = applied("video-format", PropertyData::Str("hevc"));
        assert_eq!(stats.codec.as_deref(), Some("hevc"));
    }

    #[test]
    fn apply_property_sets_width() {
        let (stats, _) = applied("video-params/w", PropertyData::Int64(1920));
        assert_eq!(stats.width, Some(1920));
    }

    #[test]
    fn apply_property_sets_height() {
        let (stats, _) = applied("video-params/h", PropertyData::Int64(1080));
        assert_eq!(stats.height, Some(1080));
    }

    #[test]
    fn apply_property_sets_pixfmt() {
        let (stats, _) = applied("video-params/pixelformat", PropertyData::Str("vaapi"));
        assert_eq!(stats.pixfmt.as_deref(), Some("vaapi"));
    }

    #[test]
    fn apply_property_sets_hwdec() {
        let (stats, _) = applied("hwdec-current", PropertyData::Str("vaapi"));
        assert_eq!(stats.hwdec.as_deref(), Some("vaapi"));
    }

    #[test]
    fn apply_property_sets_fps() {
        let (stats, _) = applied("container-fps", PropertyData::Double(59.94));
        assert_eq!(stats.fps, Some(59.94));
    }

    #[test]
    fn apply_property_sets_dropped_vo_from_frame_drop_count() {
        let (stats, _) = applied("frame-drop-count", PropertyData::Int64(3));
        assert_eq!(stats.dropped_vo, Some(3));
    }

    #[test]
    fn apply_property_sets_dropped_decoder_from_decoder_frame_drop_count() {
        let (stats, _) = applied("decoder-frame-drop-count", PropertyData::Int64(4));
        assert_eq!(stats.dropped_decoder, Some(4));
    }

    #[test]
    fn apply_property_sets_mistimed() {
        let (stats, _) = applied("mistimed-frame-count", PropertyData::Int64(5));
        assert_eq!(stats.mistimed, Some(5));
    }

    #[test]
    fn apply_property_sets_delayed() {
        let (stats, _) = applied("vo-delayed-frame-count", PropertyData::Int64(6));
        assert_eq!(stats.delayed, Some(6));
    }

    #[test]
    fn stat_changes_give_no_event() {
        let (_, event) = applied("hwdec-current", PropertyData::Str("vaapi"));
        assert_eq!(event, None);
    }

    #[test]
    fn unavailable_property_clears_its_value() {
        let mut stats = PlaybackStats {
            hwdec: Some("vaapi".to_owned()),
            ..PlaybackStats::default()
        };
        apply_property(&mut stats, "hwdec-current", PropertyData::None);
        assert_eq!(stats.hwdec, None);
    }

    #[test]
    fn eof_reached_true_gives_ended() {
        let (stats, event) = applied("eof-reached", PropertyData::Flag(true));
        assert_eq!(event, Some(PlayerEvent::Ended));
        assert_eq!(stats, PlaybackStats::default());
    }

    #[test]
    fn eof_reached_false_gives_no_event() {
        let (_, event) = applied("eof-reached", PropertyData::Flag(false));
        assert_eq!(event, None);
    }

    #[test]
    fn time_pos_gives_the_position() {
        let (stats, event) = applied("time-pos", PropertyData::Double(532.4));
        assert_eq!(event, Some(PlayerEvent::Position(Some(532.4))));
        assert_eq!(stats, PlaybackStats::default());
    }

    #[test]
    fn unavailable_time_pos_gives_no_position() {
        let (_, event) = applied("time-pos", PropertyData::None);
        assert_eq!(event, Some(PlayerEvent::Position(None)));
    }

    #[test]
    fn duration_gives_the_duration() {
        let (stats, event) = applied("duration", PropertyData::Double(1410.0));
        assert_eq!(event, Some(PlayerEvent::Duration(Some(1410.0))));
        assert_eq!(stats, PlaybackStats::default());
    }

    #[test]
    fn unavailable_duration_gives_no_duration() {
        let (_, event) = applied("duration", PropertyData::None);
        assert_eq!(event, Some(PlayerEvent::Duration(None)));
    }

    const PROPERTIES_GIVING_EVENTS: [&str; 9] = [
        "eof-reached",
        "time-pos",
        "duration",
        "osd-dimensions/w",
        "osd-dimensions/h",
        "osd-dimensions/mt",
        "osd-dimensions/mb",
        "osd-dimensions/ml",
        "osd-dimensions/mr",
    ];

    /// A change of the observed property `name`, in the format `PROPERTIES` observes it in.
    fn observed_change(name: &str) -> PropertyData<'static> {
        let Some((_, format)) = PROPERTIES
            .into_iter()
            .find(|(observed, _)| *observed == name)
        else {
            panic!("{name} is not observed");
        };
        match format {
            Format::String => PropertyData::Str("x"),
            Format::Int64 => PropertyData::Int64(1),
            Format::Double => PropertyData::Double(1.0),
            other => panic!("{name} has no test value for {other:?}"),
        }
    }

    #[test]
    fn every_observed_stat_property_changes_the_stats() {
        for (name, _) in PROPERTIES
            .into_iter()
            .filter(|(name, _)| !PROPERTIES_GIVING_EVENTS.contains(name))
        {
            let (stats, _) = applied(name, observed_change(name));
            assert_ne!(stats, PlaybackStats::default(), "{name} changed nothing");
        }
    }

    #[test]
    fn the_observed_times_give_events_in_their_observed_format() {
        let (_, position) = applied("time-pos", observed_change("time-pos"));
        let (_, duration) = applied("duration", observed_change("duration"));
        assert_eq!(position, Some(PlayerEvent::Position(Some(1.0))));
        assert_eq!(duration, Some(PlayerEvent::Duration(Some(1.0))));
    }

    #[test]
    fn create_observes_every_property() {
        let player = test_player();
        let mut observed = std::collections::BTreeSet::new();
        for _ in 0..100 {
            let event = next_raw_event(&player);
            if event.event_id == libmpv2_sys::mpv_event_id_MPV_EVENT_PROPERTY_CHANGE {
                observed.insert(event.reply_userdata);
            }
            if observed.len() == PROPERTIES.len() {
                break;
            }
        }
        assert_eq!(observed, (0..PROPERTIES.len() as u64).collect());
    }

    #[test]
    fn observed_properties_are_the_stats_eof_reached_position_duration_and_picture() {
        let names: Vec<&str> = PROPERTIES.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            [
                "video-format",
                "video-params/w",
                "video-params/h",
                "video-params/pixelformat",
                "hwdec-current",
                "container-fps",
                "eof-reached",
                "frame-drop-count",
                "decoder-frame-drop-count",
                "mistimed-frame-count",
                "vo-delayed-frame-count",
                "time-pos",
                "duration",
                "osd-dimensions/w",
                "osd-dimensions/h",
                "osd-dimensions/mt",
                "osd-dimensions/mb",
                "osd-dimensions/ml",
                "osd-dimensions/mr",
            ]
        );
    }

    #[test]
    fn player_sets_keep_open_and_libmpv_output() {
        let player = test_player();
        let keep_open: String = player.mpv.get_property("keep-open").unwrap();
        let vo: String = player.mpv.get_property("vo").unwrap();
        assert_eq!(keep_open, "yes");
        assert_eq!(vo, "libmpv");
    }

    #[test]
    fn null_audio_sets_mpvs_null_audio_output() {
        let player = Player::create(None, "no".to_owned(), true).unwrap();
        let ao: String = player.mpv.get_property("ao").unwrap();
        assert_eq!(ao, "null");
    }

    #[test]
    fn without_null_audio_mpv_picks_its_audio_output() {
        let player = test_player();
        let ao: String = player.mpv.get_property("ao").unwrap();
        assert_eq!(ao, "");
    }

    #[test]
    fn report_fields_give_vo_hwdec_keep_open_and_ao() {
        let player = test_player();
        assert_eq!(
            player.report_fields(),
            [
                ("vo", "libmpv"),
                ("hwdec", "no"),
                ("keep_open", "yes"),
                ("ao", "auto")
            ]
        );
    }

    #[test]
    fn report_fields_give_ao_null_with_null_audio() {
        let player = Player::create(None, "no".to_owned(), true).unwrap();
        assert_eq!(player.report_fields()[3], ("ao", "null"));
    }

    #[test]
    fn player_reports_the_hwdec_it_was_created_with() {
        let player = Player::create(None, "vaapi-copy".to_owned(), false).unwrap();
        assert_eq!(player.hwdec(), "vaapi-copy");
    }

    #[test]
    fn command_error_is_not_a_playback_failure() {
        assert_eq!(
            error_event(
                libmpv2_sys::mpv_error_MPV_ERROR_COMMAND,
                "error running command".to_owned()
            ),
            PlayerEvent::CommandFailed("error running command".to_owned())
        );
    }

    #[test]
    fn load_error_is_a_playback_failure() {
        assert_eq!(
            error_event(
                libmpv2_sys::mpv_error_MPV_ERROR_LOADING_FAILED,
                "loading failed".to_owned()
            ),
            PlayerEvent::Failed("loading failed".to_owned())
        );
    }

    #[test]
    fn raw_event_error_gives_its_mpv_text() {
        let code = libmpv2_sys::mpv_error_MPV_ERROR_UNKNOWN_FORMAT;
        let event = Playback::default().on_event(Err(libmpv2::Error::Raw(code)));
        assert_eq!(event, Some(PlayerEvent::Failed(mpv_error_text(code))));
    }

    #[test]
    fn non_mpv_event_error_gives_no_event() {
        let event = Playback::default().on_event(Err(libmpv2::Error::InvalidUtf8));
        assert_eq!(event, None);
    }

    #[test]
    fn property_change_event_updates_the_stats() {
        let mut playback = Playback::default();
        playback.on_event(Ok(Event::PropertyChange {
            name: "hwdec-current",
            change: PropertyData::Str("vaapi"),
            reply_userdata: 4,
        }));
        assert_eq!(playback.stats.hwdec.as_deref(), Some("vaapi"));
    }

    const PICTURE_VALUES: [(&str, i64); 6] = [
        ("osd-dimensions/w", 1920),
        ("osd-dimensions/h", 1200),
        ("osd-dimensions/mt", 60),
        ("osd-dimensions/mb", 70),
        ("osd-dimensions/ml", 80),
        ("osd-dimensions/mr", 90),
    ];

    fn the_picture() -> Margins {
        Margins {
            width: 1920,
            height: 1200,
            top: 60,
            bottom: 70,
            left: 80,
            right: 90,
        }
    }

    fn property_change(
        playback: &mut Playback,
        name: &str,
        change: PropertyData<'_>,
    ) -> Option<PlayerEvent> {
        playback.on_event(Ok(Event::PropertyChange {
            name,
            change,
            reply_userdata: 0,
        }))
    }

    fn playback_with_picture() -> Playback {
        let mut playback = Playback::default();
        for (name, value) in PICTURE_VALUES {
            property_change(&mut playback, name, PropertyData::Int64(value));
        }
        playback
    }

    #[test]
    fn the_picture_is_given_once_all_six_osd_dimensions_are_known() {
        let mut playback = Playback::default();
        let events: Vec<_> = PICTURE_VALUES
            .into_iter()
            .map(|(name, value)| property_change(&mut playback, name, PropertyData::Int64(value)))
            .collect();
        let mut expected = vec![Some(PlayerEvent::Picture(None)); 5];
        expected.push(Some(PlayerEvent::Picture(Some(the_picture()))));
        assert_eq!(events, expected);
    }

    #[test]
    fn each_osd_dimension_change_gives_the_picture_with_that_value_changed() {
        let fields: [fn(&mut Margins) -> &mut i64; 6] = [
            |margins| &mut margins.width,
            |margins| &mut margins.height,
            |margins| &mut margins.top,
            |margins| &mut margins.bottom,
            |margins| &mut margins.left,
            |margins| &mut margins.right,
        ];
        for ((name, _), field) in PICTURE_VALUES.into_iter().zip(fields) {
            let mut expected = the_picture();
            *field(&mut expected) = 5;
            let event = property_change(&mut playback_with_picture(), name, PropertyData::Int64(5));
            assert_eq!(event, Some(PlayerEvent::Picture(Some(expected))), "{name}");
        }
    }

    #[test]
    fn an_osd_dimension_without_a_value_gives_no_picture() {
        for (name, _) in PICTURE_VALUES {
            let event = property_change(&mut playback_with_picture(), name, PropertyData::None);
            assert_eq!(event, Some(PlayerEvent::Picture(None)), "{name}");
        }
    }

    #[test]
    fn a_missing_osd_dimension_that_comes_back_gives_the_picture_again() {
        let mut playback = playback_with_picture();
        property_change(&mut playback, "osd-dimensions/mb", PropertyData::None);
        assert_eq!(
            property_change(&mut playback, "osd-dimensions/mb", PropertyData::Int64(70)),
            Some(PlayerEvent::Picture(Some(the_picture())))
        );
    }

    #[test]
    fn a_zero_or_negative_osd_size_gives_no_picture() {
        for (name, size) in [
            ("osd-dimensions/w", 0),
            ("osd-dimensions/h", 0),
            ("osd-dimensions/w", -1),
            ("osd-dimensions/h", -1),
        ] {
            let event = property_change(
                &mut playback_with_picture(),
                name,
                PropertyData::Int64(size),
            );
            assert_eq!(event, Some(PlayerEvent::Picture(None)), "{name} {size}");
        }
    }

    #[test]
    fn the_osd_dimensions_leave_the_stats_alone() {
        assert_eq!(playback_with_picture().stats, PlaybackStats::default());
    }

    #[test]
    fn eof_reached_event_gives_ended() {
        let event = Playback::default().on_event(Ok(Event::PropertyChange {
            name: "eof-reached",
            change: PropertyData::Flag(true),
            reply_userdata: 6,
        }));
        assert_eq!(event, Some(PlayerEvent::Ended));
    }

    #[test]
    fn the_end_moves_behind_the_position_and_duration_in_their_order() {
        let mut events = vec![
            PlayerEvent::Ended,
            PlayerEvent::Position(Some(1419.5)),
            PlayerEvent::Duration(Some(1420.0)),
        ];
        started_after_its_times_and_ended_last(&mut events);
        assert_eq!(
            events,
            [
                PlayerEvent::Position(Some(1419.5)),
                PlayerEvent::Duration(Some(1420.0)),
                PlayerEvent::Ended,
            ]
        );
    }

    #[test]
    fn the_first_frame_moves_behind_the_position_and_duration_after_it() {
        let mut events = vec![
            PlayerEvent::Started,
            PlayerEvent::Position(Some(0.0)),
            PlayerEvent::Picture(None),
            PlayerEvent::Duration(Some(1420.0)),
            PlayerEvent::Tracks(playing_japanese()),
        ];
        started_after_its_times_and_ended_last(&mut events);
        assert_eq!(
            events,
            [
                PlayerEvent::Position(Some(0.0)),
                PlayerEvent::Picture(None),
                PlayerEvent::Duration(Some(1420.0)),
                PlayerEvent::Started,
                PlayerEvent::Tracks(playing_japanese()),
            ]
        );
    }

    #[test]
    fn a_failure_keeps_the_first_frame_before_it_and_the_times_after_it() {
        let failure = PlayerEvent::Failed("demuxer error".to_owned());
        let mut events = vec![
            PlayerEvent::Ended,
            PlayerEvent::Started,
            PlayerEvent::Position(Some(0.0)),
            failure.clone(),
            PlayerEvent::Position(None),
            PlayerEvent::Duration(None),
        ];
        started_after_its_times_and_ended_last(&mut events);
        assert_eq!(
            events,
            [
                PlayerEvent::Position(Some(0.0)),
                PlayerEvent::Started,
                failure,
                PlayerEvent::Position(None),
                PlayerEvent::Duration(None),
                PlayerEvent::Ended,
            ]
        );
    }

    #[test]
    fn the_first_frame_never_moves_behind_tracks() {
        let mut events = vec![
            PlayerEvent::Started,
            PlayerEvent::Tracks(playing_japanese()),
            PlayerEvent::Duration(Some(1420.0)),
        ];
        started_after_its_times_and_ended_last(&mut events);
        assert_eq!(
            events,
            [
                PlayerEvent::Started,
                PlayerEvent::Tracks(playing_japanese()),
                PlayerEvent::Duration(Some(1420.0)),
            ]
        );
    }

    #[test]
    fn first_restart_after_play_gives_started() {
        let mut playback = Playback {
            awaiting_start: true,
            ..Playback::default()
        };
        assert_eq!(
            playback.on_event(Ok(Event::PlaybackRestart)),
            Some(PlayerEvent::Started)
        );
        assert_eq!(playback.on_event(Ok(Event::PlaybackRestart)), None);
    }

    #[test]
    fn restart_without_play_gives_no_event() {
        assert_eq!(
            Playback::default().on_event(Ok(Event::PlaybackRestart)),
            None
        );
    }

    #[test]
    fn other_events_give_no_event() {
        assert_eq!(Playback::default().on_event(Ok(Event::StartFile)), None);
    }

    #[test]
    fn queued_play_awaits_the_start() {
        let mut player = test_player();
        player
            .apply(&Command::Play("/no/such/file.mkv".into(), None))
            .unwrap();
        assert!(player.playback.awaiting_start);
    }

    #[test]
    fn rejected_play_does_not_await_a_start() {
        let mut player = test_player();
        let _ = player.apply(&Command::Play("/media/a\0b.mkv".into(), None));
        assert!(!player.playback.awaiting_start);
    }

    #[test]
    fn other_commands_do_not_await_a_start() {
        let mut player = test_player();
        player.apply(&Command::Pause(true)).unwrap();
        assert!(!player.playback.awaiting_start);
    }

    fn hook_event(reply_userdata: u64, hook: &mut libmpv2_sys::mpv_event_hook) -> Event<'static> {
        Event::Deprecated(libmpv2_sys::mpv_event {
            event_id: libmpv2_sys::mpv_event_id_MPV_EVENT_HOOK,
            error: 0,
            reply_userdata,
            data: std::ptr::from_mut(hook).cast(),
        })
    }

    fn preloaded_hook(id: u64) -> libmpv2_sys::mpv_event_hook {
        libmpv2_sys::mpv_event_hook {
            name: PRELOADED_HOOK_NAME.as_ptr(),
            id,
        }
    }

    #[test]
    fn preloaded_hook_event_gives_choose() {
        let mut hook = preloaded_hook(42);
        assert_eq!(
            track_job(&hook_event(PRELOADED_HOOK, &mut hook), 0),
            Some(TrackJob::Choose(42))
        );
    }

    #[test]
    fn hook_event_of_another_hook_gives_no_job() {
        let mut hook = preloaded_hook(42);
        assert_eq!(
            track_job(&hook_event(PRELOADED_HOOK + 1, &mut hook), 0),
            None
        );
    }

    #[test]
    fn hook_event_without_data_gives_no_job() {
        let event = Event::Deprecated(libmpv2_sys::mpv_event {
            event_id: libmpv2_sys::mpv_event_id_MPV_EVENT_HOOK,
            error: 0,
            reply_userdata: PRELOADED_HOOK,
            data: std::ptr::null_mut(),
        });
        assert_eq!(track_job(&event, 0), None);
    }

    #[test]
    fn raw_event_of_another_id_gives_no_job() {
        let mut hook = preloaded_hook(42);
        let event = Event::Deprecated(libmpv2_sys::mpv_event {
            event_id: libmpv2_sys::mpv_event_id_MPV_EVENT_START_FILE,
            error: 0,
            reply_userdata: PRELOADED_HOOK,
            data: std::ptr::from_mut(&mut hook).cast(),
        });
        assert_eq!(track_job(&event, 0), None);
    }

    fn player_with_job_channel() -> (Player, Receiver<TrackJob>) {
        let mut player = test_player();
        let (track_jobs, jobs) = mpsc::channel();
        player.track_jobs = track_jobs;
        (player, jobs)
    }

    #[test]
    fn hook_event_sends_choose_to_the_tracks_thread() {
        let (mut player, jobs) = player_with_job_channel();
        let mut hook = preloaded_hook(42);
        let _ = player.on_mpv_event(Ok(hook_event(PRELOADED_HOOK, &mut hook)));
        assert_eq!(jobs.try_recv(), Ok(TrackJob::Choose(42)));
    }

    #[test]
    fn file_loaded_event_sends_describe_to_the_tracks_thread() {
        let (mut player, jobs) = player_with_job_channel();
        let _ = player.on_mpv_event(Ok(Event::FileLoaded));
        assert_eq!(jobs.try_recv(), Ok(TrackJob::Describe(player.load)));
    }

    #[test]
    fn non_hook_event_gives_no_job() {
        assert_eq!(track_job(&Event::StartFile, 0), None);
    }

    #[test]
    fn file_loaded_event_gives_describe() {
        assert_eq!(
            track_job(&Event::FileLoaded, 5),
            Some(TrackJob::Describe(5))
        );
    }

    #[test]
    fn choose_keeps_the_rule_from_its_choice() {
        let mut rule = Rule::Defaults;
        let _ = run_track_job(&FakeTrackMpv::japanese(), &mut rule, TrackJob::Choose(42));
        assert_eq!(rule, Rule::Japanese);
    }

    #[test]
    fn describe_gives_the_kept_rule_and_the_playing_tracks_and_no_chapters_without_a_file() {
        let player = test_player();
        let mut rule = Rule::Japanese;
        assert_eq!(
            run_track_job(&MpvTrackProps(player.mpv), &mut rule, TrackJob::Describe(3)),
            vec![
                TrackReply::Playing(3, playing_japanese()),
                TrackReply::Chapters(3, Vec::new()),
            ]
        );
    }

    #[test]
    fn chapter_list_follows_the_playing_tracks_in_the_replies_to_a_describe() {
        let replies = run_track_job(
            &FakeTrackMpv::chaptered(),
            &mut Rule::Japanese,
            TrackJob::Describe(7),
        );
        assert_eq!(
            replies,
            vec![
                TrackReply::Playing(7, playing_japanese()),
                TrackReply::Chapters(7, the_chapters()),
            ]
        );
    }

    #[test]
    fn chapter_list_is_not_read_for_a_file_whose_video_cannot_play() {
        let mpv = FakeTrackMpv {
            texts: HashMap::from([
                ("track-list/0/type".to_owned(), "video".to_owned()),
                ("track-list/0/codec".to_owned(), "h264".to_owned()),
            ]),
            ints: HashMap::from([("track-list/count".to_owned(), 1)]),
            ..FakeTrackMpv::chaptered()
        };
        assert_eq!(
            run_track_job(&mpv, &mut Rule::Japanese, TrackJob::Describe(7)),
            vec![TrackReply::NoVideo(7, "h264".to_owned())]
        );
    }

    #[test]
    fn chapter_list_is_not_read_for_a_choose() {
        let replies = run_track_job(
            &FakeTrackMpv::chaptered(),
            &mut Rule::Defaults,
            TrackJob::Choose(42),
        );
        assert_eq!(replies, Vec::new());
    }

    #[derive(Debug, Default)]
    struct FakeTrackMpv {
        texts: HashMap<String, String>,
        ints: HashMap<String, i64>,
        floats: HashMap<String, f64>,
        rejected_property: Option<&'static str>,
        set: RefCell<Vec<(String, String)>>,
        continued: RefCell<Vec<u64>>,
    }

    impl FakeTrackMpv {
        fn japanese() -> Self {
            let texts = [
                ("track-list/0/type", "audio"),
                ("track-list/0/lang", "jpn"),
                ("track-list/1/type", "sub"),
                ("track-list/1/lang", "eng"),
            ];
            let ints = [
                ("track-list/count", 2),
                ("track-list/0/id", 2),
                ("track-list/1/id", 3),
            ];
            FakeTrackMpv {
                texts: texts
                    .into_iter()
                    .map(|(name, value)| (name.to_owned(), value.to_owned()))
                    .collect(),
                ints: ints
                    .into_iter()
                    .map(|(name, value)| (name.to_owned(), value))
                    .collect(),
                ..FakeTrackMpv::default()
            }
        }

        /// A file with a titled chapter at 0 s and an untitled one at 40.5 s, as `the_chapters`
        /// gives them.
        fn chaptered() -> Self {
            FakeTrackMpv {
                texts: HashMap::from([("chapter-list/0/title".to_owned(), "Recap".to_owned())]),
                ints: HashMap::from([("chapter-list/count".to_owned(), 2)]),
                floats: HashMap::from([
                    ("chapter-list/0/time".to_owned(), 0.0),
                    ("chapter-list/1/time".to_owned(), 40.5),
                ]),
                ..FakeTrackMpv::default()
            }
        }
    }

    fn the_chapters() -> Vec<Chapter> {
        vec![
            Chapter {
                title: "Recap".to_owned(),
                start: 0.0,
            },
            Chapter {
                title: String::new(),
                start: 40.5,
            },
        ]
    }

    impl TrackProps for FakeTrackMpv {
        fn text(&self, name: &str) -> Option<String> {
            self.texts.get(name).cloned()
        }

        fn int(&self, name: &str) -> Option<i64> {
            self.ints.get(name).copied()
        }

        fn float(&self, name: &str) -> Option<f64> {
            self.floats.get(name).copied()
        }

        fn flag(&self, _name: &str) -> Option<bool> {
            None
        }
    }

    impl TrackMpv for FakeTrackMpv {
        fn set(&self, name: &str, value: &str) -> Result<(), String> {
            if self.rejected_property == Some(name) {
                return Err("invalid value".to_owned());
            }
            self.set
                .borrow_mut()
                .push((name.to_owned(), value.to_owned()));
            Ok(())
        }

        fn continue_hook(&self, id: u64) -> Result<(), String> {
            self.continued.borrow_mut().push(id);
            Ok(())
        }
    }

    fn pairs(entries: [(&str, &str); 2]) -> Vec<(String, String)> {
        entries
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect()
    }

    #[test]
    fn choose_on_japanese_tracks_sets_their_ids_and_continues_once() {
        let mpv = FakeTrackMpv::japanese();
        let replies = run_track_job(&mpv, &mut Rule::Defaults, TrackJob::Choose(42));
        assert_eq!(replies, Vec::new());
        assert_eq!(*mpv.set.borrow(), pairs([("aid", "2"), ("sid", "3")]));
        assert_eq!(*mpv.continued.borrow(), vec![42]);
    }

    #[test]
    fn choose_on_no_tracks_sets_aid_and_sid_to_auto() {
        let mpv = FakeTrackMpv::default();
        let _ = run_track_job(&mpv, &mut Rule::Japanese, TrackJob::Choose(42));
        assert_eq!(*mpv.set.borrow(), pairs([("aid", "auto"), ("sid", "auto")]));
    }

    #[test]
    fn rejected_set_gives_rejected_and_still_continues_the_hook() {
        let mpv = FakeTrackMpv {
            rejected_property: Some("sid"),
            ..FakeTrackMpv::japanese()
        };
        let replies = run_track_job(&mpv, &mut Rule::Defaults, TrackJob::Choose(42));
        assert_eq!(
            replies,
            vec![TrackReply::Rejected(
                "mpv rejected `set sid 3`: invalid value".to_owned()
            )]
        );
        assert_eq!(*mpv.continued.borrow(), vec![42]);
    }

    #[test]
    fn the_tracks_thread_describes_under_the_last_chosen_rule() {
        let (jobs, replies) = spawn_tracks_thread(FakeTrackMpv::japanese()).unwrap();
        jobs.send(TrackJob::Choose(42)).unwrap();
        jobs.send(TrackJob::Describe(5)).unwrap();
        assert_eq!(
            replies.recv_timeout(std::time::Duration::from_secs(10)),
            Ok(TrackReply::Playing(
                5,
                TracksPlaying {
                    rule: Rule::Japanese,
                    audio: None,
                    sub: None,
                }
            ))
        );
    }

    fn playing_japanese() -> TracksPlaying {
        TracksPlaying {
            rule: Rule::Japanese,
            audio: None,
            sub: None,
        }
    }

    fn player_with_reply(reply: impl FnOnce(u64) -> TrackReply) -> Player {
        let mut player = test_player();
        let (replies, track_replies) = mpsc::channel();
        player.track_replies = track_replies;
        replies.send(reply(player.load)).unwrap();
        player
    }

    fn player_with_playing_reply() -> Player {
        player_with_reply(|load| TrackReply::Playing(load, playing_japanese()))
    }

    fn polled_chapters_after(command: &Command) -> Vec<PlayerEvent> {
        let mut player = player_with_reply(|load| TrackReply::Chapters(load, the_chapters()));
        player.apply(command).unwrap();
        player.poll()
    }

    #[test]
    fn chapter_list_reply_from_before_pause_gives_the_chapters_event() {
        assert!(
            polled_chapters_after(&Command::Pause(true))
                .contains(&PlayerEvent::Chapters(the_chapters()))
        );
    }

    #[test]
    fn chapter_list_reply_from_before_play_is_dropped() {
        let events = polled_chapters_after(&Command::Play("/no/such/file.mkv".into(), None));
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, PlayerEvent::Chapters(_)))
        );
    }

    #[test]
    fn chapter_list_reply_from_before_stop_is_dropped() {
        let events = polled_chapters_after(&Command::Stop);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, PlayerEvent::Chapters(_)))
        );
    }

    fn h264_cannot_play() -> PlayerEvent {
        PlayerEvent::Failed("the h264 video cannot play".to_owned())
    }

    #[test]
    fn a_no_video_reply_gives_failed_with_its_codec() {
        assert_eq!(
            PlayerEvent::from(TrackReply::NoVideo(4, "h264".to_owned())),
            h264_cannot_play()
        );
    }

    fn polled_no_video_after(command: &Command) -> bool {
        let mut player = player_with_reply(|load| TrackReply::NoVideo(load, "h264".to_owned()));
        player.apply(command).unwrap();
        player.poll().contains(&h264_cannot_play())
    }

    #[test]
    fn no_video_reply_from_before_play_is_dropped() {
        assert!(!polled_no_video_after(&Command::Play(
            "/no/such/file.mkv".into(),
            None
        )));
    }

    #[test]
    fn no_video_reply_from_before_pause_is_kept() {
        assert!(polled_no_video_after(&Command::Pause(true)));
    }

    #[test]
    fn poll_reports_the_playing_tracks() {
        let events = player_with_playing_reply().poll();
        assert!(events.contains(&PlayerEvent::Tracks(playing_japanese())));
    }

    fn polled_tracks_after(command: &Command) -> bool {
        let mut player = player_with_playing_reply();
        player.apply(command).unwrap();
        player
            .poll()
            .iter()
            .any(|event| matches!(event, PlayerEvent::Tracks(_)))
    }

    #[test]
    fn playing_reply_from_before_play_is_dropped() {
        assert!(!polled_tracks_after(&Command::Play(
            "/no/such/file.mkv".into(),
            None
        )));
    }

    #[test]
    fn playing_reply_from_before_stop_is_dropped() {
        assert!(!polled_tracks_after(&Command::Stop));
    }

    #[test]
    fn playing_reply_from_before_pause_is_kept() {
        assert!(polled_tracks_after(&Command::Pause(true)));
    }

    #[test]
    fn mpv_track_props_read_the_track_list_count() {
        let player = test_player();
        assert_eq!(MpvTrackProps(player.mpv).int("track-list/count"), Some(0));
    }

    #[test]
    fn mpv_track_props_read_a_flag() {
        let player = test_player();
        assert_eq!(MpvTrackProps(player.mpv).flag("pause"), Some(false));
        player.mpv.set_property("pause", true).unwrap();
        assert_eq!(MpvTrackProps(player.mpv).flag("pause"), Some(true));
    }

    #[test]
    fn mpv_track_props_read_a_missing_property_as_none() {
        let player = test_player();
        assert_eq!(MpvTrackProps(player.mpv).text("track-list/0/lang"), None);
    }

    #[test]
    fn set_properties_accepts_the_defaults_selection() {
        let player = test_player();
        let replies = set_properties(
            &MpvTrackProps(player.mpv),
            &tracks::selection(&tracks::Choice::Defaults),
        );
        assert_eq!(replies, Vec::new());
    }

    #[test]
    fn set_properties_rejects_a_bad_value_with_the_command_text() {
        let player = test_player();
        let replies = set_properties(&MpvTrackProps(player.mpv), &[("aid", "bogus".to_owned())]);
        assert_eq!(
            replies,
            vec![TrackReply::Rejected(format!(
                "mpv rejected `set aid bogus`: {}",
                mpv_error_text(libmpv2_sys::mpv_error_MPV_ERROR_PROPERTY_FORMAT)
            ))]
        );
    }

    #[test]
    fn poll_reports_a_rejected_track_choice_as_command_failed() {
        let mut player = test_player();
        let (replies, track_replies) = mpsc::channel();
        player.track_replies = track_replies;
        replies
            .send(TrackReply::Rejected("mpv rejected `set sid 3`".to_owned()))
            .unwrap();
        assert!(player.poll().contains(&PlayerEvent::CommandFailed(
            "mpv rejected `set sid 3`".to_owned()
        )));
    }

    #[test]
    fn send_track_job_reports_a_stopped_tracks_thread_as_failed() {
        let (player, jobs) = player_with_job_channel();
        drop(jobs);
        assert_eq!(
            player.send_track_job(TrackJob::Choose(1)),
            Some(PlayerEvent::Failed(
                "the tracks thread has stopped; the file cannot start".to_owned()
            ))
        );
    }

    #[test]
    fn send_track_job_reports_a_describe_to_a_stopped_tracks_thread_as_command_failed() {
        let (player, jobs) = player_with_job_channel();
        drop(jobs);
        assert_eq!(
            player.send_track_job(TrackJob::Describe(1)),
            Some(PlayerEvent::CommandFailed(
                "the tracks thread has stopped".to_owned()
            ))
        );
    }

    fn next_event_of(
        player: &Player,
        event_id: libmpv2_sys::mpv_event_id,
    ) -> libmpv2_sys::mpv_event {
        (0..100)
            .map(|_| next_raw_event(player))
            .find(|event| event.event_id == event_id)
            .unwrap()
    }

    #[test]
    fn the_tracks_thread_continues_the_preloaded_hook_of_a_played_file() {
        let mut player = test_player();
        player.mpv.set_property("ao", "null").unwrap();
        player
            .apply(&Command::Play("av://lavfi:anullsrc".into(), None))
            .unwrap();
        // Bound to a name for the same reason as `mpv_wait_event` in `next_raw_event`.
        let wait_up_to = Mpv::wait_event;
        let job = (0..100)
            .find_map(|_| {
                let event = wait_up_to(player.mpv, 1.0)?.ok()?;
                track_job(&event, player.load).filter(|job| matches!(job, TrackJob::Choose(_)))
            })
            .unwrap();
        assert_eq!(MpvTrackProps(player.mpv).int("track-list/count"), Some(1));
        assert_eq!(player.send_track_job(job), None);
        next_event_of(
            &player,
            libmpv2_sys::mpv_event_id_MPV_EVENT_PLAYBACK_RESTART,
        );
        assert_eq!(player.mpv.get_property::<String>("aid").unwrap(), "1");
    }

    #[test]
    fn the_tracks_thread_describes_the_audio_of_a_loaded_file() {
        let mut player = test_player();
        player.mpv.set_property("ao", "null").unwrap();
        player
            .apply(&Command::Play("av://lavfi:anullsrc".into(), None))
            .unwrap();
        let hook = next_event_of(&player, libmpv2_sys::mpv_event_id_MPV_EVENT_HOOK);
        player.send_track_job(track_job(&Event::Deprecated(hook), player.load).unwrap());
        next_event_of(&player, libmpv2_sys::mpv_event_id_MPV_EVENT_FILE_LOADED);
        player.send_track_job(TrackJob::Describe(player.load));
        let playing = (0..100)
            .find_map(|_| {
                match player
                    .track_replies
                    .recv_timeout(std::time::Duration::from_secs(1))
                {
                    Ok(TrackReply::Playing(_, playing)) => Some(playing),
                    _ => None,
                }
            })
            .unwrap();
        assert_eq!(playing.rule, Rule::Defaults);
        assert_eq!(
            playing.audio.map(|track| (track.kind, track.id)),
            Some((tracks::TrackKind::Audio, 1))
        );
        assert_eq!(playing.sub, None);
    }

    fn silent_wav(seconds: u32) -> Vec<u8> {
        let rate = 8000_u32;
        let samples = rate * seconds;
        let format_chunk_size = 16_u32;
        let pcm = 1_u16;
        let mono = 1_u16;
        let one_byte_per_sample = 1_u16;
        let bits_per_sample = 8_u16;
        let silence = 0x80;
        let mut wav = b"RIFF".to_vec();
        wav.extend((4 + 8 + format_chunk_size + 8 + samples).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(format_chunk_size.to_le_bytes());
        wav.extend(pcm.to_le_bytes());
        wav.extend(mono.to_le_bytes());
        wav.extend(rate.to_le_bytes());
        wav.extend(rate.to_le_bytes());
        wav.extend(one_byte_per_sample.to_le_bytes());
        wav.extend(bits_per_sample.to_le_bytes());
        wav.extend(b"data");
        wav.extend(samples.to_le_bytes());
        wav.extend(vec![silence; usize::try_from(samples).unwrap()]);
        wav
    }

    #[test]
    fn chapter_list_of_a_loaded_file_is_read_from_mpv() {
        let folder = tempfile::tempdir().unwrap();
        let sound = folder.path().join("silence.wav");
        std::fs::write(&sound, silent_wav(2)).unwrap();
        let sound = sound.to_str().unwrap();
        let part = |title: &str| format!("%{}%{sound},length=1.5,title={title}", sound.len());
        let edl = format!("edl://{};{}", part("Recap"), part("Opening"));
        let mut player = test_player();
        player.mpv.set_property("ao", "null").unwrap();
        player.apply(&Command::Play(edl.into(), None)).unwrap();
        let hook = next_event_of(&player, libmpv2_sys::mpv_event_id_MPV_EVENT_HOOK);
        player.send_track_job(track_job(&Event::Deprecated(hook), player.load).unwrap());
        next_event_of(&player, libmpv2_sys::mpv_event_id_MPV_EVENT_FILE_LOADED);
        player.send_track_job(TrackJob::Describe(player.load));
        let chapters = (0..100)
            .find_map(|_| {
                match player
                    .track_replies
                    .recv_timeout(std::time::Duration::from_secs(1))
                {
                    Ok(TrackReply::Chapters(_, chapters)) => Some(chapters),
                    _ => None,
                }
            })
            .unwrap();
        let expected = [("Recap", 0.0), ("Opening", 1.5)].map(|(title, start)| Chapter {
            title: title.to_owned(),
            start,
        });
        assert_eq!(chapters, expected);
    }

    #[test]
    fn a_loaded_file_whose_video_cannot_play_gives_no_video() {
        let mut player = test_player();
        player.mpv.set_property("ao", "null").unwrap();
        player
            .apply(&Command::Play(
                "av://lavfi:testsrc=d=1[out0];anullsrc=d=1[out1]".into(),
                None,
            ))
            .unwrap();
        let hook = next_event_of(&player, libmpv2_sys::mpv_event_id_MPV_EVENT_HOOK);
        player.send_track_job(track_job(&Event::Deprecated(hook), player.load).unwrap());
        next_event_of(&player, libmpv2_sys::mpv_event_id_MPV_EVENT_FILE_LOADED);
        player.send_track_job(TrackJob::Describe(player.load));
        let described = (0..100)
            .find_map(|_| {
                player
                    .track_replies
                    .recv_timeout(std::time::Duration::from_secs(1))
                    .ok()
                    .filter(|reply| reply.load().is_some())
            })
            .unwrap();
        assert_eq!(
            described,
            TrackReply::NoVideo(player.load, "wrapped_avframe".to_owned())
        );
    }

    /// Reads property `name` of the file the next `on_preloaded` hook holds, then continues the
    /// hook.
    fn property_of_the_next_loaded_file<T: libmpv2::GetData>(player: &Player, name: &str) -> T {
        let hook = next_event_of(player, libmpv2_sys::mpv_event_id_MPV_EVENT_HOOK);
        let value = player.mpv.get_property::<T>(name).unwrap();
        player.send_track_job(track_job(&Event::Deprecated(hook), player.load).unwrap());
        value
    }

    /// Reads the `start` of the file the next `on_preloaded` hook holds, then continues the hook.
    fn start_of_the_next_loaded_file(player: &Player) -> String {
        property_of_the_next_loaded_file(player, "start")
    }

    #[test]
    fn a_loadfile_start_holds_for_its_file_and_not_the_next() {
        let mut player = test_player();
        player.mpv.set_property("ao", "null").unwrap();
        let starts: Vec<String> = [Some(749), None]
            .into_iter()
            .map(|start| {
                player
                    .apply(&Command::Play("av://lavfi:anullsrc".into(), start))
                    .unwrap();
                start_of_the_next_loaded_file(&player)
            })
            .collect();
        assert_eq!(starts, ["749", "none"]);
    }

    #[test]
    fn a_volume_holds_for_each_file_played() {
        let mut player = test_player();
        player.mpv.set_property("ao", "null").unwrap();
        let play = Command::Play("av://lavfi:anullsrc".into(), None);
        player.apply(&Command::Volume(70)).unwrap();
        player.apply(&play).unwrap();
        let first = property_of_the_next_loaded_file::<f64>(&player, "volume");
        player.apply(&Command::Stop).unwrap();
        player.apply(&play).unwrap();
        let second = property_of_the_next_loaded_file::<f64>(&player, "volume");
        assert_eq!([first, second], [70.0, 70.0]);
    }

    /// A second mpv client, on which a test waits for mpv while `player`'s own events stay
    /// queued for its next `poll`.
    struct OtherClient(*mut libmpv2_sys::mpv_handle);

    impl OtherClient {
        fn of(player: &Player) -> Self {
            // SAFETY: the handle lives for the whole process, and the name is NUL-terminated.
            let client =
                unsafe { libmpv2_sys::mpv_create_client(player.mpv_handle(), c"other".as_ptr()) };
            assert!(!client.is_null());
            Self(client)
        }

        fn observe(&self, name: &CStr, format: libmpv2_sys::mpv_format) {
            // SAFETY: the client is valid while `self` lives, and the name is NUL-terminated.
            let observed =
                unsafe { libmpv2_sys::mpv_observe_property(self.0, 0, name.as_ptr(), format) };
            assert_eq!(observed, 0);
        }

        /// Whether `wanted` accepts an event within 100 waits of up to 1 s each.
        fn waits_for(&self, mut wanted: impl FnMut(&libmpv2_sys::mpv_event) -> bool) -> bool {
            // Bound to a name for the same reason as `mpv_wait_event` in `next_raw_event`.
            let wait_up_to = libmpv2_sys::mpv_wait_event;
            (0..100).any(|_| {
                // SAFETY: only this thread waits on the client, and `wanted` reads the event
                // before the next wait frees it.
                wanted(unsafe { &*wait_up_to(self.0, 1.0) })
            })
        }
    }

    impl Drop for OtherClient {
        fn drop(&mut self) {
            // SAFETY: the client was created in `OtherClient::of`, and nothing uses it after this.
            unsafe { libmpv2_sys::mpv_destroy(self.0) };
        }
    }

    /// The property change `event` carries, `None` for any other event.
    fn raw_property_change(
        event: &libmpv2_sys::mpv_event,
    ) -> Option<&libmpv2_sys::mpv_event_property> {
        (event.event_id == libmpv2_sys::mpv_event_id_MPV_EVENT_PROPERTY_CHANGE).then(|| {
            // SAFETY: a property change's data is an `mpv_event_property`, valid as long as the
            // event.
            unsafe { &*event.data.cast::<libmpv2_sys::mpv_event_property>() }
        })
    }

    /// The value `event` gives property `name`, observed as `MPV_FORMAT_DOUBLE`, `None` for any
    /// other event and while the property has no value.
    fn double_change(event: &libmpv2_sys::mpv_event, name: &CStr) -> Option<f64> {
        let property = raw_property_change(event)?;
        // SAFETY: mpv gives each property change a NUL-terminated name, and a
        // `MPV_FORMAT_DOUBLE` value is one `f64`.
        unsafe {
            (CStr::from_ptr(property.name) == name
                && property.format == libmpv2_sys::mpv_format_MPV_FORMAT_DOUBLE)
                .then(|| *property.data.cast::<f64>())
        }
    }

    /// Waits on a second mpv client until the loaded file reaches its end, so `player`'s own
    /// events stay queued for its next `poll`.
    fn wait_for_the_end_of_the_file(player: &Player) {
        let client = OtherClient::of(player);
        client.observe(c"eof-reached", libmpv2_sys::mpv_format_MPV_FORMAT_FLAG);
        let reached = client.waits_for(|event| {
            raw_property_change(event).is_some_and(|property| {
                property.format == libmpv2_sys::mpv_format_MPV_FORMAT_FLAG
                    // SAFETY: a `MPV_FORMAT_FLAG` value is one `int`.
                    && unsafe { *property.data.cast::<c_int>() } != 0
            })
        });
        assert!(reached, "the file did not end");
    }

    #[test]
    fn poll_gives_the_end_of_a_file_after_its_position_and_duration() {
        let mut player = test_player();
        player.mpv.set_property("ao", "null").unwrap();
        player
            .apply(&Command::Play("av://lavfi:anullsrc=d=0.1".into(), None))
            .unwrap();
        start_of_the_next_loaded_file(&player);
        wait_for_the_end_of_the_file(&player);
        let events = player.poll();
        let position = events
            .iter()
            .rposition(|event| matches!(event, PlayerEvent::Position(Some(_))));
        let duration = events
            .iter()
            .rposition(|event| matches!(event, PlayerEvent::Duration(Some(_))));
        let ended = events.iter().position(|event| *event == PlayerEvent::Ended);
        assert!(
            position.is_some() && duration.is_some(),
            "no position or no duration in {events:?}"
        );
        assert!(
            ended > position.max(duration),
            "the end before a time in {events:?}"
        );
    }

    #[test]
    fn a_poll_gives_the_duration_before_the_first_frame() {
        let mut player = test_player();
        player.mpv.set_property("ao", "null").unwrap();
        // A lavfi duration grows with each packet read, and a poll withholds a value marked
        // changed since mpv last read it, so mpv reads all 10 s ahead to settle the duration.
        player
            .mpv
            .set_property("demuxer-readahead-secs", 20)
            .unwrap();
        let client = OtherClient::of(&player);
        client.observe(c"duration", libmpv2_sys::mpv_format_MPV_FORMAT_DOUBLE);
        client.observe(c"time-pos", libmpv2_sys::mpv_format_MPV_FORMAT_DOUBLE);
        player
            .apply(&Command::Play("av://lavfi:anullsrc=d=10".into(), None))
            .unwrap();
        start_of_the_next_loaded_file(&player);
        let (mut restarted, mut settled) = (false, false);
        let played_on_after_both = client.waits_for(|event| {
            let played_on = restarted
                && settled
                && double_change(event, c"time-pos").is_some_and(|position| position > 0.0);
            restarted |= event.event_id == libmpv2_sys::mpv_event_id_MPV_EVENT_PLAYBACK_RESTART;
            settled |= double_change(event, c"duration").is_some_and(|duration| duration > 9.0);
            played_on
        });
        assert!(
            played_on_after_both,
            "no first frame, whole duration and later position"
        );
        let events = player.poll();
        let duration = events
            .iter()
            .position(|event| matches!(event, PlayerEvent::Duration(Some(_))));
        let started = events
            .iter()
            .position(|event| *event == PlayerEvent::Started);
        assert!(
            duration.is_some() && started.is_some(),
            "no duration or no first frame in {events:?}"
        );
        assert!(
            duration < started,
            "the first frame before the duration in {events:?}"
        );
    }

    /// Polls `player` until it gives `PlayerEvent::Started`, waiting on `client` between polls,
    /// and returns every event it gave.
    fn events_up_to_the_first_frame(player: &mut Player, client: &OtherClient) -> Vec<PlayerEvent> {
        let mut events = Vec::new();
        for _ in 0..100 {
            events.extend(player.poll());
            if events.contains(&PlayerEvent::Started) {
                return events;
            }
            client.waits_for(|_| true);
        }
        panic!("no first frame in {events:?}");
    }

    #[test]
    fn a_play_over_a_playing_file_gives_its_times_and_first_frame() {
        let folder = tempfile::tempdir().unwrap();
        let sound = folder.path().join("silence.wav");
        std::fs::write(&sound, silent_wav(10)).unwrap();
        let mut player = test_player();
        player.mpv.set_property("ao", "null").unwrap();
        let client = OtherClient::of(&player);
        let play = Command::Play(sound, None);
        player.apply(&play).unwrap();
        events_up_to_the_first_frame(&mut player, &client);
        player.apply(&play).unwrap();
        let second = events_up_to_the_first_frame(&mut player, &client);
        let has = |wanted: fn(&PlayerEvent) -> bool| second.iter().any(wanted);
        assert!(
            has(|event| matches!(event, PlayerEvent::Duration(Some(_))))
                && has(|event| matches!(event, PlayerEvent::Position(Some(_)))),
            "no duration or no position in {second:?}"
        );
    }

    #[test]
    fn poll_reports_a_seek_with_nothing_loaded_as_command_failed() {
        let mut player = test_player();
        player.apply(&Command::Seek(10)).unwrap();
        wait_for_replies(&player);
        assert!(
            player
                .poll()
                .contains(&PlayerEvent::CommandFailed(mpv_error_text(
                    libmpv2_sys::mpv_error_MPV_ERROR_COMMAND
                )))
        );
    }
}
