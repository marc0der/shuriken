use std::cell::RefCell;
use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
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
            PlayerEvent::Started => return,
        };
        self.apply(&commands);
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
        self.app.finish_scan(scan.videos);
        self.sync();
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

    fn dispatch(&mut self, action: Action, _source: Source) {
        let commands = self.app.handle(action);
        self.apply(&commands);
        self.sync();
    }

    fn apply(&mut self, commands: &[Command]) {
        for command in commands {
            if let Err(error) = self.player.apply(command) {
                self.report.error(&error.to_string());
            }
            if *command == Command::Quit
                && let Err(error) = slint::quit_event_loop()
            {
                self.report.error(&format!("quit: {error}"));
            }
        }
    }

    fn sync(&self) {
        self.video.playing.set(self.app.screen() == Screen::Playing);
        if let Some(window) = self.window.upgrade() {
            ui::sync(&window, &self.app);
        }
    }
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
    if let Err(error) = video::install(
        &window,
        player.mpv_handle(),
        report.clone(),
        Rc::clone(&video_state),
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
        process_start,
    }));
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
    let shell = shell.borrow();
    let exit_code = match event_loop {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            shell.report.error(&format!("event loop: {error}"));
            ExitCode::FAILURE
        }
    };
    shell.report.flush();
    exit_code
}
