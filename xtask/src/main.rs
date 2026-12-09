mod run;
mod steel_thread;

use std::env;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use run::RunError;
use steel_thread::CheckFailure;
use xtask::profiles::{self, DEFAULT_PROFILE};

const UI_CHECK: &str = "ui-check";
const UI_EVIDENCE: &str = "ui-evidence";

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  ui-check                   run the steel-thread steps in headless Gamescope at the default profile
  ui-evidence [<profile>...] take screenshots of every step at the named profiles, or at all of them";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let Some((command, profiles)) = parse_command(&arguments) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let interrupted = Arc::new(AtomicBool::new(false));
    let handler_flag = Arc::clone(&interrupted);
    if let Err(error) = ctrlc::set_handler(move || handler_flag.store(true, Ordering::Relaxed)) {
        eprintln!("{command}: cannot handle SIGINT and SIGTERM: {error}");
        return ExitCode::FAILURE;
    }
    let outcome = if command == UI_CHECK {
        ui_check(&interrupted)
    } else {
        run::evidence(profiles, &interrupted).map(|_| Vec::new())
    };
    match outcome {
        Ok(failures) if failures.is_empty() => ExitCode::SUCCESS,
        Ok(failures) => {
            for failure in &failures {
                eprintln!("{command}: {failure}");
            }
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{command}: {error}");
            ExitCode::from(exit_status(&error))
        }
    }
}

/// The command `arguments` name and the profiles they pass it, or `None` when they name no
/// command or pass `ui-check` anything.
fn parse_command(arguments: &[String]) -> Option<(&'static str, &[String])> {
    match arguments.split_first()? {
        (command, []) if command == UI_CHECK => Some((UI_CHECK, &[])),
        (command, profiles) if command == UI_EVIDENCE => Some((UI_EVIDENCE, profiles)),
        _ => None,
    }
}

/// Runs the repository steps at the default profile and checks its evidence against ST-2,
/// returning every failed check.
fn ui_check(interrupted: &Arc<AtomicBool>) -> Result<Vec<CheckFailure>, RunError> {
    let default = profiles::profile(DEFAULT_PROFILE)?;
    let evidence = run::evidence(&[default.name.to_owned()], interrupted)?;
    Ok(evidence
        .iter()
        .flat_map(|(profile, folder)| steel_thread::check(profile, folder))
        .collect())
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

    fn arguments(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn ui_check_takes_no_arguments() {
        assert_eq!(
            parse_command(&arguments(&["ui-check"])),
            Some((UI_CHECK, &[][..]))
        );
        assert_eq!(parse_command(&arguments(&["ui-check", "tv-720"])), None);
    }

    #[test]
    fn ui_evidence_passes_on_its_profiles() {
        let words = arguments(&["ui-evidence", "tv-720", "deck-lcd"]);

        assert_eq!(parse_command(&words), Some((UI_EVIDENCE, &words[1..])));
    }

    #[test]
    fn no_command_or_an_unknown_one_parses_to_nothing() {
        assert_eq!(parse_command(&[]), None);
        assert_eq!(parse_command(&arguments(&["ui-test"])), None);
    }

    #[test]
    fn usage_names_both_commands() {
        assert!(USAGE.contains("ui-check"));
        assert!(USAGE.contains("ui-evidence"));
    }
}
