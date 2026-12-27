use std::cell::RefCell;
use std::env;
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use slint::{ComponentHandle, Timer, TimerMode};

use shuriken::app::{Action, App, Command, Screen};
use shuriken::diag::{self, Report};
use shuriken::input::gamepad::Pads;
use shuriken::input::home::{PressPoint, Touched};
use shuriken::input::{self, Gestures, Source, TouchStrip};
use shuriken::library::{Scan, Video};
use shuriken::platform::Fit;
use shuriken::player::{Player, PlayerEvent};
use shuriken::progress::{self, LoadStatus, Loaded, Mark, Saver, Stopped, Store};
use shuriken::ui::{self, AppWindow};
use shuriken::video::{self, VideoState};
use shuriken::{library, platform, volume};

const TICK_INTERVAL: Duration = Duration::from_millis(8);
const WINDOW_REPORT_DELAY: Duration = Duration::from_millis(500);
const NO_INPUT: &str = "none";
const PROBE_VARIABLE: &str = "SHURIKEN_PROBE";
const TEST_REDRAW_VARIABLE: &str = "SHURIKEN_TEST_REDRAW";

/// Where the window stands in being sized, fitted to its monitor inside Gamescope or given the
/// default size on a desktop, and in being reported.
#[derive(Debug, Clone, Copy)]
enum WindowFit {
    Pending,
    Fitted { fit: Fit, at: Instant },
    Reported,
}

/// The test redraw hook (`specs/005-browse-screen.md`, FR-16): while it is on, F12 redraws the
/// window, and the frame drawn after it writes a `redraw` line. F12 also writes a visible info
/// panel's rows, which then no longer refresh every second (`rules/ui-testing.md`, RULE-008).
#[derive(Debug)]
struct TestRedraw {
    enabled: bool,
    pending: bool,
    count: u64,
}

impl TestRedraw {
    fn new(enabled: bool) -> Self {
        Self {
            enabled,
            pending: false,
            count: 0,
        }
    }

    /// Marks a redraw as pending while the hook is on, and returns whether it is on.
    fn request(&mut self) -> bool {
        self.pending |= self.enabled;
        self.enabled
    }

    /// Counts the pending redraw that a drawn frame completes and returns the count, or `None`
    /// when no redraw was pending.
    fn finish_frame(&mut self) -> Option<u64> {
        if !std::mem::take(&mut self.pending) {
            return None;
        }
        self.count += 1;
        Some(self.count)
    }
}

/// The state the UI thread owns, driven by the event-loop timer.
struct Shell {
    app: App,
    report: Report,
    player: Player,
    window: slint::Weak<AppWindow>,
    browse_models: ui::BrowseModels,
    scan_result: Receiver<Scanned>,
    /// Writes the progress store; `None` without a data folder or when its thread did not start.
    saver: Option<Saver<Arc<Store>>>,
    /// Writes the volume level; `None` without a data folder or when its thread did not start.
    volume_saver: Option<volume::Saver>,
    pads: Pads,
    gestures: Gestures,
    video: Rc<VideoState>,
    window_fit: WindowFit,
    /// Whether Gamescope runs, which asks for fullscreen.
    gamescope: bool,
    last_input: String,
    sampled_at: Duration,
    playback_lines: diag::PlaybackLines,
    /// When `info-rows` was last written; `None` while the panel is hidden or the rows are due.
    info_refreshed_at: Option<Duration>,
    /// The file count of a finished scan whose first frame has not been drawn yet.
    list_ready_pending: Option<usize>,
    /// Whether `SHURIKEN_PROBE=1` turned on the first-frame probe.
    probe_enabled: bool,
    test_redraw: TestRedraw,
    process_start: Instant,
}

impl Shell {
    fn tick(&mut self) {
        diag::record_tick();
        self.fit_window();
        self.tick_app();
        if let Ok(scan) = self.scan_result.try_recv() {
            self.finish_scan(scan);
        }
        for event in self.player.poll() {
            self.on_player_event(event);
        }
        for action in self
            .pads
            .poll(self.process_start.elapsed(), self.app.screen())
        {
            self.dispatch(action, Source::Gamepad);
        }
        if let Some(action) = self.gestures.long_press(self.process_start.elapsed()) {
            self.dispatch(action, Source::Touch);
        }
        self.write_due_auto_line();
        self.refresh_info_panel();
    }

    fn tick_app(&mut self) {
        if let Some(window) = self.window.upgrade() {
            self.app.set_hint_pixels(
                ui::hint_drawn_width(&window),
                window.window().scale_factor(),
            );
        }
        let osd_was_visible = self.app.osd_visible();
        let commands = self.app.tick(self.process_start.elapsed());
        self.apply(&commands);
        if self.app.osd_visible() != osd_was_visible
            || commands.iter().any(Command::changes_overlays)
        {
            self.sync();
        }
    }

    fn write_due_auto_line(&mut self) {
        if self.playback_lines.auto_due(self.process_start.elapsed()) {
            self.write_playback_line("auto");
        }
    }

    /// Measures playback since the previous sample, which starts a new rates window.
    fn sample(&mut self) -> diag::Sample {
        let now = self.process_start.elapsed();
        let rates = diag::take_rates(now.saturating_sub(self.sampled_at));
        self.sampled_at = now;
        diag::Sample {
            stats: self.player.stats().clone(),
            cpu_percent: diag::cpu_percent(),
            rates,
            last_input: self.last_input.clone(),
            gamepad: self.pads.active_name().to_owned(),
        }
    }

    fn write_playback_line(&mut self, label: &str) {
        let sample = self.sample();
        self.report.line(label, &diag::playback_fields(&sample));
    }

    fn is_playing(&self) -> bool {
        self.app.screen() == Screen::Playing
    }

    fn follow_playback(&mut self, was_playing: bool) {
        match (was_playing, self.is_playing()) {
            (false, true) => {
                self.sample();
                self.playback_lines.start(self.sampled_at);
            }
            (true, false) => self.write_stop_line(),
            _ => {}
        }
    }

    fn write_stop_line(&mut self) {
        if self.playback_lines.stop() {
            self.write_playback_line("stop");
        }
    }

    /// Records the progress stop and writes the `stop` line of playback the closed window cut
    /// short, then flushes the progress and volume savers and the report.
    fn finish_session(&mut self) {
        let commands = self.app.end_session();
        self.apply(&commands);
        self.write_stop_line();
        if let Some(saver) = &self.saver {
            saver.flush();
        }
        if let Some(volume_saver) = &self.volume_saver {
            volume_saver.flush();
        }
        self.report.flush();
    }

    /// Gives the app and mpv the level read from `player.json`, which is not a change to save.
    fn start_at_kept_volume(&mut self, level: u32) {
        self.app.set_volume(level);
        let set_kept_volume = Command::Volume(self.app.volume());
        if let Err(error) = self.player.apply(&set_kept_volume) {
            self.report.error(&error.to_string());
        }
    }

    fn fit_window(&mut self) {
        if matches!(self.window_fit, WindowFit::Reported) {
            return;
        }
        let Some(window) = self.window.upgrade() else {
            return;
        };
        match self.window_fit {
            WindowFit::Pending => {
                if let Some(fit) = platform::fit_to_monitor(window.window(), self.gamescope) {
                    self.window_fit = WindowFit::Fitted {
                        fit,
                        at: Instant::now(),
                    };
                }
            }
            WindowFit::Fitted { fit, at } if at.elapsed() >= WINDOW_REPORT_DELAY => {
                let state = platform::window_state(window.window());
                self.report.line(
                    "window",
                    &platform::size_fields(&fit, &state, self.test_redraw.enabled),
                );
                self.window_fit = WindowFit::Reported;
            }
            WindowFit::Fitted { .. } | WindowFit::Reported => {}
        }
    }

