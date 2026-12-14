//! `cargo xtask flatpak` as a process (`specs/009-flatpak-package.md`, FR-8).

use std::env;
use std::fs;
use std::iter;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::process::Command;

const SIGTERM: i32 = 15;

/// A `git` that sends SIGTERM to the process that runs it and then fails, so a run that survives
/// the signal ends at once instead of going on to the build.
const GIT_SENDING_SIGTERM: &str = "#!/bin/sh\nkill -TERM \"$PPID\"\nexit 1\n";

#[test]
fn sigterm_ends_flatpak_while_a_tool_runs() {
    let tools = tempfile::tempdir().unwrap();
    let git = tools.path().join("git");
    fs::write(&git, GIT_SENDING_SIGTERM).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    let path = env::join_paths(
        iter::once(tools.path().to_owned())
            .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default())),
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("flatpak")
        .env("PATH", path)
        .output()
        .unwrap();

    assert_eq!(
        output.status.signal(),
        Some(SIGTERM),
        "{:?}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
