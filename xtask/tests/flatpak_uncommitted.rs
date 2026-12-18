//! `cargo xtask flatpak` with an uncommitted crate list (`specs/014-devel-channel.md`, FR-12).

use std::env;
use std::fs;
use std::iter;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// A `git` whose `status` lists the crate list as changed, and which records in `marker` and fails
/// for any other command.
fn git_with_a_dirty_crate_list(marker: &Path) -> String {
    format!(
        "#!/bin/sh\n\
         if [ \"$1\" = status ]; then\n\
         echo ' M flatpak/cargo-sources.json'\n\
         exit 0\n\
         fi\n\
         printf '%s\\n' \"$*\" >> '{}'\n\
         exit 1\n",
        marker.display()
    )
}

#[test]
fn a_dirty_crate_list_stops_flatpak_before_any_other_command() {
    let tools = tempfile::tempdir().unwrap();
    let marker = tools.path().join("other-git-commands");
    let git = tools.path().join("git");
    fs::write(&git, git_with_a_dirty_crate_list(&marker)).unwrap();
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

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{:?}: {stderr}",
        output.status
    );
    assert!(
        stderr.contains("flatpak/cargo-sources.json has uncommitted changes"),
        "{stderr}"
    );
    assert!(
        !marker.exists(),
        "git ran after the status: {}",
        fs::read_to_string(&marker).unwrap_or_default()
    );
}