    fn on_player_event(&mut self, event: PlayerEvent) {
        let was_playing = self.is_playing();
        let commands = match event {
            PlayerEvent::Ended => self.app.playback_ended(),
            PlayerEvent::Failed(reason) => {
                let text = match self.app.playing() {
                    Some(video) => format!("{}: {reason}", video.path.display()),
                    None => reason.clone(),
                };
                self.report.error(&text);
                self.app.playback_failed(&reason)
            }
            PlayerEvent::CommandFailed(reason) => {
                self.report.error(&reason);
                return;
            }
            PlayerEvent::Started => {
                if self.probe_enabled {
                    self.video.probe_armed.set(true);
                }
                let commands = self.app.playback_started();
                self.apply(&commands);
                return;
            }
            PlayerEvent::Tracks(playing) => {
                self.report.line("tracks", &diag::tracks_fields(&playing));
                self.app.set_tracks(playing);
                self.sync_while_position_shows();
                return;
            }
            PlayerEvent::Chapters(chapters) => {
                self.app.set_chapters(chapters);
                self.sync_while_position_shows();
                return;
            }
            PlayerEvent::Position(position) => {
                self.app.set_position(position);
                self.sync_while_position_shows();
                return;
            }
            PlayerEvent::Duration(duration) => {
                self.app.set_duration(duration);
                self.sync_while_position_shows();
                return;
            }
            PlayerEvent::Picture(picture) => {
                self.app.set_picture(picture);
                self.sync();
                return;
            }
        };
        self.apply(&commands);
        self.follow_playback(was_playing);
        self.sync();
    }

    fn finish_scan(&mut self, scanned: Scanned) {
        let Scanned { progress, scan } = scanned;
        for error in &scan.errors {
            self.report.error(&error.to_string());
        }
        self.report.line(
            "scan",
            &[
                ("files", scan.videos.len().to_string()),
                ("errors", scan.errors.len().to_string()),
            ],
        );
        self.list_ready_pending = Some(scan.videos.len());
        hand_over_scan(&mut self.app, progress, scan.videos);
        for line in self.app.library_lines() {
            self.report.report_line(&line);
        }
        self.sync();
    }

    /// Writes the `startup` line once, after the first frame that shows the finished scan, and a
    /// `redraw` line after each frame that a test redraw asked for.
    fn after_frame(&mut self) {
        if let Some(files) = self.list_ready_pending.take() {
            self.report.line(
                "startup",
                &startup_fields(self.process_start.elapsed(), files),
            );
        }
        if let Some(count) = self.test_redraw.finish_frame() {
            self.report.line("redraw", &redraw_fields(count));
        }
    }

    fn request_test_redraw(&mut self) {
        if !self.test_redraw.request() {
            return;
        }
        if self.app.info_visible() {
            self.write_info_rows();
        }
        if let Some(window) = self.window.upgrade() {
            window.window().request_redraw();
        }
    }

    fn touch_move(&mut self, strip: TouchStrip, along: f32, across: f32) {
        if let Some(action) = self.gestures.moved(strip, along, across) {
            self.dispatch(action, Source::Touch);
        }
    }

    fn touch_release(&mut self, strip: TouchStrip) {
        if let Some(action) = self.gestures.release(strip) {
            self.dispatch(action, Source::Touch);
        }
    }

    fn tap_video(&mut self) {
        let at = self.process_start.elapsed();
        self.dispatch(Action::TapVideo(at), Source::Touch);
    }

    fn tap_paused_glyph(&mut self) {
        let at = self.process_start.elapsed();
        self.dispatch(Action::TapPausedGlyph(at), Source::Touch);
    }

    fn tap_skip_hint(&mut self) {
        let at = self.process_start.elapsed();
        self.dispatch(Action::TapSkipHint(at), Source::Touch);
    }

    fn dispatch(&mut self, action: Action, source: Source) {
        self.last_input = format!("{}:{}", source.as_str(), action.name());
        let was_playing = self.is_playing();
        let commands = self.app.handle(action);
        self.apply(&commands);
        self.follow_playback(was_playing);
        self.sync();
    }

    fn apply(&mut self, commands: &[Command]) {
        for command in commands {
            if let Err(error) = self.player.apply(command) {
                self.report.error(&error.to_string());
            }
            match command {
                Command::Snapshot => self.write_playback_line("snapshot"),
                Command::SaveProgress => {
                    if let Some(saver) = &self.saver {
                        saver.save(self.app.progress_snapshot());
                    }
                }
                Command::Volume(level) => {
                    if let Some(volume_saver) = &self.volume_saver {
                        volume_saver.save(*level);
                    }
                }
                Command::ProgressStopped(stopped) => {
                    self.report.line("progress", &stopped_fields(stopped));
                }
                Command::ProgressMarked(mark) => {
                    self.report.line("progress", &marked_fields(*mark));
                }
                Command::SegmentsFound(summary) => {
                    self.report
                        .line("segments", &diag::segments_fields(summary));
                }
                Command::Hint(line) => {
                    self.report.line("hint", &diag::hint_fields(line));
                }
                Command::Report(line) => self.report.report_line(line),
                // The Subtitles row follows a replay at once (`specs/027-chapter-seeks.md`, FR-11).
                Command::Subtitles(_) if !self.test_redraw.enabled => self.info_refreshed_at = None,
                // A `Play` during a playback changes no screen, so `follow_playback` misses its stop.
                Command::Play(..) => {
                    if self.playback_lines.stop() {
                        self.write_playback_line("stop");
                        self.playback_lines.start(self.sampled_at);
                    }
                }
                Command::Quit => {
                    self.write_stop_line();
                    if let Err(error) = slint::quit_event_loop() {
                        self.report.error(&format!("quit: {error}"));
                    }
                }
                _ => {}
            }
        }
    }

    /// Syncs only while the UI shows a position, as `time-pos` changes every frame while playing.
    fn sync_while_position_shows(&mut self) {
        if self.app.shows_position() {
            self.sync();
        }
    }

    fn sync(&mut self) {
        self.video.playing.set(self.is_playing());
        if let Some(window) = self.window.upgrade() {
            ui::sync(&window, &self.app, &self.browse_models);
        }
        self.refresh_info_panel();
    }

    /// Writes `info-rows` when the panel appears or `apply` clears `info_refreshed_at` for a
    /// subtitle switch, then every second while the panel stays visible. While the test redraw
    /// hook is on, it writes them only when the panel appears, and `request_test_redraw` writes
    /// them on each test redraw.
    fn refresh_info_panel(&mut self) {
        if !self.app.info_visible() {
            self.info_refreshed_at = None;
            return;
        }
        let now = self.process_start.elapsed();
        if ui::info_rows_due(self.info_refreshed_at, now, self.test_redraw.enabled) {
            self.write_info_rows();
        }
    }

    fn write_info_rows(&mut self) {
        self.info_refreshed_at = Some(self.process_start.elapsed());
        if let Some(window) = self.window.upgrade() {
            let file_name = self.app.playing().map_or("", |video| video.name.as_str());
            let rows = diag::info_rows(
                file_name,
                self.video.display.get().as_str(),
                self.player.stats(),
                diag::cpu_percent(),
                self.app.tracks(),
            );
            ui::show_info_rows(&window, &rows);
        }
    }
}

fn probe_enabled(value: Option<&OsStr>) -> bool {
    value.is_some_and(|value| value == "1")
}

fn test_redraw_enabled(value: Option<&OsStr>) -> bool {
    platform::is_set(value)
}

