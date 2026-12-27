//! The session report: its line format, its folder and the values it records.

use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use thiserror::Error;

use crate::app::HintLine;
use crate::segments::{Span, Summary};
use crate::tracks::{self, Track, TracksPlaying};

const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

const REPORT_FILE: &str = "session-report.txt";
/// The player log beside the session report.
pub const MPV_LOG_FILE: &str = "mpv.log";
const FLUSH_TIMEOUT: Duration = Duration::from_millis(500);

const PROC_SELF_STAT: &str = "/proc/self/stat";
const CLOCK_TICKS_PER_SECOND: f64 = 100.0;
const MIN_CPU_WINDOW: Duration = Duration::from_millis(500);
const CPU_SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
const UNKNOWN_PERMILLE: u32 = u32::MAX;
const NANOS_PER_MILLI: f64 = 1_000_000.0;
const UNKNOWN: &str = "unknown";
const NOT_PLAYING_ID: &str = "no";
const NOT_PLAYING: &str = "none";
const NO_SEGMENT: &str = "none";
const NO_TRACK_ROW: &str = "None";
const AUTO_LINE_INTERVAL: Duration = Duration::from_secs(15);

const REPORTED_ENV_VARS: [&str; 6] = [
    "XDG_SESSION_TYPE",
    "XDG_CURRENT_DESKTOP",
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "GAMESCOPE_WAYLAND_DISPLAY",
    "FLATPAK_ID",
];

/// Formats one report line: `HH:MM:SS UTC  <label>: key=value key=value ...`.
#[must_use]
fn format_line<K: AsRef<str>, V: AsRef<str>>(
    unix_secs: u64,
    label: &str,
    fields: &[(K, V)],
) -> String {
    let secs_of_day = unix_secs % SECONDS_PER_DAY;
    let mut line = format!(
        "{:02}:{:02}:{:02} UTC  {label}:",
        secs_of_day / 3600,
        secs_of_day / 60 % 60,
        secs_of_day % 60
    );
    for (key, value) in fields {
        let key = key.as_ref();
        let value: String = value
            .as_ref()
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        if value.contains(' ') {
            line.push_str(&format!(" {key}=\"{value}\""));
        } else {
            line.push_str(&format!(" {key}={value}"));
        }
    }
    line
}

/// The report folder: `$XDG_DATA_HOME/shuriken`, else `$HOME/.local/share/shuriken`.
#[must_use]
fn data_dir_from(lookup: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let non_empty = |name: &str| lookup(name).filter(|value| !value.is_empty());
    if let Some(data_home) = non_empty("XDG_DATA_HOME") {
        return Some(PathBuf::from(data_home).join("shuriken"));
    }
    non_empty("HOME").map(|home| PathBuf::from(home).join(".local/share/shuriken"))
}

/// The report folder for this process's environment.
#[must_use]
pub fn data_dir() -> Option<PathBuf> {
    data_dir_from(|name| env::var_os(name))
}

/// The environment variables the `env:` line records, each `unset` when missing.
#[must_use]
pub fn env_fields(lookup: impl Fn(&str) -> Option<OsString>) -> Vec<(&'static str, String)> {
    REPORTED_ENV_VARS
        .iter()
        .map(|&name| {
            let value = lookup(name).map_or_else(
                || "unset".to_owned(),
                |value| value.to_string_lossy().into_owned(),
            );
            (name, value)
        })
        .collect()
}

/// The session report. Lines go to a writer thread, so no caller waits on the disk.
#[derive(Debug, Clone)]
pub struct Report {
    sender: mpsc::Sender<WriterMessage>,
}

#[derive(Debug)]
enum WriterMessage {
    Line(String),
    Error { text: String, line: String },
    Flush(mpsc::Sender<()>),
}

#[derive(Debug, Error)]
enum ReportError {
    #[error("no folder for the session report: XDG_DATA_HOME and HOME are unset")]
    NoFolder,
    #[error("{}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
}

impl ReportError {
    fn io(path: &Path, source: io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

impl Report {
    /// Replaces `session-report.txt` and `mpv.log` in `folder`, creating the folder first.
    ///
    /// Without a folder, or when a file cannot be written, errors still reach stderr.
    #[must_use]
    pub fn create(folder: Option<&Path>) -> Self {
        Self::create_with(folder, io::stderr())
    }

    fn create_with(folder: Option<&Path>, stderr: impl Write + Send + 'static) -> Self {
        let mut writer = ReportWriter::open(folder, stderr);
        let (sender, receiver) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("report".to_owned())
            .spawn(move || {
                for message in receiver {
                    writer.handle(message);
                }
            });
        if let Err(error) = spawned {
            eprintln!("Error: session report writer: {error}");
        }
        Self { sender }
    }

    /// Writes `<label>: key=value ...` with the current time.
    pub fn line<K: AsRef<str>, V: AsRef<str>>(&self, label: &str, fields: &[(K, V)]) {
        let line = format_line(now_unix_secs(), label, fields);
        let _ = self.sender.send(WriterMessage::Line(line));
    }

    /// Prints `Error: <text>` to stderr and writes an `error` line with key `message`.
    pub fn error(&self, text: &str) {
        let line = format_line(now_unix_secs(), "error", &[("message", text)]);
        let message = WriterMessage::Error {
            text: text.to_owned(),
            line,
        };
        if self.sender.send(message).is_err() {
            eprintln!("Error: {text}");
        }
    }

    /// Waits up to 500 ms for the writer to handle everything sent before this call.
    pub fn flush(&self) {
        let (done, finished) = mpsc::channel();
        if self.sender.send(WriterMessage::Flush(done)).is_ok() {
            let _ = finished.recv_timeout(FLUSH_TIMEOUT);
        }
    }
}

/// Flushes `report` and returns every line of the session report in `folder`.
#[cfg(test)]
pub(crate) fn lines_after_flush(report: &Report, folder: &Path) -> Vec<String> {
    report.flush();
    fs::read_to_string(folder.join(REPORT_FILE))
        .expect("the report reads")
        .lines()
        .map(str::to_owned)
        .collect()
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since_epoch| since_epoch.as_secs())
}

#[derive(Debug)]
struct ReportWriter<E> {
    report: Option<(PathBuf, File)>,
    stderr: E,
    failure_reported: bool,
}

impl<E: Write> ReportWriter<E> {
    fn open(folder: Option<&Path>, stderr: E) -> Self {
        let mut writer = Self {
            report: None,
            stderr,
            failure_reported: false,
        };
        match folder {
            Some(folder) => writer.create_files(folder),
            None => writer.report_failure(&ReportError::NoFolder),
        }
        writer
    }

    fn create_files(&mut self, folder: &Path) {
        if let Err(source) = fs::create_dir_all(folder) {
            self.report_failure(&ReportError::io(folder, source));
            return;
        }
        let report = folder.join(REPORT_FILE);
        match File::create(&report) {
            Ok(file) => self.report = Some((report, file)),
            Err(source) => self.report_failure(&ReportError::io(&report, source)),
        }
        let mpv_log = folder.join(MPV_LOG_FILE);
        if let Err(source) = File::create(&mpv_log) {
            self.report_failure(&ReportError::io(&mpv_log, source));
        }
    }

    fn handle(&mut self, message: WriterMessage) {
        match message {
            WriterMessage::Line(line) => self.write(&line),
            WriterMessage::Error { text, line } => {
                let _ = writeln!(self.stderr, "Error: {text}");
                self.write(&line);
            }
            WriterMessage::Flush(done) => {
                let _ = done.send(());
            }
        }
    }

    fn write(&mut self, line: &str) {
        let Some((path, file)) = &mut self.report else {
            return;
        };
        let written = file
            .write_all(format!("{line}\n").as_bytes())
            .and_then(|()| file.flush());
        if let Err(source) = written {
            let failure = ReportError::io(path, source);
            self.report_failure(&failure);
        }
    }

