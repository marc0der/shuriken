use std::env;
use std::process::ExitCode;
use std::time::Instant;

use shuriken::diag::{self, Report};
use shuriken::{library, platform};

fn main() -> ExitCode {
    let wayland_switch = platform::switch_to_gamescope_wayland();
    let _process_start = Instant::now();
    let report = Report::create(diag::data_dir().as_deref());
    report.line("app", &[("version", env!("CARGO_PKG_VERSION"))]);
    report.line("env", &diag::env_fields(|name| env::var_os(name)));
    report.line("platform", &wayland_switch.report_fields());
    let _media_folder = match library::media_folder(env::args_os()) {
        Ok(folder) => folder,
        Err(error) => {
            report.error(&error.to_string());
            report.flush();
            return ExitCode::FAILURE;
        }
    };
    report.flush();
    ExitCode::SUCCESS
}
