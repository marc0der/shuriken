//! The Flatpak package's build commands (`specs/009-flatpak-package.md`).

use std::path::Path;
use std::process::Command;

/// The repository root, which every path of the Flatpak commands is relative to.
const REPOSITORY_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// The command that writes the crate list `flatpak/cargo-sources.json` from `Cargo.lock` (FR-7).
pub fn sources_command() -> Command {
    let mut command = Command::new("flatpak-cargo-generator");
    command
        .args(["Cargo.lock", "-o", "flatpak/cargo-sources.json"])
        .current_dir(Path::new(REPOSITORY_ROOT));
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatpak_sources_runs_the_cargo_generator() {
        assert_eq!(sources_command().get_program(), "flatpak-cargo-generator");
    }

    #[test]
    fn flatpak_sources_writes_the_crate_list_from_the_lock_file() {
        let command = sources_command();

        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["Cargo.lock", "-o", "flatpak/cargo-sources.json"]
        );
    }

    #[test]
    fn flatpak_sources_runs_in_the_repository_root() {
        let command = sources_command();
        let folder = command.get_current_dir().unwrap();

        assert!(folder.join("Cargo.lock").is_file(), "{}", folder.display());
        assert!(folder.join("flatpak").is_dir(), "{}", folder.display());
    }
}