    fn report_failure(&mut self, failure: &ReportError) {
        if !self.failure_reported {
            self.failure_reported = true;
            let _ = writeln!(self.stderr, "Error: {failure}");
        }
    }
}

/// The latest CPU sample in tenths of a percent of one core; `u32::MAX` until one exists.
static CPU_PERMILLE: AtomicU32 = AtomicU32::new(UNKNOWN_PERMILLE);

/// The latest CPU sample as a percent of one core, or `None` before the first one.
#[must_use]
pub fn cpu_percent() -> Option<f64> {
    percent_from_permille(CPU_PERMILLE.load(Ordering::Relaxed))
}

/// Starts the `cpu` thread, which updates `CPU_PERMILLE` every second.
pub fn spawn_cpu_sampler() -> io::Result<()> {
    let start = Instant::now();
    let mut meter = CpuMeter::new(read_cpu_ticks().unwrap_or(0));
    thread::Builder::new()
        .name("cpu".to_owned())
        .spawn(move || {
            loop {
                thread::sleep(CPU_SAMPLE_INTERVAL);
                let percent =
                    read_cpu_ticks().and_then(|ticks| meter.sample(start.elapsed(), ticks));
                let permille = percent.map_or(UNKNOWN_PERMILLE, permille_from_percent);
                CPU_PERMILLE.store(permille, Ordering::Relaxed);
            }
        })
        .map(drop)
}

fn read_cpu_ticks() -> Option<u64> {
    parse_cpu_ticks(&fs::read_to_string(PROC_SELF_STAT).ok()?)
}

/// Sums `utime` and `stime`, fields 14 and 15 of `/proc/self/stat`.
fn parse_cpu_ticks(stat: &str) -> Option<u64> {
    let (_, after_command) = stat.rsplit_once(')')?;
    let mut fields_from_state = after_command.split_whitespace().skip(11);
    let utime: u64 = fields_from_state.next()?.parse().ok()?;
    let stime: u64 = fields_from_state.next()?.parse().ok()?;
    Some(utime + stime)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounds to the nearest permille; NaN and too large clamp to u32::MAX - 1, negatives to 0"
)]
fn permille_from_percent(percent: f64) -> u32 {
    (percent * 10.0)
        .round()
        .min(f64::from(UNKNOWN_PERMILLE - 1)) as u32
}

#[expect(
    clippy::cast_precision_loss,
    reason = "exact up to 2^53; past it rounds to the nearest f64"
)]
fn count_f64(count: u64) -> f64 {
    count as f64
}

fn percent_from_permille(permille: u32) -> Option<f64> {
    (permille != UNKNOWN_PERMILLE).then(|| f64::from(permille) / 10.0)
}

/// CPU use as a percent of one core, over windows of at least 0.5 s.
#[derive(Debug)]
struct CpuMeter {
    accepted_at: Duration,
    accepted_ticks: u64,
    percent: Option<f64>,
}

impl CpuMeter {
    /// Starts measuring from `ticks` of CPU time at time zero.
    #[must_use]
    fn new(ticks: u64) -> Self {
        Self {
            accepted_at: Duration::ZERO,
            accepted_ticks: ticks,
            percent: None,
        }
    }

    /// Measures since the last accepted sample, or returns the previous value for a window under 0.5 s.
    fn sample(&mut self, since_start: Duration, ticks: u64) -> Option<f64> {
        let window = since_start.saturating_sub(self.accepted_at);
        if window < MIN_CPU_WINDOW {
            return self.percent;
        }
        let busy_ticks = count_f64(ticks.saturating_sub(self.accepted_ticks));
        self.percent = Some(busy_ticks * 100.0 / (CLOCK_TICKS_PER_SECOND * window.as_secs_f64()));
        self.accepted_at = since_start;
        self.accepted_ticks = ticks;
        self.percent
    }
}

/// Event-loop timer runs since the last `take_rates`.
static TICKS: AtomicU64 = AtomicU64::new(0);
/// Rendered frames since the last `take_rates`.
static RENDERS: AtomicU64 = AtomicU64::new(0);
/// Total render time in nanoseconds since the last `take_rates`.
static RENDER_NANOS: AtomicU64 = AtomicU64::new(0);
/// Longest render time in nanoseconds since the last `take_rates`.
static MAX_RENDER_NANOS: AtomicU64 = AtomicU64::new(0);
/// Frames in which Slint drew its own items after mpv's render, since the last `take_rates`.
static UI_RENDERS: AtomicU64 = AtomicU64::new(0);
/// Total time of Slint's drawing after mpv's render in nanoseconds since the last `take_rates`.
static UI_RENDER_NANOS: AtomicU64 = AtomicU64::new(0);
/// Longest time of Slint's drawing after mpv's render in nanoseconds since the last `take_rates`.
static MAX_UI_RENDER_NANOS: AtomicU64 = AtomicU64::new(0);

/// Counts one run of the event-loop timer.
pub fn record_tick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

/// Counts one rendered frame and the time it took.
pub fn record_render(duration: Duration) {
    record_time(&RENDERS, &RENDER_NANOS, &MAX_RENDER_NANOS, duration);
}

/// Counts one frame in which Slint drew its own items after mpv's render, and the time that took
/// (`specs/006-playback-overlays.md`, NFR-1).
pub fn record_ui_render(duration: Duration) {
    record_time(
        &UI_RENDERS,
        &UI_RENDER_NANOS,
        &MAX_UI_RENDER_NANOS,
        duration,
    );
}

fn record_time(count: &AtomicU64, total_nanos: &AtomicU64, max_nanos: &AtomicU64, time: Duration) {
    let nanos = u64::try_from(time.as_nanos()).unwrap_or(u64::MAX);
    total_nanos.fetch_add(nanos, Ordering::Relaxed);
    max_nanos.fetch_max(nanos, Ordering::Relaxed);
    count.fetch_add(1, Ordering::Relaxed);
}

/// How many draws of one kind one window timed, with their total and longest time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct DrawTimes {
    count: u64,
    total_nanos: u64,
    max_nanos: u64,
}

impl DrawTimes {
    /// Reads the counters of one kind of draw, resetting each to zero.
    fn take(count: &AtomicU64, total_nanos: &AtomicU64, max_nanos: &AtomicU64) -> Self {
        Self {
            count: count.swap(0, Ordering::Relaxed),
            total_nanos: total_nanos.swap(0, Ordering::Relaxed),
            max_nanos: max_nanos.swap(0, Ordering::Relaxed),
        }
    }

    fn avg_ms(self) -> Option<f64> {
        (self.count > 0)
            .then(|| count_f64(self.total_nanos) / count_f64(self.count) / NANOS_PER_MILLI)
    }

    fn max_ms(self) -> Option<f64> {
        (self.count > 0).then(|| count_f64(self.max_nanos) / NANOS_PER_MILLI)
    }
}

/// UI tick and render rates over one window, with the times of mpv's renders and of Slint's
/// drawing after them; a time is `None` when the window timed no draw of its kind.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rates {
    pub ui_ticks_per_s: f64,
    pub renders_per_s: f64,
    pub avg_render_ms: Option<f64>,
    pub max_render_ms: Option<f64>,
    pub avg_ui_render_ms: Option<f64>,
    pub max_ui_render_ms: Option<f64>,
}

/// The rates over `window` since the last call, resetting every counter to zero.
#[must_use]
pub fn take_rates(window: Duration) -> Rates {
    rates_from(
        TICKS.swap(0, Ordering::Relaxed),
        DrawTimes::take(&RENDERS, &RENDER_NANOS, &MAX_RENDER_NANOS),
        DrawTimes::take(&UI_RENDERS, &UI_RENDER_NANOS, &MAX_UI_RENDER_NANOS),
        window,
    )
}

