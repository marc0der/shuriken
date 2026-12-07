use std::cell::RefCell;
use std::env;
use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::{Rc, Weak};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Timer, TimerMode};

use shuriken::app::{Action, App, Command, Screen};
use shuriken::diag::{self, Report};
use shuriken::input::gamepad::Pads;
use shuriken::input::{self, ListGesture, Source};
use shuriken::library::Scan;
use shuriken::platform::Fit;
use shuriken::player::{Player, PlayerEvent};
use shuriken::ui::{self, AppWindow};
use shuriken::video::{self, VideoState};
use shuriken::{library, platform};

const TICK_INTERVAL: Duration = Duration::from_millis(8);
const WINDOW_REPORT_DELAY: Duration = Duration::from_millis(500);
const AUTO_LINE_INTERVAL: Duration = Duration::from_secs(15);
const INFO_REFRESH_INTERVAL: Duration = Duration::from_secs(1);
const NO_INPUT: &str = "none";
const PROBE_VARIABLE: &str = "SHURIKEN_PROBE";

/// Where the window stands in being sized to its monitor and reported.
#[derive(Debug, Clone, Copy)]
enum WindowFit {
    Pending,
    Fitted { fit: Fit, at: Instant },
    Reported,
}

/// The state the UI thread owns, driven by the event-loop timer.
struct Shell {
    app: App,
    report: Report,
    player: Player,
    window: slint::Weak<AppWindow>,
    scan_result: Receiver<Scan>,
    list_gesture: ListGesture,
    pads: Pads,
    video: Rc<VideoState>,
    window_fit: WindowFit,
    last_input: String,
    sampled_at: Duration,
    next_auto_line: Option<Duration>,
    /// When `info-text` was last written; `None` while the info panel is hidden.
    info_refreshed_at: Option<Duration>,
    /// The file count of a finished scan whose first frame has not been drawn yet.
    list_ready_pending: Option<usize>,
    /// Whether `SHURIKEN_PROBE=1` turned on the first-frame probe.
    probe_enabled: bool,
    process_start: Instant,
}

impl Shell {
    fn tick(&mut self) {
        diag::record_tick();
        self.fit_window();
        if let Ok(scan) = self.scan_result.try_recv() {
            self.finish_scan(scan);
        }
        for event in self.player.poll() {
            self.on_player_event(event);
        }
        for action in self.pads.poll(self.process_start.elapsed()) {
            self.dispatch(action, Source::Gamepad);
        }
        self.write_due_auto_line();
        self.refresh_info_panel();
    }

    fn write_due_auto_line(&mut self) {
        let Some(due) = self.next_auto_line else {
            return;
        };
        if self.process_start.elapsed() >= due {
            self.write_playback_line("auto");
            self.next_auto_line = Some(due + AUTO_LINE_INTERVAL);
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
                self.next_auto_line = Some(self.sampled_at + AUTO_LINE_INTERVAL);
            }
            (true, false) => self.write_stop_line(),
            _ => {}
        }
    }

    fn write_stop_line(&mut self) {
        self.write_playback_line("stop");
        self.next_auto_line = None;
    }

    /// Writes the `stop` line for playback the closed window cut short, then flushes the report.
    fn finish_session(&mut self) {
        if self.next_auto_line.is_some() {
            self.write_stop_line();
        }
        self.report.flush();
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
                if let Some(fit) = platform::fit_to_monitor(window.window()) {
                    self.window_fit = WindowFit::Fitted {
                        fit,
                        at: Instant::now(),
                    };
                }
            }
            WindowFit::Fitted { fit, at } if at.elapsed() >= WINDOW_REPORT_DELAY => {
                let after = window.window().size();
                self.report
                    .line("window", &platform::size_fields(&fit, after));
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
                return;
            }
        };
        self.apply(&commands);
        self.follow_playback(was_playing);
        self.sync();
    }

    fn finish_scan(&mut self, scan: Scan) {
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
        self.app.finish_scan(scan.videos);
        self.sync();
    }

    /// Writes the `startup` line once, after the first frame that shows the finished scan.
    fn after_frame(&mut self) {
        if let Some(files) = self.list_ready_pending.take() {
            self.report.line(
                "startup",
                &startup_fields(self.process_start.elapsed(), files),
            );
        }
    }

    fn list_press(&mut self, y: f32) {
        self.list_gesture.press(y);
    }

    fn list_move(&mut self, y: f32) {
        if let Some(action) = self.list_gesture.moved(y) {
            self.dispatch(action, Source::Touch);
        }
    }

    fn list_release(&mut self) {
        if let Some(action) = self.list_gesture.release() {
            self.dispatch(action, Source::Touch);
        }
    }

    fn tap_video(&mut self) {
        let at = self.process_start.elapsed();
        self.dispatch(Action::TapVideo(at), Source::Touch);
    }

    fn set_page_rows(&mut self, page_rows: i32) {
        self.app
            .set_page_rows(usize::try_from(page_rows).unwrap_or(0));
        self.sync();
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
                Command::Quit => {
                    if self.is_playing() {
                        self.write_stop_line();
                    }
                    if let Err(error) = slint::quit_event_loop() {
                        self.report.error(&format!("quit: {error}"));
                    }
                }
                _ => {}
            }
        }
    }

    fn sync(&mut self) {
        self.video.playing.set(self.is_playing());
        if let Some(window) = self.window.upgrade() {
            ui::sync(&window, &self.app);
        }
        self.refresh_info_panel();
    }

    /// Writes `info-text` when the panel appears and then every second while it stays visible.
    fn refresh_info_panel(&mut self) {
        if !self.app.info_visible() {
            self.info_refreshed_at = None;
            return;
        }
        let now = self.process_start.elapsed();
        let due = self
            .info_refreshed_at
            .is_none_or(|at| now.saturating_sub(at) >= INFO_REFRESH_INTERVAL);
        if !due {
            return;
        }
        self.info_refreshed_at = Some(now);
        if let Some(window) = self.window.upgrade() {
            window.set_info_text(self.info_text().into());
        }
    }

    fn info_text(&self) -> String {
        let title = self.app.playing().map_or("", |video| video.name.as_str());
        diag::panel_text(
            title,
            self.video.display.get().as_str(),
            self.player.stats(),
            diag::cpu_percent(),
            &self.last_input,
        )
    }
}

