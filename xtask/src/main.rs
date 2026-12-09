use std::process::ExitCode;

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  ui-check                   run the steel-thread steps in headless Gamescope at the default profile
  ui-evidence [<profile>...] take screenshots of every step at the named profiles, or at all of them";

fn main() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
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