fn rates_from(ticks: u64, renders: DrawTimes, ui_renders: DrawTimes, window: Duration) -> Rates {
    let per_second = |count: u64| {
        if window.is_zero() {
            0.0
        } else {
            count_f64(count) / window.as_secs_f64()
        }
    };
    Rates {
        ui_ticks_per_s: per_second(ticks),
        renders_per_s: per_second(renders.count),
        avg_render_ms: renders.avg_ms(),
        max_render_ms: renders.max_ms(),
        avg_ui_render_ms: ui_renders.avg_ms(),
        max_ui_render_ms: ui_renders.max_ms(),
    }
}

/// The latest observed playback values; `None` until mpv reports one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaybackStats {
    pub codec: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub pixfmt: Option<String>,
    pub hwdec: Option<String>,
    pub fps: Option<f64>,
    pub dropped_vo: Option<i64>,
    pub dropped_decoder: Option<i64>,
    pub mistimed: Option<i64>,
    pub delayed: Option<i64>,
}

/// One measurement for a playback report line.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub stats: PlaybackStats,
    pub cpu_percent: Option<f64>,
    pub rates: Rates,
    pub last_input: String,
    pub gamepad: String,
}

/// When the next playback `auto` line is due; empty while nothing plays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlaybackLines {
    next_auto: Option<Duration>,
}

impl PlaybackLines {
    /// Schedules the first `auto` line 15 s after `now`.
    pub fn start(&mut self, now: Duration) {
        self.next_auto = Some(now + AUTO_LINE_INTERVAL);
    }

    /// Whether an `auto` line is due at `now`; each `true` moves the next one 15 s on.
    #[must_use]
    pub fn auto_due(&mut self, now: Duration) -> bool {
        let Some(due) = self.next_auto else {
            return false;
        };
        if now < due {
            return false;
        }
        self.next_auto = Some(due + AUTO_LINE_INTERVAL);
        true
    }

    /// Clears the schedule; `true` when one existed, so a `stop` line is due.
    #[must_use]
    pub fn stop(&mut self) -> bool {
        self.next_auto.take().is_some()
    }
}

/// The FR-19 playback keys in order, then `max_render_ms`, `avg_ui_render_ms` and
/// `max_ui_render_ms`, with `unknown` for missing values.
#[must_use]
pub fn playback_fields(sample: &Sample) -> Vec<(&'static str, String)> {
    let stats = &sample.stats;
    let rates = &sample.rates;
    vec![
        ("codec", known(stats.codec.as_deref())),
        ("resolution", resolution(stats)),
        ("pixfmt", known(stats.pixfmt.as_deref())),
        ("hwdec", known(stats.hwdec.as_deref())),
        ("fps", decimals(stats.fps, 2)),
        ("dropped(vo)", known(stats.dropped_vo)),
        ("dropped(decoder)", known(stats.dropped_decoder)),
        ("mistimed", known(stats.mistimed)),
        ("delayed", known(stats.delayed)),
        ("cpu", decimals(sample.cpu_percent, 1)),
        ("ui_ticks/s", decimals(Some(rates.ui_ticks_per_s), 0)),
        ("renders/s", decimals(Some(rates.renders_per_s), 1)),
        ("avg_render_ms", decimals(rates.avg_render_ms, 2)),
        ("last_input", sample.last_input.clone()),
        ("gamepad", sample.gamepad.clone()),
        ("max_render_ms", decimals(rates.max_render_ms, 2)),
        ("avg_ui_render_ms", decimals(rates.avg_ui_render_ms, 2)),
        ("max_ui_render_ms", decimals(rates.max_ui_render_ms, 2)),
    ]
}

/// The FR-9 `tracks` keys in order; a kind that does not play gives `no`, then `none`.
#[must_use]
pub fn tracks_fields(playing: &TracksPlaying) -> Vec<(&'static str, String)> {
    let audio = playing.audio.as_ref();
    let sub = playing.sub.as_ref();
    vec![
        ("rule", playing.rule.as_str().to_owned()),
        ("audio", playing_id(audio)),
        (
            "audio_lang",
            of_playing(audio, |track| track.lang.as_deref()),
        ),
        (
            "audio_codec",
            of_playing(audio, |track| track.codec.as_deref()),
        ),
        ("audio_channels", of_playing(audio, |track| track.channels)),
        ("sub", playing_id(sub)),
        ("sub_lang", of_playing(sub, |track| track.lang.as_deref())),
        ("sub_title", of_playing(sub, |track| track.title.as_deref())),
        (
            "sub_external",
            of_playing(sub, |track| Some(yes_no(track.external))),
        ),
    ]
}

pub(crate) fn playing_id(track: Option<&Track>) -> String {
    track.map_or_else(|| NOT_PLAYING_ID.to_owned(), |track| track.id.to_string())
}

fn of_playing<'a, T: std::fmt::Display>(
    track: Option<&'a Track>,
    value: impl Fn(&'a Track) -> Option<T>,
) -> String {
    track.map_or_else(|| NOT_PLAYING.to_owned(), |track| known(value(track)))
}

/// The FR-19 `progress` keys in order, for the line written once the store is read.
#[must_use]
pub fn progress_load_fields(
    entries: usize,
    load_ms: u64,
    status: &str,
) -> Vec<(&'static str, String)> {
    vec![
        ("entries", entries.to_string()),
        ("load_ms", load_ms.to_string()),
        ("status", status.to_owned()),
    ]
}

/// The FR-20 `progress` keys in order, for the line written when an episode stops, with whole
/// seconds and `unknown` for a position or duration that mpv never reported.
#[must_use]
pub fn progress_stop_fields(
    watched: bool,
    unfinished: bool,
    position: Option<u32>,
    duration: Option<u32>,
) -> Vec<(&'static str, String)> {
    vec![
        ("watched", yes_no(watched).to_owned()),
        ("unfinished", yes_no(unfinished).to_owned()),
        ("position", known(position)),
        ("duration", known(duration)),
    ]
}

/// The FR-21 `progress` key for the line written when a card is marked: `mark=watched` when the
/// card became watched, else `mark=unwatched`.
#[must_use]
pub fn progress_mark_fields(watched: bool) -> Vec<(&'static str, String)> {
    let mark = if watched { "watched" } else { "unwatched" };
    vec![("mark", mark.to_owned())]
}

/// The `player` keys of the line written once `player.json` is read
/// (`specs/012-natural-controls.md`, FR-18): the level, then how the file read.
#[must_use]
pub fn player_volume_fields(volume: u32, status: &str) -> Vec<(&'static str, String)> {
    vec![
        ("volume", volume.to_string()),
        ("status", status.to_owned()),
    ]
}

/// The `segments` keys in order (`specs/019-skip-hints.md`, FR-20): `none` for a segment the
/// file has none of, and the inner credits ranges joined with `,`.
#[must_use]
pub fn segments_fields(summary: &Summary) -> Vec<(&'static str, String)> {
    vec![
        ("chapters", summary.chapters.to_string()),
        ("recap", ranges(summary.recap.as_slice())),
        ("intro", ranges(summary.intro.as_slice())),
        ("credits", ranges(&summary.credits)),
        (
            "end",
            summary
                .end
                .map_or_else(|| NO_SEGMENT.to_owned(), |end| end.to_string()),
        ),
        ("end_source", summary.end_source.as_str().to_owned()),
    ]
}

/// The `hint` keys in order (`specs/019-skip-hints.md`, FR-21), each time in seconds to a
/// hundredth.
#[must_use]
pub fn hint_fields(line: &HintLine) -> Vec<(&'static str, String)> {
    vec![
        ("kind", line.kind.as_str().to_owned()),
        ("action", line.action.as_str().to_owned()),
        ("start", seconds(line.start)),
        ("end", seconds(line.end)),
        ("position", seconds(line.position)),
    ]
}