fn probe_enabled(value: Option<&OsStr>) -> bool {
    value.is_some_and(|value| value == "1")
}

fn startup_fields(list_ready: Duration, files: usize) -> [(&'static str, String); 2] {
    [
        ("list_ready_ms", list_ready.as_millis().to_string()),
        ("files", files.to_string()),
    ]
}

fn spawn_scan(media_folder: PathBuf) -> io::Result<Receiver<Scan>> {
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("scan".to_owned())
        .spawn(move || {
            // The receiver is gone only when the UI has already exited.
            let _ = sender.send(library::scan(&media_folder));
        })?;
    Ok(receiver)
}

/// Reports `text` and stops mpv, so that its threads cannot outlive the exit handlers.
fn exit_before_render(report: &Report, player: Player, text: &str) -> ExitCode {
    report.error(text);
    report.flush();
    player.shutdown();
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    let wayland_switch = platform::switch_to_gamescope_wayland();
    let probe_enabled = probe_enabled(env::var_os(PROBE_VARIABLE).as_deref());
    let process_start = Instant::now();
    let data_dir = diag::data_dir();
    let report = Report::create(data_dir.as_deref());
    report.line("app", &[("version", env!("CARGO_PKG_VERSION"))]);
    report.line("env", &diag::env_fields(|name| env::var_os(name)));
    report.line("platform", &wayland_switch.report_fields());
    let media_folder = match library::media_folder(env::args_os()) {
        Ok(folder) => folder,
        Err(error) => {
            report.error(&error.to_string());
            report.flush();
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = diag::spawn_cpu_sampler() {
        report.error(&format!("cpu sampler: {error}"));
    }
    let mpv_log = data_dir.map(|folder| folder.join(diag::MPV_LOG_FILE));
    let player = match Player::new(mpv_log.as_deref()) {
        Ok(player) => player,
        Err(error) => {
            report.error(&format!("player: {error}"));
            report.flush();
            return ExitCode::FAILURE;
        }
    };
    report.line(
        "player",
        &[
            ("vo", "libmpv"),
            ("hwdec", player.hwdec()),
            ("keep_open", "yes"),
        ],
    );
    let window = match platform::select_backend().and_then(|()| AppWindow::new()) {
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
    let scan_result = match spawn_scan(media_folder.clone()) {
        Ok(receiver) => receiver,
        Err(error) => {
            return exit_before_render(&report, player, &format!("scan thread: {error}"));
        }
    };

    let pads = Pads::new(report.clone());
    let shell = Rc::new(RefCell::new(Shell {
        app: App::new(&media_folder),
        report,
        player,
        window: window.as_weak(),
        scan_result,
        list_gesture: ListGesture::default(),
        pads,
        video: video_state,
        window_fit: WindowFit::Pending,
        last_input: NO_INPUT.to_owned(),
        sampled_at: Duration::ZERO,
        next_auto_line: None,
        info_refreshed_at: None,
        list_ready_pending: None,
        probe_enabled,
        process_start,
    }));
    *framed_shell.borrow_mut() = Rc::downgrade(&shell);
    let tick_timer = Timer::default();
    let ticked_shell = Rc::clone(&shell);
    tick_timer.start(TimerMode::Repeated, TICK_INTERVAL, move || {
        ticked_shell.borrow_mut().tick();
    });

    let keyed_shell = Rc::clone(&shell);
    window.on_key(move |text| {
        if let Some(action) = input::map_key(&text) {
            keyed_shell.borrow_mut().dispatch(action, Source::Keyboard);
        }
    });

    let pressed_shell = Rc::clone(&shell);
    window.on_list_press(move |y| pressed_shell.borrow_mut().list_press(y));
    let moved_shell = Rc::clone(&shell);
    window.on_list_move(move |y| moved_shell.borrow_mut().list_move(y));
    let released_shell = Rc::clone(&shell);
    window.on_list_release(move |_y| released_shell.borrow_mut().list_release());
    let tapped_shell = Rc::clone(&shell);
    window.on_tap_video(move || tapped_shell.borrow_mut().tap_video());
    let back_shell = Rc::clone(&shell);
    window.on_back_clicked(move || {
        back_shell
            .borrow_mut()
            .dispatch(Action::Back, Source::Touch);
    });
    let resized_shell = Rc::clone(&shell);
    window.on_page_rows_changed(move |page_rows| {
        resized_shell.borrow_mut().set_page_rows(page_rows);
    });

    // A `changed` handler fires only on a later change, so seed the size the window starts with.
    shell.borrow_mut().set_page_rows(window.get_page_rows());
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
    use super::*;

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
    fn only_the_value_1_enables_the_probe() {
        assert!(probe_enabled(Some(OsStr::new("1"))));
        assert!(!probe_enabled(None));
        assert!(!probe_enabled(Some(OsStr::new(""))));
        assert!(!probe_enabled(Some(OsStr::new("0"))));
        assert!(!probe_enabled(Some(OsStr::new("yes"))));
    }
}
