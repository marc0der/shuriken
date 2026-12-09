mod run;

use std::env;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use run::RunError;

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  ui-check                   run the steel-thread steps in headless Gamescope at the default profile
  ui-evidence [<profile>...] take screenshots of every step at the named profiles, or at all of them";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments.split_first() {
        Some((command, profiles)) if command == "ui-evidence" => {
            let interrupted = Arc::new(AtomicBool::new(false));
            let handler_flag = Arc::clone(&interrupted);
            if let Err(error) =
                ctrlc::set_handler(move || handler_flag.store(true, Ordering::Relaxed))
            {
                eprintln!("ui-evidence: cannot handle SIGINT and SIGTERM: {error}");
                return ExitCode::FAILURE;
            }
            match run::evidence(profiles, &interrupted) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("ui-evidence: {error}");
                    ExitCode::from(exit_status(&error))
                }
            }
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// The shell's status for a run ended by SIGINT, which an interrupted run exits with.
const INTERRUPTED_STATUS: u8 = 130;

fn exit_status(error: &RunError) -> u8 {
    if error.is_interrupted() {
        INTERRUPTED_STATUS
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_interrupted_run_exits_with_130() {
        assert_eq!(exit_status(&RunError::Interrupted), 130);
    }

    #[test]
    fn a_failed_run_exits_with_1() {
        let error = RunError::NotQuit {
            timeout: std::time::Duration::from_secs(5),
        };

        assert_eq!(exit_status(&error), 1);
    }

    #[test]
    fn a_run_failed_at_a_profile_exits_with_1() {
        let error = RunError::ProfilesFailed {
            profiles: vec!["tv-720"],
        };

        assert_eq!(exit_status(&error), 1);
    }

    #[test]
    fn usage_names_both_commands() {
        assert!(USAGE.contains("ui-check"));
        assert!(USAGE.contains("ui-evidence"));
    }
}
