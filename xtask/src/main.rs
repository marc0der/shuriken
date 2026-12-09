mod run;

use std::env;
use std::process::ExitCode;

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  ui-check                   run the steel-thread steps in headless Gamescope at the default profile
  ui-evidence [<profile>...] take screenshots of every step at the named profiles, or at all of them";

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments.split_first() {
        Some((command, profiles)) if command == "ui-evidence" => match run::evidence(profiles) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("ui-evidence: {error}");
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_names_both_commands() {
        assert!(USAGE.contains("ui-check"));
        assert!(USAGE.contains("ui-evidence"));
    }
}