fn ranges(spans: &[Span]) -> String {
    if spans.is_empty() {
        return NO_SEGMENT.to_owned();
    }
    let ranges: Vec<String> = spans
        .iter()
        .map(|span| format!("{}-{}", span.start, span.end))
        .collect();
    ranges.join(",")
}

fn seconds(time: Duration) -> String {
    decimals(Some(time.as_secs_f64()), 2)
}

/// The `app` keys of the first report line (`rules/diagnostics.md`, RULE-003): the devel
/// version when the build has one (`specs/014-devel-channel.md`, FR-9), otherwise the package
/// version.
#[must_use]
pub fn app_fields(package: &str, devel: Option<&str>) -> Vec<(&'static str, String)> {
    let version = devel.filter(|devel| !devel.is_empty()).unwrap_or(package);
    vec![("version", version.to_owned())]
}

/// The info panel's label and value rows (`specs/012-natural-controls.md`, FR-9), in order,
/// from the same values as the report, with the file name last; `tracks` is `None` before the
/// file's tracks are known.
#[must_use]
pub fn info_rows(
    file_name: &str,
    display: &str,
    stats: &PlaybackStats,
    cpu_percent: Option<f64>,
    tracks: Option<&TracksPlaying>,
) -> Vec<(&'static str, String)> {
    vec![
        ("Hardware decoding", known(stats.hwdec.as_deref())),
        (
            "Video format",
            format!(
                "{} {} {}",
                known(stats.codec.as_deref()),
                resolution(stats),
                known(stats.pixfmt.as_deref())
            ),
        ),
        ("Frame rate", with_unit(stats.fps, 2, " fps")),
        ("Audio", audio_row(tracks)),
        ("Subtitles", subtitles_row(tracks)),
        (
            "Dropped frames",
            format!(
                "{} (vo) {} (decoder)",
                known(stats.dropped_vo),
                known(stats.dropped_decoder)
            ),
        ),
        ("CPU", with_unit(cpu_percent, 1, "%")),
        ("Display", display.to_owned()),
        ("File", file_name.to_owned()),
    ]
}

fn audio_row(tracks: Option<&TracksPlaying>) -> String {
    track_row(
        tracks,
        |playing| playing.audio.as_ref(),
        |track| {
            vec![
                track.lang.as_deref().map(tracks::language_name),
                track.codec.as_deref().map(str::to_uppercase),
                track.channels.map(channel_layout),
            ]
        },
    )
}

fn subtitles_row(tracks: Option<&TracksPlaying>) -> String {
    track_row(
        tracks,
        |playing| playing.sub.as_ref(),
        |track| {
            vec![
                track.lang.as_deref().map(tracks::language_name),
                track.title.clone(),
            ]
        },
    )
}

/// The known `parts` of the playing track of one kind, `None` when that kind does not play, and
/// `unknown` when the tracks or every part are unknown.
fn track_row(
    tracks: Option<&TracksPlaying>,
    of_kind: impl Fn(&TracksPlaying) -> Option<&Track>,
    parts: impl Fn(&Track) -> Vec<Option<String>>,
) -> String {
    let Some(playing) = tracks else {
        return UNKNOWN.to_owned();
    };
    let Some(track) = of_kind(playing) else {
        return NO_TRACK_ROW.to_owned();
    };
    let known_parts: Vec<String> = parts(track).into_iter().flatten().collect();
    if known_parts.is_empty() {
        UNKNOWN.to_owned()
    } else {
        known_parts.join(tracks::PART_SEPARATOR)
    }
}

fn channel_layout(channels: i64) -> String {
    match channels {
        1 => "1.0".to_owned(),
        2 => "2.0".to_owned(),
        6 => "5.1".to_owned(),
        8 => "7.1".to_owned(),
        other => format!("{other} ch"),
    }
}

pub(crate) fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn known<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| UNKNOWN.to_owned(), |value| value.to_string())
}

pub(crate) fn decimals(value: Option<f64>, places: usize) -> String {
    with_unit(value, places, "")
}

fn with_unit(value: Option<f64>, places: usize, unit: &str) -> String {
    value.map_or_else(
        || UNKNOWN.to_owned(),
        |value| format!("{value:.places$}{unit}"),
    )
}