fn redraw_fields(count: u64) -> [(&'static str, String); 1] {
    [("count", count.to_string())]
}

fn startup_fields(list_ready: Duration, files: usize) -> [(&'static str, String); 2] {
    [
        ("list_ready_ms", list_ready.as_millis().to_string()),
        ("files", files.to_string()),
    ]
}

fn stopped_fields(stopped: &Stopped) -> Vec<(&'static str, String)> {
    diag::progress_stop_fields(
        stopped.watched,
        stopped.unfinished,
        stopped.position,
        stopped.duration,
    )
}

fn marked_fields(mark: Mark) -> Vec<(&'static str, String)> {
    diag::progress_mark_fields(mark == Mark::Watched)
}

/// The Unix time in milliseconds at which the process started, `since_start` before `now`.
fn unix_millis_at_start(now: SystemTime, since_start: Duration) -> u64 {
    let now_millis = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since_epoch| since_epoch.as_millis());
    u64::try_from(now_millis.saturating_sub(since_start.as_millis())).unwrap_or(u64::MAX)
}

/// What the `scan` thread hands the UI: the progress store it read first, and the scan.
struct Scanned {
    progress: Store,
    scan: Scan,
}

/// Gives `app` the progress store before the scanned videos, as the scan's startup focus reads
/// the store (`specs/007-watch-progress.md`, FR-11).
fn hand_over_scan(app: &mut App, progress: Store, videos: Vec<Video>) {
    app.set_progress(progress);
    app.finish_scan(videos);
}

/// Reads the progress store from `data_dir`. Without a data folder, it is empty and `Missing`.
fn load_progress(data_dir: Option<&Path>) -> Loaded {
    data_dir.map_or_else(
        || Loaded {
            store: Store::default(),
            status: LoadStatus::Missing,
            millis: 0,
            errors: Vec::new(),
        },
        progress::load_store,
    )
}

/// Reads the kept volume from `data_dir`. Without a data folder, it is `MAX_LEVEL` and `Missing`.
fn load_volume(data_dir: Option<&Path>) -> volume::Loaded {
    data_dir.map_or_else(
        || volume::Loaded {
            level: volume::MAX_LEVEL,
            status: LoadStatus::Missing,
            errors: Vec::new(),
        },
        volume::load,
    )
}

/// Writes the load's errors and its `progress` line, and gives its store.
fn report_progress_load(loaded: Loaded, report: &Report) -> Store {
    for error in &loaded.errors {
        report.error(&error.to_string());
    }
    report.line(
        "progress",
        &diag::progress_load_fields(loaded.store.len(), loaded.millis, loaded.status.as_str()),
    );
    loaded.store
}

/// Reads and reports the progress store, then scans `roots`, on the `scan` thread. The load is
/// reported before the scan starts, so a session that ends during the scan records it.
fn spawn_scan(
    roots: Vec<PathBuf>,
    data_dir: Option<PathBuf>,
    report: Report,
) -> io::Result<Receiver<Scanned>> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("scan".to_owned())
        .spawn(move || {
            let progress = report_progress_load(load_progress(data_dir.as_deref()), &report);
            let scan = library::scan_roots(&roots);
            // The receiver is gone only when the UI has already exited.
            let _ = sender.send(Scanned { progress, scan });
        })?;
    Ok(receiver)
}

/// Starts the progress saver for `data_dir`, and reports why it could not start. Without a data
/// folder there is none, and progress stays in memory.
fn spawn_saver(data_dir: Option<&Path>, report: &Report) -> Option<Saver<Arc<Store>>> {
    let folder = data_dir?;
    match progress::spawn_saver(folder.to_owned(), report.clone()) {
        Ok(saver) => Some(saver),
        Err(error) => {
            report.error(&format!("progress saver: {error}"));
            None
        }
    }
}

/// Starts the volume saver for `data_dir`, and reports why it could not start. Without a data
/// folder there is none, and the level stays in memory.
fn spawn_volume_saver(data_dir: Option<&Path>, report: &Report) -> Option<volume::Saver> {
    let folder = data_dir?;
    match volume::spawn_saver(folder.to_owned(), report.clone()) {
        Ok(volume_saver) => Some(volume_saver),
        Err(error) => {
            report.error(&format!("volume saver: {error}"));
            None
        }
    }
}

/// Reports `text` and stops mpv, so that its threads cannot outlive the exit handlers.
fn exit_before_render(report: &Report, player: Player, text: &str) -> ExitCode {
    report.error(text);
    report.flush();
    player.shutdown();
    ExitCode::FAILURE
}

/// Gives Slint the window's app ID, and reports a refusal: the window then opens without it
/// (`specs/023-desktop-window.md`, FR-9).
fn name_window(report: &Report) {
    if let Err(error) = platform::set_app_id() {
        report.error(&format!("app id: {error}"));
    }
}

fn open_window(report: &Report) -> Result<AppWindow, slint::PlatformError> {
    name_window(report);
    AppWindow::new()
}

/// A window callback that dispatches `action` to `shell` as a touch.
fn dispatch_touch(shell: &Rc<RefCell<Shell>>, action: Action) -> impl FnMut() + 'static {
    let shell = Rc::clone(shell);
    move || shell.borrow_mut().dispatch(action, Source::Touch)
}

