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

use shuriken::app::{Action, App, Command};
use shuriken::diag::{self, Report};
use shuriken::input::{self, Source};
use shuriken::library::Scan;
use shuriken::ui::{self, AppWindow};
use shuriken::{library, platform};

const TICK_INTERVAL: Duration = Duration::from_millis(8);

/// The state the UI thread owns, driven by the event-loop timer.
struct Shell {
    app: App,
    report: Report,
    window: slint::Weak<AppWindow>,
    scan_result: Receiver<Scan>,
    #[expect(
        dead_code,
        reason = "the startup line's list_ready_ms will measure from it"
    )]
    process_start: Instant,
}

impl Shell {
    fn tick(&mut self) {
        diag::record_tick();
        if let Ok(scan) = self.scan_result.try_recv() {
            self.finish_scan(scan);
        }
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

    fn dispatch(&mut self, action: Action, _source: Source) {
        let commands = self.app.handle(action);
        self.apply(&commands);
        self.sync();
    }

    fn apply(&self, commands: &[Command]) {
        for command in commands {
            if *command == Command::Quit
                && let Err(error) = slint::quit_event_loop()
            {
                self.report.error(&format!("quit: {error}"));
            }
        }
    }

    fn sync(&self) {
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

fn main() -> ExitCode {
    let wayland_switch = platform::switch_to_gamescope_wayland();
    let process_start = Instant::now();
    let report = Report::create(diag::data_dir().as_deref());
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
    let window = match platform::select_backend().and_then(|()| AppWindow::new()) {
        Ok(window) => window,
        Err(error) => {
            report.error(&format!("window: {error}"));
            report.flush();
            return ExitCode::FAILURE;
        }
    };
    let scan_result = match spawn_scan(media_folder.clone()) {
        Ok(receiver) => receiver,
        Err(error) => {
            report.error(&format!("scan thread: {error}"));
            report.flush();
            return ExitCode::FAILURE;
        }
    };

    let shell = Rc::new(RefCell::new(Shell {
        app: App::new(&media_folder),
        report,
        window: window.as_weak(),
        scan_result,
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

    shell.borrow().sync();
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