fn resolution(stats: &PlaybackStats) -> String {
    match (stats.width, stats.height) {
        (Some(width), Some(height)) => format!("{width}x{height}"),
        _ => UNKNOWN.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{HintAction, HintKind};
    use crate::segments::EndSource;
    use crate::tracks::{Rule, TrackKind};
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone, Default)]
    struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

    impl SharedBuffer {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    impl Write for SharedBuffer {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn lines_without_time(report: &Path) -> Vec<String> {
        fs::read_to_string(report)
            .unwrap()
            .lines()
            .map(|line| {
                let (time, rest) = line.split_once("  ").unwrap();
                assert!(time.ends_with(" UTC"), "line without a time: {line}");
                rest.to_owned()
            })
            .collect()
    }

    fn lookup_in(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        move |name| {
            vars.iter()
                .find(|(var, _)| var == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    #[test]
    fn line_has_utc_time_label_and_fields_with_spaced_values_quoted() {
        let line = format_line(65, "auto", &[("codec", "hevc"), ("title", "A B")]);
        assert_eq!(line, "00:01:05 UTC  auto: codec=hevc title=\"A B\"");
    }

    #[test]
    fn line_time_is_the_time_of_day() {
        let line = format_line(
            3 * SECONDS_PER_DAY + 22 * 3600 + 36 * 60 + 9,
            "stop",
            &[("cpu", "12")],
        );
        assert_eq!(line, "22:36:09 UTC  stop: cpu=12");
    }

    #[test]
    fn line_without_fields_ends_after_the_label() {
        let line = format_line(0, "startup", &[] as &[(&str, &str)]);
        assert_eq!(line, "00:00:00 UTC  startup:");
    }

    #[test]
    fn data_dir_is_under_xdg_data_home_when_set() {
        let lookup = lookup_in(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/me")]);
        assert_eq!(data_dir_from(lookup), Some(PathBuf::from("/data/shuriken")));
    }

    #[test]
    fn data_dir_falls_back_to_home_when_xdg_data_home_is_unset() {
        let lookup = lookup_in(&[("HOME", "/home/me")]);
        assert_eq!(
            data_dir_from(lookup),
            Some(PathBuf::from("/home/me/.local/share/shuriken"))
        );
    }

    #[test]
    fn data_dir_falls_back_to_home_when_xdg_data_home_is_empty() {
        let lookup = lookup_in(&[("XDG_DATA_HOME", ""), ("HOME", "/home/me")]);
        assert_eq!(
            data_dir_from(lookup),
            Some(PathBuf::from("/home/me/.local/share/shuriken"))
        );
    }

    #[test]
    fn data_dir_is_none_without_xdg_data_home_or_home() {
        assert_eq!(data_dir_from(lookup_in(&[])), None);
    }

    #[test]
    fn data_dir_is_none_when_home_is_empty() {
        assert_eq!(data_dir_from(lookup_in(&[("HOME", "")])), None);
    }

    #[test]
    fn env_fields_lists_the_six_variables_with_unset_when_missing() {
        let lookup = lookup_in(&[
            ("XDG_SESSION_TYPE", "wayland"),
            ("WAYLAND_DISPLAY", "gamescope-0"),
            ("FLATPAK_ID", ""),
        ]);
        assert_eq!(
            env_fields(lookup),
            vec![
                ("XDG_SESSION_TYPE", "wayland".to_owned()),
                ("XDG_CURRENT_DESKTOP", "unset".to_owned()),
                ("WAYLAND_DISPLAY", "gamescope-0".to_owned()),
                ("DISPLAY", "unset".to_owned()),
                ("GAMESCOPE_WAYLAND_DISPLAY", "unset".to_owned()),
                ("FLATPAK_ID", String::new()),
            ]
        );
    }

    #[test]
    fn report_writes_lines_in_order_into_a_new_folder() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("data/shuriken");
        let report = Report::create_with(Some(&folder), SharedBuffer::default());
        report.line("app", &[("version", "0.1.0")]);
        report.error("first failure");
        report.line("scan", &[("files", "3"), ("errors", "0")]);
        report.flush();
        assert_eq!(
            lines_without_time(&folder.join(REPORT_FILE)),
            vec![
                "app: version=0.1.0",
                "error: message=\"first failure\"",
                "scan: files=3 errors=0",
            ]
        );
    }

    #[test]
    fn report_creates_an_empty_mpv_log() {
        let folder = tempfile::tempdir().unwrap();
        let report = Report::create_with(Some(folder.path()), SharedBuffer::default());
        report.line("app", &[("version", "0.1.0")]);
        report.flush();
        assert_eq!(fs::read(folder.path().join(MPV_LOG_FILE)).unwrap(), b"");
    }

    #[test]
    fn report_replaces_the_previous_run_files() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join(REPORT_FILE), "old report\n").unwrap();
        fs::write(folder.path().join(MPV_LOG_FILE), "old log\n").unwrap();
        let report = Report::create_with(Some(folder.path()), SharedBuffer::default());
        report.line("app", &[("version", "0.1.0")]);
        report.flush();
        assert_eq!(
            lines_without_time(&folder.path().join(REPORT_FILE)),
            vec!["app: version=0.1.0"]
        );
        assert_eq!(fs::read(folder.path().join(MPV_LOG_FILE)).unwrap(), b"");
    }

    #[test]
    fn report_error_writes_error_line() {
        let folder = tempfile::tempdir().unwrap();
        let report = Report::create_with(Some(folder.path()), SharedBuffer::default());
        report.error("/media: No such file or directory (os error 2)");
        report.flush();
        let text = fs::read_to_string(folder.path().join(REPORT_FILE)).unwrap();
        assert!(
            text.contains("error: message=\"/media: No such file or directory (os error 2)\""),
            "report: {text}"
        );
    }

    #[test]
    fn report_error_prints_error_to_stderr() {
        let folder = tempfile::tempdir().unwrap();
        let stderr = SharedBuffer::default();
        let report = Report::create_with(Some(folder.path()), stderr.clone());
        report.error("usage: shuriken <media-folder>");
        report.flush();
        assert_eq!(stderr.text(), "Error: usage: shuriken <media-folder>\n");
    }

    #[test]
    fn report_without_folder_prints_the_failure_and_errors_to_stderr() {
        let stderr = SharedBuffer::default();
        let report = Report::create_with(None, stderr.clone());
        report.line("app", &[("version", "0.1.0")]);
        report.error("first");
        report.error("second");
        report.flush();
        assert_eq!(
            stderr.text(),
            "Error: no folder for the session report: XDG_DATA_HOME and HOME are unset\n\
             Error: first\n\
             Error: second\n"
        );
    }

    #[test]
    fn report_folder_that_cannot_be_created_is_printed_to_stderr() {
        let root = tempfile::tempdir().unwrap();
        let blocker = root.path().join("file");
        fs::write(&blocker, "").unwrap();
        let folder = blocker.join("shuriken");
        let stderr = SharedBuffer::default();
        let report = Report::create_with(Some(&folder), stderr.clone());
        report.line("app", &[("version", "0.1.0")]);
        report.error("next");
        report.flush();
        let text = stderr.text();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "stderr: {text}");
        assert!(
            lines[0].starts_with(&format!("Error: {}: ", folder.display())),
            "stderr: {text}"
        );
        assert_eq!(lines[1], "Error: next");
    }

    #[test]
    fn report_write_failure_is_printed_once() {
        let folder = tempfile::tempdir().unwrap();
        let report_path = folder.path().join(REPORT_FILE);
        std::os::unix::fs::symlink("/dev/full", &report_path).unwrap();
        let stderr = SharedBuffer::default();
        let report = Report::create_with(Some(folder.path()), stderr.clone());
        report.line("app", &[("version", "0.1.0")]);
        report.line("env", &[("DISPLAY", "unset")]);
        report.flush();
        assert_eq!(
            stderr.text(),
            format!(
                "Error: {}: No space left on device (os error 28)\n",
                report_path.display()
            )
        );
    }

    #[test]
    fn cpu_ticks_sum_utime_and_stime_after_a_command_name_with_spaces_and_parens() {
        let stat = "4242 (my (odd) player) S 1 2 3 4 5 6 7 8 9 10 250 50 70 80 20 0";
        assert_eq!(parse_cpu_ticks(stat), Some(300));
    }

    #[test]
    fn cpu_ticks_are_none_when_stat_is_cut_short() {
        assert_eq!(
            parse_cpu_ticks("4242 (shuriken) S 1 2 3 4 5 6 7 8 9 10 250"),
            None
        );
    }

    #[test]
    fn cpu_ticks_are_read_from_this_process_stat() {
        assert!(read_cpu_ticks().is_some());
    }

    #[test]
    fn cpu_window_shorter_than_half_second_returns_previous_value() {
        let mut meter = CpuMeter::new(100);
        assert_eq!(meter.sample(Duration::from_millis(400), 140), None);
        assert_eq!(meter.sample(Duration::from_millis(500), 150), Some(100.0));
        assert_eq!(meter.sample(Duration::from_millis(900), 200), Some(100.0));
    }

    #[test]
    fn cpu_window_of_half_second_measures_percent_of_one_core() {
        let mut meter = CpuMeter::new(1000);
        assert_eq!(meter.sample(Duration::from_millis(500), 1010), Some(20.0));
    }

    #[test]
    fn cpu_window_starts_at_the_last_accepted_sample() {
        let mut meter = CpuMeter::new(100);
        meter.sample(Duration::from_millis(500), 150);
        meter.sample(Duration::from_millis(900), 200);
        assert_eq!(meter.sample(Duration::from_millis(1000), 210), Some(120.0));
    }

    #[test]
    fn cpu_permille_holds_tenths_of_a_percent_and_max_as_unknown() {
        assert_eq!(permille_from_percent(12.34), 123);
        assert_eq!(percent_from_permille(123), Some(12.3));
        assert_eq!(percent_from_permille(UNKNOWN_PERMILLE), None);
    }

    #[test]
    fn permille_from_percent_pins_every_input() {
        assert_eq!(permille_from_percent(12.36), 124);
        assert_eq!(permille_from_percent(f64::NAN), UNKNOWN_PERMILLE - 1);
        assert_eq!(permille_from_percent(f64::INFINITY), UNKNOWN_PERMILLE - 1);
        assert_eq!(permille_from_percent(-1.0), 0);
        assert_eq!(permille_from_percent(f64::NEG_INFINITY), 0);
    }

    fn draw_times(count: u64, total_nanos: u64, max_nanos: u64) -> DrawTimes {
        DrawTimes {
            count,
            total_nanos,
            max_nanos,
        }
    }

    #[test]
    fn count_f64_pins_every_input() {
        assert_eq!(count_f64(0), 0.0);
        assert_eq!(count_f64(u64::MAX), 18_446_744_073_709_551_616.0);
    }

    #[test]
    fn rates_from_averages_render_and_ui_render_time() {
        let rates = rates_from(
            250,
            draw_times(120, 60_000_000, 3_250_000),
            draw_times(100, 150_000_000, 7_500_000),
            Duration::from_secs(2),
        );
        assert_eq!(
            rates,
            Rates {
                ui_ticks_per_s: 125.0,
                renders_per_s: 60.0,
                avg_render_ms: Some(0.5),
                max_render_ms: Some(3.25),
                avg_ui_render_ms: Some(1.5),
                max_ui_render_ms: Some(7.5),
            }
        );
    }

    #[test]
    fn rates_from_window_without_renders_has_no_render_times() {
        let rates = rates_from(
            100,
            DrawTimes::default(),
            DrawTimes::default(),
            Duration::from_secs(1),
        );
        assert_eq!(
            rates,
            Rates {
                ui_ticks_per_s: 100.0,
                renders_per_s: 0.0,
                avg_render_ms: None,
                max_render_ms: None,
                avg_ui_render_ms: None,
                max_ui_render_ms: None,
            }
        );
    }

    #[test]
    fn rates_from_window_without_ui_renders_has_render_times_alone() {
        let rates = rates_from(
            100,
            draw_times(2, 4_000_000, 3_000_000),
            DrawTimes::default(),
            Duration::from_secs(1),
        );
        assert_eq!(
            (rates.avg_render_ms, rates.max_render_ms),
            (Some(2.0), Some(3.0))
        );
        assert_eq!(
            (rates.avg_ui_render_ms, rates.max_ui_render_ms),
            (None, None)
        );
    }

    #[test]
    fn rates_from_zero_length_window_has_zero_rates() {
        let rates = rates_from(
            5,
            draw_times(2, 4_000_000, 3_000_000),
            draw_times(2, 2_000_000, 1_500_000),
            Duration::ZERO,
        );
        assert_eq!(rates.ui_ticks_per_s, 0.0);
        assert_eq!(rates.renders_per_s, 0.0);
        assert_eq!(rates.avg_render_ms, Some(2.0));
        assert_eq!(rates.max_render_ms, Some(3.0));
        assert_eq!(rates.avg_ui_render_ms, Some(1.0));
        assert_eq!(rates.max_ui_render_ms, Some(1.5));
    }

    fn measured_stats() -> PlaybackStats {
        PlaybackStats {
            codec: Some("hevc".to_owned()),
            width: Some(1920),
            height: Some(1080),
            pixfmt: Some("vaapi".to_owned()),
            hwdec: Some("vaapi".to_owned()),
            fps: Some(59.94006),
            dropped_vo: Some(0),
            dropped_decoder: Some(2),
            mistimed: Some(3),
            delayed: Some(4),
        }
    }

    fn measured_sample() -> Sample {
        Sample {
            stats: measured_stats(),
            cpu_percent: Some(12.34),
            rates: Rates {
                ui_ticks_per_s: 122.6,
                renders_per_s: 60.24,
                avg_render_ms: Some(0.357),
                max_render_ms: Some(3.251),
                avg_ui_render_ms: Some(1.234),
                max_ui_render_ms: Some(6.789),
            },
            last_input: "gamepad:play".to_owned(),
            gamepad: "Legion Go 2".to_owned(),
        }
    }

    fn unmeasured_sample() -> Sample {
        Sample {
            stats: PlaybackStats::default(),
            cpu_percent: None,
            rates: Rates {
                ui_ticks_per_s: 0.0,
                renders_per_s: 0.0,
                avg_render_ms: None,
                max_render_ms: None,
                avg_ui_render_ms: None,
                max_ui_render_ms: None,
            },
            last_input: "keyboard:snapshot".to_owned(),
            gamepad: "none".to_owned(),
        }
    }

    #[test]
    fn playback_fields_use_fr19_keys_then_max_render_ms_then_the_ui_render_times() {
        let keys: Vec<&str> = playback_fields(&measured_sample())
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        assert_eq!(
            keys,
            vec![
                "codec",
                "resolution",
                "pixfmt",
                "hwdec",
                "fps",
                "dropped(vo)",
                "dropped(decoder)",
                "mistimed",
                "delayed",
                "cpu",
                "ui_ticks/s",
                "renders/s",
                "avg_render_ms",
                "last_input",
                "gamepad",
                "max_render_ms",
                "avg_ui_render_ms",
                "max_ui_render_ms",
            ]
        );
    }

    #[test]
    fn playback_fields_round_each_measured_value() {
        let line = format_line(0, "auto", &playback_fields(&measured_sample()));
        assert_eq!(
            line,
            "00:00:00 UTC  auto: codec=hevc resolution=1920x1080 pixfmt=vaapi hwdec=vaapi \
             fps=59.94 dropped(vo)=0 dropped(decoder)=2 mistimed=3 delayed=4 cpu=12.3 \
             ui_ticks/s=123 renders/s=60.2 avg_render_ms=0.36 last_input=gamepad:play \
             gamepad=\"Legion Go 2\" max_render_ms=3.25 avg_ui_render_ms=1.23 \
             max_ui_render_ms=6.79"
        );
    }

    #[test]
    fn playback_fields_write_unknown_for_every_missing_value() {
        let line = format_line(0, "stop", &playback_fields(&unmeasured_sample()));
        assert_eq!(
            line,
            "00:00:00 UTC  stop: codec=unknown resolution=unknown pixfmt=unknown \
             hwdec=unknown fps=unknown dropped(vo)=unknown dropped(decoder)=unknown \
             mistimed=unknown delayed=unknown cpu=unknown ui_ticks/s=0 renders/s=0.0 \
             avg_render_ms=unknown last_input=keyboard:snapshot gamepad=none \
             max_render_ms=unknown avg_ui_render_ms=unknown max_ui_render_ms=unknown"
        );
    }

    #[test]
    fn playback_fields_write_unknown_resolution_without_a_height() {
        let mut sample = measured_sample();
        sample.stats.height = None;
        let fields = playback_fields(&sample);
        assert_eq!(fields[1], ("resolution", "unknown".to_owned()));
    }

    fn owned_rows(rows: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
        rows.iter()
            .map(|&(label, value)| (label, value.to_owned()))
            .collect()
    }

    #[test]
    fn info_rows_are_the_fr9_rows_in_order_with_the_file_last() {
        let rows = info_rows(
            "Frieren - 10.mkv",
            "wayland",
            &measured_stats(),
            Some(12.34),
            Some(&japanese_example()),
        );
        assert_eq!(
            rows,
            owned_rows(&[
                ("Hardware decoding", "vaapi"),
                ("Video format", "hevc 1920x1080 vaapi"),
                ("Frame rate", "59.94 fps"),
                ("Audio", "Japanese · FLAC · 2.0"),
                ("Subtitles", "English · Full Subtitles"),
                ("Dropped frames", "0 (vo) 2 (decoder)"),
                ("CPU", "12.3%"),
                ("Display", "wayland"),
                ("File", "Frieren - 10.mkv"),
            ])
        );
    }

    #[test]
    fn info_rows_write_unknown_for_missing_values() {
        let rows = info_rows("clip.mp4", "x11", &PlaybackStats::default(), None, None);
        assert_eq!(
            rows,
            owned_rows(&[
                ("Hardware decoding", "unknown"),
                ("Video format", "unknown unknown unknown"),
                ("Frame rate", "unknown"),
                ("Audio", "unknown"),
                ("Subtitles", "unknown"),
                ("Dropped frames", "unknown (vo) unknown (decoder)"),
                ("CPU", "unknown"),
                ("Display", "x11"),
                ("File", "clip.mp4"),
            ])
        );
    }

    #[test]
    fn info_rows_give_info_row_count_rows() {
        let rows_with =
            |tracks| info_rows("clip.mp4", "x11", &PlaybackStats::default(), None, tracks).len();

        assert_eq!(rows_with(None), crate::app::osd::INFO_ROW_COUNT);
        assert_eq!(
            rows_with(Some(&japanese_example())),
            crate::app::osd::INFO_ROW_COUNT
        );
    }

    #[test]
    fn take_rates_reads_recorded_counts_then_resets_them() {
        record_tick();
        record_tick();
        record_render(Duration::from_millis(3));
        record_render(Duration::from_millis(1));
        record_ui_render(Duration::from_millis(2));
        record_ui_render(Duration::from_millis(6));
        record_ui_render(Duration::from_millis(7));
        assert_eq!(
            take_rates(Duration::from_secs(1)),
            Rates {
                ui_ticks_per_s: 2.0,
                renders_per_s: 2.0,
                avg_render_ms: Some(2.0),
                max_render_ms: Some(3.0),
                avg_ui_render_ms: Some(5.0),
                max_ui_render_ms: Some(7.0),
            }
        );
        assert_eq!(
            take_rates(Duration::from_secs(1)),
            Rates {
                ui_ticks_per_s: 0.0,
                renders_per_s: 0.0,
                avg_render_ms: None,
                max_render_ms: None,
                avg_ui_render_ms: None,
                max_ui_render_ms: None,
            }
        );
    }

    fn started_at(seconds: u64) -> PlaybackLines {
        let mut lines = PlaybackLines::default();
        lines.start(Duration::from_secs(seconds));
        lines
    }

    #[test]
    fn auto_lines_fall_due_15_s_and_30_s_after_start() {
        let mut lines = started_at(2);
        assert!(!lines.auto_due(Duration::from_millis(16_999)));
        assert!(lines.auto_due(Duration::from_secs(17)));
        assert!(!lines.auto_due(Duration::from_secs(17)));
        assert!(!lines.auto_due(Duration::from_millis(31_999)));
        assert!(lines.auto_due(Duration::from_secs(32)));
        assert!(!lines.auto_due(Duration::from_secs(32)));
    }

    #[test]
    fn a_late_check_keeps_the_15_s_steps_from_start() {
        let mut lines = started_at(0);
        assert!(lines.auto_due(Duration::from_secs(20)));
        assert!(!lines.auto_due(Duration::from_millis(29_999)));
        assert!(lines.auto_due(Duration::from_secs(30)));
    }

    #[test]
    fn no_auto_line_is_due_before_start_or_after_stop() {
        let mut lines = PlaybackLines::default();
        assert!(!lines.auto_due(Duration::from_secs(60)));
        lines.start(Duration::ZERO);
        assert!(lines.stop());
        assert!(!lines.auto_due(Duration::from_secs(60)));
    }

    #[test]
    fn stop_is_due_once_per_start() {
        let mut lines = started_at(0);
        assert!(lines.stop());
        assert!(!lines.stop());
        assert!(!PlaybackLines::default().stop());
        lines.start(Duration::from_secs(40));
        assert!(lines.stop());
    }

    fn playing_track(id: i64, kind: TrackKind, lang: &str) -> Track {
        Track {
            id,
            kind,
            lang: Some(lang.to_owned()),
            title: None,
            codec: None,
            channels: None,
            default: false,
            forced: false,
            external: false,
            hearing_impaired: false,
        }
    }

    fn line_after_the_time(label: &str, fields: &[(&str, String)]) -> String {
        let line = format_line(0, label, fields);
        line.split_once("  ").unwrap().1.to_owned()
    }

    fn tracks_line_after_the_time(playing: &TracksPlaying) -> String {
        line_after_the_time("tracks", &tracks_fields(playing))
    }

    fn progress_line_after_the_time(fields: &[(&str, String)]) -> String {
        line_after_the_time("progress", fields)
    }

    fn japanese_example() -> TracksPlaying {
        TracksPlaying {
            rule: Rule::Japanese,
            audio: Some(Track {
                codec: Some("flac".to_owned()),
                channels: Some(2),
                ..playing_track(2, TrackKind::Audio, "jpn")
            }),
            sub: Some(Track {
                title: Some("Full Subtitles".to_owned()),
                ..playing_track(3, TrackKind::Sub, "eng")
            }),
            subs: Vec::new(),
        }
    }

    #[test]
    fn tracks_fields_match_the_japanese_example() {
        assert_eq!(
            tracks_line_after_the_time(&japanese_example()),
            "tracks: rule=japanese audio=2 audio_lang=jpn audio_codec=flac audio_channels=2 \
             sub=3 sub_lang=eng sub_title=\"Full Subtitles\" sub_external=no"
        );
    }

    #[test]
    fn tracks_fields_keep_a_title_with_a_line_feed_on_one_line() {
        let playing = TracksPlaying {
            sub: Some(Track {
                title: Some("Full\nSubtitles".to_owned()),
                ..playing_track(3, TrackKind::Sub, "eng")
            }),
            ..japanese_example()
        };
        let line = tracks_line_after_the_time(&playing);
        assert!(line.contains("sub_title=\"Full Subtitles\""), "{line}");
        assert!(!line.contains('\n'), "{line}");
    }

    #[test]
    fn tracks_fields_match_the_defaults_example() {
        let playing = TracksPlaying {
            rule: Rule::Defaults,
            audio: Some(Track {
                codec: Some("eac3".to_owned()),
                channels: Some(6),
                ..playing_track(1, TrackKind::Audio, "eng")
            }),
            sub: None,
            subs: Vec::new(),
        };
        assert_eq!(
            tracks_line_after_the_time(&playing),
            "tracks: rule=defaults audio=1 audio_lang=eng audio_codec=eac3 audio_channels=6 \
             sub=no sub_lang=none sub_title=none sub_external=none"
        );
    }

    #[test]
    fn tracks_fields_write_no_and_none_when_no_audio_plays() {
        let playing = TracksPlaying {
            rule: Rule::Defaults,
            audio: None,
            sub: Some(Track {
                external: true,
                ..playing_track(1, TrackKind::Sub, "eng")
            }),
            subs: Vec::new(),
        };
        assert_eq!(
            tracks_line_after_the_time(&playing),
            "tracks: rule=defaults audio=no audio_lang=none audio_codec=none \
             audio_channels=none sub=1 sub_lang=eng sub_title=unknown sub_external=yes"
        );
    }

    #[test]
    fn tracks_fields_write_unknown_for_missing_values_of_a_playing_track() {
        let playing = TracksPlaying {
            rule: Rule::Japanese,
            audio: Some(Track {
                lang: None,
                ..playing_track(4, TrackKind::Audio, "jpn")
            }),
            sub: Some(Track {
                lang: None,
                ..playing_track(5, TrackKind::Sub, "eng")
            }),
            subs: Vec::new(),
        };
        assert_eq!(
            tracks_line_after_the_time(&playing),
            "tracks: rule=japanese audio=4 audio_lang=unknown audio_codec=unknown \
             audio_channels=unknown sub=5 sub_lang=unknown sub_title=unknown sub_external=no"
        );
    }

    #[test]
    fn progress_load_fields_give_entries_then_load_ms_then_status() {
        assert_eq!(
            progress_line_after_the_time(&progress_load_fields(3, 12, "ok")),
            "progress: entries=3 load_ms=12 status=ok"
        );
        assert_eq!(
            progress_line_after_the_time(&progress_load_fields(0, 0, "unreadable")),
            "progress: entries=0 load_ms=0 status=unreadable"
        );
    }

    #[test]
    fn player_volume_fields_give_volume_then_status() {
        assert_eq!(
            line_after_the_time("player", &player_volume_fields(70, "ok")),
            "player: volume=70 status=ok"
        );
        assert_eq!(
            line_after_the_time("player", &player_volume_fields(100, "unreadable")),
            "player: volume=100 status=unreadable"
        );
    }

    #[test]
    fn app_fields_give_the_devel_version_of_a_devel_build() {
        assert_eq!(
            line_after_the_time("app", &app_fields("0.1.0", Some("0.1.0+devel.873c1ae"))),
            "app: version=0.1.0+devel.873c1ae"
        );
    }

    #[test]
    fn app_fields_give_the_package_version_without_a_devel_version() {
        assert_eq!(
            line_after_the_time("app", &app_fields("0.1.0", None)),
            "app: version=0.1.0"
        );
    }

    #[test]
    fn app_fields_give_the_package_version_for_an_empty_devel_version() {
        assert_eq!(
            line_after_the_time("app", &app_fields("0.1.0", Some(""))),
            "app: version=0.1.0"
        );
    }

    #[test]
    fn progress_stop_fields_give_watched_then_unfinished_as_yes_or_no_then_whole_seconds() {
        assert_eq!(
            progress_line_after_the_time(&progress_stop_fields(
                true,
                false,
                Some(1278),
                Some(1423)
            )),
            "progress: watched=yes unfinished=no position=1278 duration=1423"
        );
        assert_eq!(
            progress_line_after_the_time(&progress_stop_fields(false, true, Some(300), Some(1423))),
            "progress: watched=no unfinished=yes position=300 duration=1423"
        );
    }

    #[test]
    fn progress_stop_fields_write_unknown_for_a_missing_position_or_duration() {
        assert_eq!(
            progress_line_after_the_time(&progress_stop_fields(false, false, None, Some(1423))),
            "progress: watched=no unfinished=no position=unknown duration=1423"
        );
        assert_eq!(
            progress_line_after_the_time(&progress_stop_fields(true, false, Some(40), None)),
            "progress: watched=yes unfinished=no position=40 duration=unknown"
        );
    }

    #[test]
    fn progress_mark_fields_give_watched_or_unwatched() {
        assert_eq!(
            progress_line_after_the_time(&progress_mark_fields(true)),
            "progress: mark=watched"
        );
        assert_eq!(
            progress_line_after_the_time(&progress_mark_fields(false)),
            "progress: mark=unwatched"
        );
    }

    fn segments_line_after_the_time(summary: &Summary) -> String {
        line_after_the_time("segments", &segments_fields(summary))
    }

    fn every_segment_found() -> Summary {
        Summary {
            chapters: 7,
            recap: Some(Span { start: 0, end: 40 }),
            intro: Some(Span {
                start: 60,
                end: 150,
            }),
            credits: vec![Span {
                start: 600,
                end: 700,
            }],
            end: Some(1200),
            end_source: EndSource::Chapters,
        }
    }

    #[test]
    fn segments_line_gives_every_key_in_order_for_every_segment_found() {
        assert_eq!(
            segments_line_after_the_time(&every_segment_found()),
            "segments: chapters=7 recap=0-40 intro=60-150 credits=600-700 end=1200 \
             end_source=chapters"
        );
    }

    #[test]
    fn segments_line_writes_none_for_each_segment_not_found() {
        let nothing_found = Summary {
            chapters: 0,
            recap: None,
            intro: None,
            credits: Vec::new(),
            end: None,
            end_source: EndSource::None,
        };

        assert_eq!(
            segments_line_after_the_time(&nothing_found),
            "segments: chapters=0 recap=none intro=none credits=none end=none end_source=none"
        );
    }

    #[test]
    fn segments_line_joins_the_ranges_of_two_inner_credits_with_a_comma() {
        let summary = Summary {
            credits: vec![
                Span {
                    start: 600,
                    end: 700,
                },
                Span {
                    start: 900,
                    end: 960,
                },
            ],
            ..every_segment_found()
        };

        let line = segments_line_after_the_time(&summary);
        assert!(line.contains(" credits=600-700,900-960 "), "{line}");
    }

    #[test]
    fn segments_line_names_where_the_end_comes_from() {
        let line_of = |end_source| {
            segments_line_after_the_time(&Summary {
                end_source,
                ..every_segment_found()
            })
        };

        assert!(line_of(EndSource::WatchedPoint).ends_with(" end_source=watched-point"));
        assert!(line_of(EndSource::InnerCredits).ends_with(" end_source=inner-credits"));
    }

    fn hint_line_of(kind: HintKind, action: HintAction) -> HintLine {
        HintLine {
            kind,
            action,
            start: Duration::from_secs(40),
            end: Duration::from_millis(130_456),
            position: Duration::from_millis(40_124),
        }
    }

    fn hint_line_after_the_time(line: &HintLine) -> String {
        line_after_the_time("hint", &hint_fields(line))
    }

    #[test]
    fn hint_line_gives_every_key_in_order_with_each_time_to_a_hundredth() {
        assert_eq!(
            hint_line_after_the_time(&hint_line_of(HintKind::Intro, HintAction::Shown)),
            "hint: kind=intro action=shown start=40.00 end=130.46 position=40.12"
        );
    }

    #[test]
    fn hint_line_names_the_kind_and_the_action() {
        assert!(
            hint_line_after_the_time(&hint_line_of(HintKind::Next, HintAction::Pressed))
                .starts_with("hint: kind=next action=pressed ")
        );
        assert!(
            hint_line_after_the_time(&hint_line_of(HintKind::Leave, HintAction::Hidden))
                .starts_with("hint: kind=leave action=hidden ")
        );
        assert!(
            hint_line_after_the_time(&hint_line_of(HintKind::Credits, HintAction::Dismissed))
                .starts_with("hint: kind=credits action=dismissed ")
        );
    }

    fn info_value(tracks: &TracksPlaying, label: &str) -> String {
        info_rows(
            "clip.mkv",
            "x11",
            &PlaybackStats::default(),
            None,
            Some(tracks),
        )
        .into_iter()
        .find_map(|(row_label, value)| (row_label == label).then_some(value))
        .unwrap()
    }

    #[test]
    fn panel_rows_write_none_for_a_kind_that_does_not_play() {
        let playing = TracksPlaying {
            rule: Rule::Defaults,
            audio: None,
            sub: None,
            subs: Vec::new(),
        };
        assert_eq!(info_value(&playing, "Audio"), "None");
        assert_eq!(info_value(&playing, "Subtitles"), "None");
    }

    #[test]
    fn panel_rows_leave_unknown_values_out() {
        let playing = TracksPlaying {
            rule: Rule::Defaults,
            audio: Some(Track {
                lang: None,
                codec: Some("eac3".to_owned()),
                channels: Some(6),
                ..playing_track(1, TrackKind::Audio, "eng")
            }),
            sub: Some(playing_track(2, TrackKind::Sub, "fre")),
            subs: Vec::new(),
        };
        assert_eq!(info_value(&playing, "Audio"), "EAC3 · 5.1");
        assert_eq!(info_value(&playing, "Subtitles"), "fre");

        let playing = TracksPlaying {
            rule: Rule::Defaults,
            audio: Some(playing_track(1, TrackKind::Audio, "jpn")),
            sub: Some(Track {
                lang: None,
                title: Some("Full Subtitles".to_owned()),
                ..playing_track(2, TrackKind::Sub, "eng")
            }),
            subs: Vec::new(),
        };
        assert_eq!(info_value(&playing, "Audio"), "Japanese");
        assert_eq!(info_value(&playing, "Subtitles"), "Full Subtitles");
    }

    #[test]
    fn panel_rows_write_unknown_for_a_playing_track_with_no_known_value() {
        let playing = TracksPlaying {
            rule: Rule::Defaults,
            audio: Some(Track {
                lang: None,
                ..playing_track(1, TrackKind::Audio, "eng")
            }),
            sub: Some(Track {
                lang: None,
                ..playing_track(2, TrackKind::Sub, "eng")
            }),
            subs: Vec::new(),
        };
        assert_eq!(info_value(&playing, "Audio"), "unknown");
        assert_eq!(info_value(&playing, "Subtitles"), "unknown");
    }

    #[test]
    fn channel_layout_names_1_2_6_and_8_channels_and_counts_the_rest() {
        let layouts: Vec<String> = [1, 2, 6, 8, 3].into_iter().map(channel_layout).collect();
        assert_eq!(layouts, ["1.0", "2.0", "5.1", "7.1", "3 ch"]);
    }
}