#[expect(
    clippy::too_many_lines,
    reason = "debt: split startup, the window's callbacks and the event loop into functions of their own"
)]
fn main() -> ExitCode {
    let wayland_switch = platform::switch_to_gamescope_wayland();
    let probe_enabled = probe_enabled(env::var_os(PROBE_VARIABLE).as_deref());
    let test_redraw = test_redraw_enabled(env::var_os(TEST_REDRAW_VARIABLE).as_deref());
    let process_start = Instant::now();
    let data_dir = diag::data_dir();
    let report = Report::create(data_dir.as_deref());
    report.line(
        "app",
        &diag::app_fields(
            env!("CARGO_PKG_VERSION"),
            option_env!("SHURIKEN_DEVEL_VERSION"),
        ),
    );
    report.line("env", &diag::env_fields(|name| env::var_os(name)));
    report.line("platform", &wayland_switch.report_fields());
    let roots = match library::roots(env::args_os(), |name| env::var_os(name)) {
        Ok(roots) => roots,
        Err(error) => {
            report.error(&error.to_string());
            report.flush();
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = diag::spawn_cpu_sampler() {
        report.error(&format!("cpu sampler: {error}"));
    }
    let mpv_log = data_dir
        .as_deref()
        .map(|folder| folder.join(diag::MPV_LOG_FILE));
    let player = match Player::new(mpv_log.as_deref(), &report) {
        Ok(player) => player,
        Err(error) => {
            report.error(&format!("player: {error}"));
            report.flush();
            return ExitCode::FAILURE;
        }
    };
    report.line("player", &player.report_fields());
    let kept_volume = load_volume(data_dir.as_deref());
    for error in &kept_volume.errors {
        report.error(&error.to_string());
    }
    report.line(
        "player",
        &diag::player_volume_fields(kept_volume.level, kept_volume.status.as_str()),
    );
    if let Err(error) = ui::install_fonts() {
        report.error(&format!("fonts: {error}"));
    }
    let window = match platform::select_backend().and_then(|()| open_window(&report)) {
        Ok(window) => window,
        Err(error) => return exit_before_render(&report, player, &format!("window: {error}")),
    };
    let video_state = Rc::new(VideoState::default());
    let framed_shell: Rc<RefCell<Weak<RefCell<Shell>>>> = Rc::default();
    let after_frame = {
        let framed_shell = Rc::clone(&framed_shell);
        move || {
            let Some(shell) = framed_shell.borrow().upgrade() else {
                return;
            };
            // A frame drawn while the shell is busy skips the check; the next frame makes it.
            if let Ok(mut shell) = shell.try_borrow_mut() {
                shell.after_frame();
            }
        }
    };
    if let Err(error) = video::install(
        &window,
        player.mpv_handle(),
        report.clone(),
        Rc::clone(&video_state),
        after_frame,
    ) {
        return exit_before_render(&report, player, &format!("video: {error}"));
    }
    let scan_result = match spawn_scan(roots.folders.clone(), data_dir.clone(), report.clone()) {
        Ok(receiver) => receiver,
        Err(error) => {
            return exit_before_render(&report, player, &format!("scan thread: {error}"));
        }
    };
    let saver = spawn_saver(data_dir.as_deref(), &report);
    let volume_saver = spawn_volume_saver(data_dir.as_deref(), &report);

    let pads = Pads::new(report.clone());
    let browse_models = ui::BrowseModels::default();
    browse_models.show_in(&window);
    let mut app = App::with_roots(&roots, env::var_os("HOME").map(PathBuf::from).as_deref());
    app.set_wall_clock(unix_millis_at_start(
        SystemTime::now(),
        process_start.elapsed(),
    ));
    let shell = Rc::new(RefCell::new(Shell {
        app,
        report,
        player,
        window: window.as_weak(),
        browse_models,
        scan_result,
        saver,
        volume_saver,
        pads,
        gestures: Gestures::default(),
        video: video_state,
        window_fit: WindowFit::Pending,
        gamescope: wayland_switch.gamescope,
        last_input: NO_INPUT.to_owned(),
        sampled_at: Duration::ZERO,
        playback_lines: diag::PlaybackLines::default(),
        info_refreshed_at: None,
        list_ready_pending: None,
        probe_enabled,
        test_redraw: TestRedraw::new(test_redraw),
        process_start,
    }));
    *framed_shell.borrow_mut() = Rc::downgrade(&shell);
    let tick_timer = Timer::default();
    let ticked_shell = Rc::clone(&shell);
    tick_timer.start(TimerMode::Repeated, TICK_INTERVAL, move || {
        ticked_shell.borrow_mut().tick();
    });

    let keyed_shell = Rc::clone(&shell);
    window.on_key(move |text, repeat| {
        let mut shell = keyed_shell.borrow_mut();
        if let Some(action) = input::map_key_press(&text, repeat, shell.app.screen()) {
            shell.dispatch(action, Source::Keyboard);
        } else if text.as_str() == input::TEST_REDRAW_KEY {
            shell.request_test_redraw();
        }
    });

    let tapped_shell = Rc::clone(&shell);
    window.on_tap_video(move || tapped_shell.borrow_mut().tap_video());
    let glyph_shell = Rc::clone(&shell);
    window.on_tap_paused_glyph(move || glyph_shell.borrow_mut().tap_paused_glyph());
    let hint_shell = Rc::clone(&shell);
    window.on_tap_skip_hint(move || hint_shell.borrow_mut().tap_skip_hint());
    window.on_tap_bottom_panel(dispatch_touch(&shell, Action::TapBottomPanel));
    window.on_tap_cancel_quit(dispatch_touch(&shell, Action::TapCancelQuit));
    window.on_tap_quit(dispatch_touch(&shell, Action::TapQuit));
    window.on_back_clicked(dispatch_touch(&shell, Action::Back));

    let home_pressed_shell = Rc::clone(&shell);
    window.on_home_press(move |row, tile, film, x, y, line_pitch| {
        let mut shell = home_pressed_shell.borrow_mut();
        let at = shell.process_start.elapsed();
        let target = Touched::from_window(row, tile, film);
        let point = PressPoint { x, y, line_pitch };
        shell.gestures.press_home(target, point, at);
    });
    let home_moved_shell = Rc::clone(&shell);
    window.on_home_move(move |x, y| {
        home_moved_shell
            .borrow_mut()
            .touch_move(TouchStrip::Home, x, y);
    });
    let home_released_shell = Rc::clone(&shell);
    window.on_home_release(move || {
        home_released_shell
            .borrow_mut()
            .touch_release(TouchStrip::Home);
    });
    let grid_pressed_shell = Rc::clone(&shell);
    window.on_grid_press(move |row, column| {
        let mut shell = grid_pressed_shell.borrow_mut();
        let at = shell.process_start.elapsed();
        shell.gestures.press_grid(row, column, at);
    });
    let grid_moved_shell = Rc::clone(&shell);
    window.on_grid_move(move |row, column| {
        grid_moved_shell
            .borrow_mut()
            .touch_move(TouchStrip::Grid, row, column);
    });
    let grid_released_shell = Rc::clone(&shell);
    window.on_grid_release(move || {
        grid_released_shell
            .borrow_mut()
            .touch_release(TouchStrip::Grid);
    });
    let season_shell = Rc::clone(&shell);
    window.on_tap_season(move |index| {
        // Slint gives a pill's model index, which is never negative.
        if let Ok(index) = usize::try_from(index) {
            season_shell
                .borrow_mut()
                .dispatch(Action::TapSeason(index), Source::Touch);
        }
    });
    window.on_tap_series_name(dispatch_touch(&shell, Action::TapSeriesName));

    let layout_shell = Rc::clone(&shell);
    window.on_layout_changed(move |layout| {
        let mut shell = layout_shell.borrow_mut();
        ui::take_layout(&mut shell.app, layout);
        shell.sync();
    });
    let sized_shell = Rc::clone(&shell);
    window.on_overlay_sizes_changed(move |sizes| {
        let mut shell = sized_shell.borrow_mut();
        shell.app.set_overlay_sizes(sizes.into());
        shell.sync();
    });
    let lifted_shell = Rc::clone(&shell);
    window.on_subtitle_position_changed(move |position| {
        let mut shell = lifted_shell.borrow_mut();
        let commands = shell.app.set_subtitle_lift(ui::subtitle_lift(position));
        shell.apply(&commands);
    });

    {
        let mut shell = shell.borrow_mut();
        ui::take_layout(&mut shell.app, window.get_browse_layout());
        shell
            .app
            .set_overlay_sizes(window.get_overlay_sizes().into());
        let _ = shell
            .app
            .set_subtitle_lift(ui::subtitle_lift(window.get_subtitle_position()));
        shell.start_at_kept_volume(kept_volume.level);
        shell.sync();
    }
    let event_loop = window.show().and_then(|()| slint::run_event_loop());
    let mut shell = shell.borrow_mut();
    let exit_code = match event_loop {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            shell.report.error(&format!("event loop: {error}"));
            ExitCode::FAILURE
        }
    };
    shell.finish_session();
    exit_code
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;

    use shuriken::app::{HintAction, HintKind, HintLine};
    use shuriken::segments::{Chapter, EndSource, Span, Summary};
    use shuriken::shows::ReportLine;
    use shuriken::tracks::{Rule, Track, TrackKind, TracksPlaying};
    use slint::PhysicalSize;
    use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
    use slint::platform::{Platform, WindowAdapter, WindowEvent};
    use xtask::profiles::{Profile, profile};

    use super::*;

    /// Longer than any animation of the UI, so one step of the clock finishes them all.
    const ANIMATION_STEP: Duration = Duration::from_secs(1);

    thread_local! {
        /// Slint's clock on this thread, which moves only in `finish_animations`.
        static CLOCK: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    }

    /// Draws Slint windows off screen with the software renderer, as Layer A does.
    struct OffScreenPlatform;

    impl Platform for OffScreenPlatform {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
        }

        fn duration_since_start(&self) -> Duration {
            CLOCK.get()
        }
    }

    /// Makes Slint draw off screen on this thread. Slint keeps its platform per thread, and a
    /// thread that already has one keeps it.
    fn draw_off_screen() {
        if slint::fontique_012::set_shared_collection(ui::font_collection(false)).is_ok() {
            slint::platform::set_platform(Box::new(OffScreenPlatform))
                .expect("no Slint platform exists on a thread that accepts a font collection");
        }
    }

    /// Moves Slint's clock past the end of every running animation, then lets Slint run its
    /// timers, animations and change handlers up to that time.
    fn finish_animations() {
        CLOCK.set(CLOCK.get() + ANIMATION_STEP);
        slint::platform::update_timers_and_animations();
    }

    /// Shows `window` at `profile`'s screen size and scale factor.
    fn show_at(window: &AppWindow, profile: &Profile) {
        window
            .window()
            .dispatch_event(WindowEvent::ScaleFactorChanged {
                scale_factor: profile.scale(),
            });
        window
            .window()
            .set_size(PhysicalSize::new(profile.width, profile.height));
        window.show().expect("an off-screen window shows");
    }

    #[test]
    fn startup_fields_give_whole_milliseconds_then_the_file_count() {
        let fields = startup_fields(Duration::from_micros(812_999), 500);
        assert_eq!(
            fields,
            [
                ("list_ready_ms", "812".to_owned()),
                ("files", "500".to_owned())
            ]
        );
    }

    #[test]
    fn any_non_empty_value_turns_the_test_redraw_hook_on() {
        assert!(test_redraw_enabled(Some(OsStr::new("1"))));
        assert!(test_redraw_enabled(Some(OsStr::new("0"))));
        assert!(!test_redraw_enabled(Some(OsStr::new(""))));
        assert!(!test_redraw_enabled(None));
    }

    #[test]
    fn redraw_fields_give_the_count() {
        assert_eq!(redraw_fields(3), [("count", "3".to_owned())]);
    }

    #[test]
    fn a_test_redraw_finishes_on_the_next_frame_with_its_count() {
        let mut redraw = TestRedraw::new(true);
        assert!(redraw.request());
        assert_eq!(redraw.finish_frame(), Some(1));
        assert!(redraw.request());
        assert_eq!(redraw.finish_frame(), Some(2));
    }

    #[test]
    fn a_frame_without_a_test_redraw_request_finishes_no_redraw() {
        let mut redraw = TestRedraw::new(true);
        assert_eq!(redraw.finish_frame(), None);
        assert!(redraw.request());
        assert_eq!(redraw.finish_frame(), Some(1));
        assert_eq!(redraw.finish_frame(), None);
    }

    #[test]
    fn two_test_redraw_requests_before_a_frame_finish_one_redraw() {
        let mut redraw = TestRedraw::new(true);
        assert!(redraw.request());
        assert!(redraw.request());
        assert_eq!(redraw.finish_frame(), Some(1));
        assert_eq!(redraw.finish_frame(), None);
    }

    #[test]
    fn without_the_hook_a_test_redraw_request_does_nothing() {
        let mut redraw = TestRedraw::new(false);
        assert!(!redraw.request());
        assert_eq!(redraw.finish_frame(), None);
    }

    fn store_of_one_watched_episode() -> Store {
        let mut store = Store::default();
        store.entry_mut("Paprika (2006).mkv").watched = true;
        store
    }

    #[test]
    fn without_a_data_folder_the_progress_store_is_empty_and_missing() {
        let loaded = load_progress(None);

        assert!(loaded.store.is_empty());
        assert_eq!(loaded.status, LoadStatus::Missing);
        assert!(loaded.errors.is_empty());
    }

    #[test]
    fn the_progress_store_is_read_from_the_data_folder() {
        let folder = tempfile::tempdir().expect("a temp folder");
        progress::write_store(folder.path(), &store_of_one_watched_episode())
            .expect("the store writes");

        let loaded = load_progress(Some(folder.path()));

        assert_eq!(loaded.store, store_of_one_watched_episode());
        assert_eq!(loaded.status, LoadStatus::Ok);
    }

    #[test]
    fn without_a_data_folder_the_volume_is_the_loudest_and_missing() {
        let loaded = load_volume(None);

        assert_eq!(loaded.level, volume::MAX_LEVEL);
        assert_eq!(loaded.status, LoadStatus::Missing);
        assert!(loaded.errors.is_empty());
    }

    #[test]
    fn the_volume_is_read_from_the_data_folder() {
        let folder = tempfile::tempdir().expect("a temp folder");
        volume::write(folder.path(), 35).expect("the volume writes");

        let loaded = load_volume(Some(folder.path()));

        assert_eq!(loaded.level, 35);
        assert_eq!(loaded.status, LoadStatus::Ok);
    }

    /// Flushes `report` and gives every line of the session report in `folder`.
    fn report_lines(report: &Report, folder: &Path) -> Vec<String> {
        report.flush();
        fs::read_to_string(folder.join("session-report.txt"))
            .expect("the report reads")
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// Runs `spawn_scan` over one root until it hands over, as `run_scan_of` does.
    fn run_scan(media: &Path, data_dir: Option<&Path>) -> (Scanned, Vec<String>) {
        run_scan_of(vec![media.to_path_buf()], data_dir)
    }

    /// Runs `spawn_scan` until it hands over, without `Shell::finish_scan`, and gives what it
    /// handed over and the lines of its report.
    fn run_scan_of(roots: Vec<PathBuf>, data_dir: Option<&Path>) -> (Scanned, Vec<String>) {
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));

        let receiver = spawn_scan(roots, data_dir.map(Path::to_path_buf), report.clone())
            .expect("the scan thread starts");
        let scanned = receiver.recv().expect("the scan thread sends its result");

        let lines = report_lines(&report, report_folder.path());
        (scanned, lines)
    }

    #[test]
    fn the_scan_thread_hands_over_the_progress_store_with_the_scan() {
        let data = tempfile::tempdir().expect("a temp folder");
        progress::write_store(data.path(), &store_of_one_watched_episode())
            .expect("the store writes");
        let media = tempfile::tempdir().expect("a temp folder");
        fs::write(media.path().join("Paprika (2006).mkv"), b"").expect("a fixture file");

        let (scanned, _) = run_scan(media.path(), Some(data.path()));

        assert_eq!(scanned.progress, store_of_one_watched_episode());
        assert_eq!(scanned.scan.videos.len(), 1);
    }

    #[test]
    fn the_scan_thread_scans_every_root_in_order() {
        let first = tempfile::tempdir().expect("a temp folder");
        let second = tempfile::tempdir().expect("a temp folder");
        fs::write(first.path().join("A.mkv"), b"").expect("a fixture file");
        fs::write(second.path().join("B.mkv"), b"").expect("a fixture file");

        let (scanned, _) = run_scan_of(
            vec![first.path().to_path_buf(), second.path().to_path_buf()],
            None,
        );

        let names: Vec<&str> = scanned
            .scan
            .videos
            .iter()
            .map(|video| video.name.as_str())
            .collect();
        assert_eq!(names, ["A.mkv", "B.mkv"]);
    }

    #[test]
    fn the_scan_thread_reports_a_read_store_as_ok_with_its_entries() {
        let data = tempfile::tempdir().expect("a temp folder");
        progress::write_store(data.path(), &store_of_one_watched_episode())
            .expect("the store writes");
        let media = tempfile::tempdir().expect("a temp folder");

        let (_, lines) = run_scan(media.path(), Some(data.path()));

        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("  progress: entries=1 "), "{lines:?}");
        assert!(lines[0].ends_with(" status=ok"), "{lines:?}");
    }

    #[test]
    fn the_scan_thread_without_a_data_folder_hands_over_an_empty_store_reported_missing() {
        let media = tempfile::tempdir().expect("a temp folder");

        let (scanned, lines) = run_scan(media.path(), None);

        assert!(scanned.progress.is_empty());
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].ends_with("  progress: entries=0 load_ms=0 status=missing"),
            "{lines:?}"
        );
    }

    #[test]
    fn the_scan_thread_reports_a_malformed_progress_file_then_its_unreadable_load() {
        let data = tempfile::tempdir().expect("a temp folder");
        fs::write(data.path().join("progress.json"), "{").expect("the file writes");
        let media = tempfile::tempdir().expect("a temp folder");

        let (scanned, lines) = run_scan(media.path(), Some(data.path()));

        assert!(scanned.progress.is_empty());
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(
            lines[0].contains("  error: message=\"cannot parse the progress file "),
            "{lines:?}"
        );
        assert!(lines[1].contains("  progress: entries=0 "), "{lines:?}");
        assert!(lines[1].ends_with(" status=unreadable"), "{lines:?}");
    }

    #[test]
    fn hand_over_scan_focuses_the_first_tile_of_continue_watching_from_the_progress_store() {
        let media = Path::new("/media");
        let videos = [
            "A/A - 01.mkv",
            "A/A - 02.mkv",
            "B/B - 01.mkv",
            "B/B - 02.mkv",
        ]
        .map(|name| Video::new(media, media.join(name), 0))
        .to_vec();
        let mut store = Store::default();
        store.entry_mut("B/B - 01.mkv").last_played = Some(9);
        let mut app = App::new(media, None);

        hand_over_scan(&mut app, store, videos);

        assert_eq!(app.home().rows[0].heading, "Continue watching");
        assert_eq!(app.selected_series(), Some(1));
    }

    #[test]
    fn without_a_data_folder_there_is_no_saver() {
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));

        assert!(spawn_saver(None, &report).is_none());
    }

    #[test]
    fn the_saver_writes_snapshots_to_the_data_folder() {
        let data = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));

        let saver = spawn_saver(Some(data.path()), &report).expect("the saver starts");
        saver.save(Arc::new(store_of_one_watched_episode()));
        saver.flush();

        assert_eq!(
            progress::load_store(data.path()).store,
            store_of_one_watched_episode()
        );
    }

    #[test]
    fn without_a_data_folder_there_is_no_volume_saver() {
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));

        assert!(spawn_volume_saver(None, &report).is_none());
    }

    #[test]
    fn the_volume_saver_writes_the_level_to_the_data_folder() {
        let data = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));

        let volume_saver =
            spawn_volume_saver(Some(data.path()), &report).expect("the volume saver starts");
        volume_saver.save(45);
        volume_saver.flush();

        let loaded = volume::load(data.path());
        assert_eq!(loaded.level, 45);
        assert_eq!(loaded.status, LoadStatus::Ok);
    }

    #[test]
    fn the_opened_window_holds_the_app_id_before_it_shows() {
        draw_off_screen();
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));

        let window = open_window(&report).expect("an off-screen window");

        assert_eq!(
            platform::app_id(window.window()),
            Some(platform::APP_ID.to_owned())
        );
    }

    #[test]
    fn a_refused_app_id_is_reported() {
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));
        let report_of_thread = report.clone();

        thread::spawn(move || name_window(&report_of_thread))
            .join()
            .expect("the thread without a Slint platform ends");

        let lines = report_lines(&report, report_folder.path());
        assert!(
            lines
                .iter()
                .any(|line| line.contains("error: message=\"app id: ")),
            "{lines:?}"
        );
    }

    /// A `Shell` with mpv and a volume saver for `data_dir`, which also holds its report, but no
    /// window, scan or progress saver.
    fn shell_without_a_window(data_dir: &Path) -> Shell {
        let report = Report::create(Some(data_dir));
        let player = Player::new(None, &report).expect("mpv starts");
        let volume_saver =
            spawn_volume_saver(Some(data_dir), &report).expect("the volume saver starts");
        let (_, scan_result) = mpsc::channel();
        Shell {
            app: App::new(Path::new("/media"), None),
            pads: Pads::new(report.clone()),
            player,
            window: slint::Weak::default(),
            browse_models: ui::BrowseModels::default(),
            scan_result,
            saver: None,
            volume_saver: Some(volume_saver),
            gestures: Gestures::default(),
            video: Rc::default(),
            window_fit: WindowFit::Pending,
            gamescope: false,
            last_input: NO_INPUT.to_owned(),
            sampled_at: Duration::ZERO,
            playback_lines: diag::PlaybackLines::default(),
            info_refreshed_at: None,
            list_ready_pending: None,
            probe_enabled: false,
            test_redraw: TestRedraw::new(false),
            process_start: Instant::now(),
            report,
        }
    }

    #[test]
    fn a_volume_command_is_saved_to_player_json() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());

        shell.apply(&[Command::Volume(45)]);
        shell.finish_session();

        let loaded = volume::load(data.path());
        assert_eq!(loaded.level, 45);
        assert_eq!(loaded.status, LoadStatus::Ok);
    }

    #[test]
    fn the_kept_volume_reaches_the_app_and_is_not_saved() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());

        shell.start_at_kept_volume(70);
        shell.finish_session();

        assert_eq!(shell.app.volume(), 70);
        assert_eq!(volume::load(data.path()).status, LoadStatus::Missing);
    }

    #[test]
    fn a_segments_command_writes_the_segments_line() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        let summary = Summary {
            chapters: 7,
            recap: None,
            intro: Some(Span {
                start: 60,
                end: 150,
            }),
            credits: Vec::new(),
            end: Some(1200),
            end_source: EndSource::Chapters,
        };

        shell.apply(&[Command::SegmentsFound(summary)]);

        let lines = report_lines(&shell.report, data.path());
        assert!(
            lines.iter().any(|line| line.ends_with(
                "  segments: chapters=7 recap=none intro=60-150 credits=none end=1200 \
                 end_source=chapters"
            )),
            "{lines:?}"
        );
    }

    #[test]
    fn a_hint_command_writes_the_hint_line() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        let line = HintLine {
            kind: HintKind::Next,
            action: HintAction::Pressed,
            start: Duration::from_secs(1200),
            end: Duration::from_secs(1440),
            position: Duration::from_millis(1_234_560),
        };

        shell.apply(&[Command::Hint(line)]);

        let lines = report_lines(&shell.report, data.path());
        assert!(
            lines.iter().any(|line| line.ends_with(
                "  hint: kind=next action=pressed start=1200.00 end=1440.00 position=1234.56"
            )),
            "{lines:?}"
        );
    }

    #[test]
    fn a_report_command_writes_its_line() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        let line = ReportLine {
            label: "chapter",
            fields: vec![("index", "4".to_owned()), ("title", "Epilogue".to_owned())],
            quoted: &["title"],
        };

        shell.apply(&[Command::Report(line)]);

        let lines = report_lines(&shell.report, data.path());
        assert!(
            lines
                .iter()
                .any(|line| line.ends_with("  chapter: index=4 title=\"Epilogue\"")),
            "{lines:?}"
        );
    }

    #[test]
    fn finish_scan_writes_the_library_lines_before_startup() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        let anime = Path::new("/sd/Anime");
        let roots = library::Roots {
            folders: vec![anime.to_path_buf(), PathBuf::from("/sd/Old Shows")],
            unreadable: Vec::new(),
        };
        shell.app = App::with_roots(&roots, None);
        let scan = Scan {
            videos: vec![Video::new(
                anime,
                anime.join("Bleach/Season 1/Bleach - 01.mkv"),
                0,
            )],
            errors: Vec::new(),
        };

        shell.finish_scan(Scanned {
            progress: Store::default(),
            scan,
        });
        shell.after_frame();

        let lines = report_lines(&shell.report, data.path());
        let bodies: Vec<&str> = lines
            .iter()
            .filter_map(|line| line.split_once("  ").map(|(_, body)| body))
            .collect();
        let scan_line = bodies
            .iter()
            .position(|body| body.starts_with("scan: "))
            .expect("the scan line");
        assert_eq!(
            bodies[scan_line + 1..scan_line + 4],
            [
                "library: roots=2 shelves=2 series=1 films=0",
                "shelf: name=Anime kind=series items=1",
                "shelf: name=\"Old Shows\" kind=series items=0",
            ],
            "{lines:?}"
        );
        assert!(
            bodies[scan_line + 4].starts_with("startup: list_ready_ms="),
            "{lines:?}"
        );
    }

    #[test]
    fn finish_scan_reports_a_missing_root() {
        let data = tempfile::tempdir().expect("a temp folder");
        let media = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        let missing = data.path().join("no such folder");
        let scan = library::scan_roots(&[missing.clone(), media.path().to_path_buf()]);

        shell.finish_scan(Scanned {
            progress: Store::default(),
            scan,
        });

        let lines = report_lines(&shell.report, data.path());
        let missing = missing.display().to_string();
        assert!(
            lines
                .iter()
                .any(|line| line.contains("error: message=") && line.contains(&missing)),
            "{lines:?}"
        );
    }

    fn stop_lines(lines: &[String]) -> usize {
        lines
            .iter()
            .filter(|line| line.contains("  stop: "))
            .count()
    }

    #[test]
    fn a_play_during_a_playback_writes_its_stop_line_and_schedules_the_next_playbacks_lines() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        shell.playback_lines.start(Duration::ZERO);

        shell.apply(&[Command::Play("/no/such/file.mkv".into(), None)]);

        let lines = report_lines(&shell.report, data.path());
        assert_eq!(stop_lines(&lines), 1, "{lines:?}");
        assert!(shell.playback_lines.stop());
    }

    #[test]
    fn a_play_with_no_playback_running_writes_no_stop_line() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());

        shell.apply(&[Command::Play("/no/such/file.mkv".into(), None)]);

        let lines = report_lines(&shell.report, data.path());
        assert_eq!(stop_lines(&lines), 0, "{lines:?}");
        assert!(!shell.playback_lines.stop());
    }

    /// Scans two episodes of one series into `shell` and starts a playback of the first.
    fn play_the_first_of_two_episodes(shell: &mut Shell) {
        let media = Path::new("/media");
        shell.app.finish_scan(
            ["Show/Show - 01.mkv", "Show/Show - 02.mkv"]
                .map(|name| Video::new(media, media.join(name), 0))
                .to_vec(),
        );
        shell.dispatch(Action::Confirm, Source::Gamepad);
        shell.dispatch(Action::Confirm, Source::Gamepad);
    }

    fn chapters_of(titled_starts: &[(&str, f64)]) -> Vec<Chapter> {
        titled_starts
            .iter()
            .map(|&(title, start)| Chapter {
                title: title.to_owned(),
                start,
            })
            .collect()
    }

    #[test]
    fn a_tick_that_shows_a_hint_syncs_the_ui() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        play_the_first_of_two_episodes(&mut shell);
        shell.on_player_event(PlayerEvent::Chapters(chapters_of(&[
            ("Prologue", 0.0),
            ("Opening", 90.0),
            ("Part A", 170.0),
        ])));
        shell.on_player_event(PlayerEvent::Duration(Some(1_440.0)));
        shell.on_player_event(PlayerEvent::Started);
        shell.on_player_event(PlayerEvent::Position(Some(100.0)));

        shell.video.playing.set(false);
        shell.tick_app();
        assert!(shell.video.playing.get(), "the tick that shows the hint");
        assert!(shell.app.skip_hint().is_some());

        shell.video.playing.set(false);
        shell.tick_app();
        assert!(
            !shell.video.playing.get(),
            "a tick with the hint still shown"
        );
    }

    #[test]
    fn a_position_event_syncs_the_ui_while_a_step_pill_shows() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        play_the_first_of_two_episodes(&mut shell);
        shell.on_player_event(PlayerEvent::Duration(Some(1_440.0)));

        shell.video.playing.set(false);
        shell.on_player_event(PlayerEvent::Position(Some(100.0)));
        assert!(
            !shell.video.playing.get(),
            "a position with nothing showing it"
        );

        shell.dispatch(Action::Left, Source::Gamepad);
        assert!(shell.app.seek_pill().is_some() && !shell.app.osd_visible());
        shell.video.playing.set(false);
        shell.on_player_event(PlayerEvent::Position(Some(90.0)));
        assert!(
            shell.video.playing.get(),
            "a position while the step pill shows"
        );
    }

    #[test]
    fn the_chapter_list_syncs_the_ui_while_the_bottom_panel_shows() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        play_the_first_of_two_episodes(&mut shell);
        shell.on_player_event(PlayerEvent::Duration(Some(1_440.0)));
        shell.dispatch(Action::Confirm, Source::Gamepad);
        shell.dispatch(Action::Confirm, Source::Gamepad);
        assert!(shell.app.paused());
        shell.video.playing.set(false);
        shell.on_player_event(PlayerEvent::Chapters(chapters_of(&[
            ("Prologue", 0.0),
            ("Part A", 90.0),
            ("Part B", 674.0),
            ("Epilogue", 1_265.0),
        ])));
        assert!(
            shell.video.playing.get(),
            "a chapter list while the paused OSD shows"
        );
        assert!(
            shell
                .app
                .osd_hints()
                .iter()
                .any(|hint| hint.label == "Chapter"),
            "{:?}",
            shell.app.osd_hints()
        );
    }

    /// mpv's English full subtitles track 3, which a replay shows.
    fn english_subtitles() -> Track {
        Track {
            id: 3,
            kind: TrackKind::Sub,
            lang: Some("eng".to_owned()),
            title: None,
            codec: None,
            channels: None,
            default: false,
            forced: false,
            external: false,
            hearing_impaired: false,
        }
    }

    /// Plays the first of two episodes, 1440 s long, at 300 s, with `english_subtitles` its only
    /// subtitle track and no subtitles showing.
    fn play_at_300_s_without_subtitles(shell: &mut Shell) {
        play_the_first_of_two_episodes(shell);
        shell.on_player_event(PlayerEvent::Duration(Some(1_440.0)));
        shell.on_player_event(PlayerEvent::Tracks(TracksPlaying {
            rule: Rule::Defaults,
            audio: None,
            sub: None,
            subs: vec![english_subtitles()],
        }));
        shell.on_player_event(PlayerEvent::Position(Some(300.0)));
    }

    #[test]
    fn a_tick_that_ends_a_replay_syncs_the_ui() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        play_at_300_s_without_subtitles(&mut shell);
        shell.dispatch(Action::Left, Source::Gamepad);
        assert_eq!(
            shell.app.tracks().and_then(|tracks| tracks.sub.as_ref()),
            Some(&english_subtitles()),
            "the Left starts a replay"
        );
        shell.on_player_event(PlayerEvent::Position(Some(290.0)));
        shell.tick_app();
        shell.on_player_event(PlayerEvent::Position(Some(300.0)));

        shell.video.playing.set(false);
        shell.tick_app();
        assert_eq!(
            shell.app.tracks().and_then(|tracks| tracks.sub.as_ref()),
            None,
            "the tick at the mark ends the replay"
        );
        assert!(shell.video.playing.get(), "the tick that ends the replay");
    }

    #[test]
    fn a_replay_rewrites_the_info_rows_at_its_start_and_its_end() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        play_at_300_s_without_subtitles(&mut shell);
        shell.dispatch(Action::ToggleInfo, Source::Gamepad);
        assert!(shell.app.info_visible());

        shell.info_refreshed_at = Some(Duration::MAX);
        shell.dispatch(Action::Left, Source::Gamepad);
        assert_eq!(
            shell.app.tracks().and_then(|tracks| tracks.sub.as_ref()),
            Some(&english_subtitles()),
            "the Left starts a replay"
        );
        assert_ne!(
            shell.info_refreshed_at,
            Some(Duration::MAX),
            "the Left rewrites the rows"
        );

        shell.on_player_event(PlayerEvent::Position(Some(290.0)));
        shell.tick_app();
        shell.dispatch(Action::Confirm, Source::Gamepad);
        shell.dispatch(Action::Confirm, Source::Gamepad);
        assert!(shell.app.paused());
        shell.on_player_event(PlayerEvent::Position(Some(300.0)));
        shell.info_refreshed_at = Some(Duration::MAX);
        shell.tick_app();
        assert_eq!(
            shell.app.tracks().and_then(|tracks| tracks.sub.as_ref()),
            None,
            "the tick at the mark ends the replay while paused"
        );
        assert_ne!(
            shell.info_refreshed_at,
            Some(Duration::MAX),
            "the tick at the mark rewrites the rows"
        );
    }

    #[test]
    fn with_the_test_redraw_hook_on_a_replay_leaves_the_info_rows_as_they_are() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        shell.test_redraw = TestRedraw::new(true);
        play_at_300_s_without_subtitles(&mut shell);
        shell.dispatch(Action::ToggleInfo, Source::Gamepad);

        shell.info_refreshed_at = Some(Duration::MAX);
        shell.dispatch(Action::Left, Source::Gamepad);
        assert_eq!(
            shell.app.tracks().and_then(|tracks| tracks.sub.as_ref()),
            Some(&english_subtitles()),
            "the Left starts a replay"
        );
        assert_eq!(shell.info_refreshed_at, Some(Duration::MAX));
    }

    #[test]
    fn a_tick_after_the_edge_moves_a_pixel_syncs_the_ui() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        play_the_first_of_two_episodes(&mut shell);
        shell.on_player_event(PlayerEvent::Chapters(chapters_of(&[
            ("Prologue", 0.0),
            ("Opening", 90.0),
            ("Part A", 170.0),
        ])));
        shell.on_player_event(PlayerEvent::Duration(Some(1_440.0)));
        shell.on_player_event(PlayerEvent::Started);
        shell.on_player_event(PlayerEvent::Position(Some(100.0)));
        shell.app.set_hint_pixels(240.0, 1.0);
        shell.tick_app();
        assert!(shell.app.skip_hint().is_some());

        shell.on_player_event(PlayerEvent::Position(Some(100.1)));
        shell.video.playing.set(false);
        shell.tick_app();
        assert!(
            !shell.video.playing.get(),
            "a tick 0.1 s on, a third of a pixel"
        );

        shell.on_player_event(PlayerEvent::Position(Some(101.1)));
        shell.video.playing.set(false);
        shell.tick_app();
        assert!(shell.video.playing.get(), "a tick 1 s on, three pixels");
    }

    #[test]
    fn a_tick_hands_the_core_the_hints_pixels() {
        draw_off_screen();
        let window = AppWindow::new().expect("an off-screen window");
        show_at(&window, profile("legion-go-2").expect("a known profile"));
        finish_animations();
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        shell.window = window.as_weak();
        play_the_first_of_two_episodes(&mut shell);
        shell.on_player_event(PlayerEvent::Chapters(chapters_of(&[
            ("Prologue", 0.0),
            ("Opening", 90.0),
            ("Part A", 170.0),
        ])));
        shell.on_player_event(PlayerEvent::Duration(Some(1_440.0)));
        shell.on_player_event(PlayerEvent::Started);
        shell.on_player_event(PlayerEvent::Position(Some(100.0)));
        shell.tick_app();
        assert!(shell.app.skip_hint().is_some());

        // 0.25 s of the 77 s count: under a logical pixel, over a physical one.
        shell.on_player_event(PlayerEvent::Position(Some(100.25)));
        shell.tick_app();

        assert_eq!(
            Some(window.get_skip_hint_time_left()),
            shell.app.hint_time_left()
        );
    }

    #[test]
    fn the_window_line_holds_what_the_window_has_when_written() {
        draw_off_screen();
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        let window = open_window(&shell.report).expect("an off-screen window");
        let screen = profile("legion-go-2").expect("a known profile");
        show_at(&window, screen);
        shell.window = window.as_weak();
        let screen_size = PhysicalSize::new(screen.width, screen.height);
        shell.window_fit = WindowFit::Fitted {
            fit: Fit {
                screen: screen_size,
                before: screen_size,
                fitted: true,
            },
            at: Instant::now()
                .checked_sub(WINDOW_REPORT_DELAY)
                .expect("the clock is older than the report delay"),
        };

        window
            .window()
            .dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.5 });
        shell.fit_window();

        let lines = report_lines(&shell.report, data.path());
        let window_line = lines
            .iter()
            .find(|line| line.contains("  window: "))
            .unwrap_or_else(|| panic!("no window line in {lines:?}"));
        assert!(
            window_line.ends_with(concat!(
                " scale=1.5 test_redraw=no min_size=none max_size=none fullscreen=no",
                " app_id=io.github.marc0der.Shuriken"
            )),
            "{window_line}"
        );
    }

    #[test]
    fn a_chapters_event_reaches_the_segments_line() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());
        play_the_first_of_two_episodes(&mut shell);

        shell.on_player_event(PlayerEvent::Chapters(chapters_of(&[
            ("Opening", 0.0),
            ("Part A", 90.0),
        ])));
        shell.on_player_event(PlayerEvent::Duration(Some(1_440.0)));
        shell.tick_app();

        let lines = report_lines(&shell.report, data.path());
        assert!(
            lines
                .iter()
                .any(|line| line.contains("  segments: chapters=2 ")),
            "{lines:?}"
        );
    }

    #[test]
    fn a_tap_on_the_skip_hint_dispatches_its_action() {
        let data = tempfile::tempdir().expect("a temp folder");
        let mut shell = shell_without_a_window(data.path());

        shell.tap_skip_hint();

        assert_eq!(shell.last_input, "touch:TapSkipHint");
    }

    #[test]
    fn the_stop_line_fields_follow_the_stop() {
        let stopped = Stopped {
            watched: false,
            unfinished: true,
            position: Some(754),
            duration: None,
        };

        assert_eq!(
            stopped_fields(&stopped),
            [
                ("watched", "no".to_owned()),
                ("unfinished", "yes".to_owned()),
                ("position", "754".to_owned()),
                ("duration", "unknown".to_owned()),
            ]
        );
    }

    #[test]
    fn the_mark_line_field_follows_the_mark() {
        assert_eq!(
            marked_fields(Mark::Watched),
            [("mark", "watched".to_owned())]
        );
        assert_eq!(
            marked_fields(Mark::Unwatched),
            [("mark", "unwatched".to_owned())]
        );
    }

    #[test]
    fn the_process_started_its_elapsed_time_before_now() {
        let now = UNIX_EPOCH + Duration::from_millis(1_765_540_002_500);

        assert_eq!(
            unix_millis_at_start(now, Duration::from_millis(2_500)),
            1_765_540_000_000
        );
    }

    #[test]
    fn a_clock_before_the_epoch_starts_the_process_at_zero() {
        let before_epoch = UNIX_EPOCH - Duration::from_secs(1);

        assert_eq!(unix_millis_at_start(before_epoch, Duration::ZERO), 0);
    }

    #[test]
    fn a_process_older_than_the_clock_starts_at_zero() {
        let now = UNIX_EPOCH + Duration::from_millis(100);

        assert_eq!(unix_millis_at_start(now, Duration::from_secs(5)), 0);
    }

    #[test]
    fn only_the_value_1_enables_the_probe() {
        assert!(probe_enabled(Some(OsStr::new("1"))));
        assert!(!probe_enabled(None));
        assert!(!probe_enabled(Some(OsStr::new(""))));
        assert!(!probe_enabled(Some(OsStr::new("0"))));
        assert!(!probe_enabled(Some(OsStr::new("yes"))));
    }
}
