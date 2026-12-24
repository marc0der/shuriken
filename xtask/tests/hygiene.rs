//! `cargo xtask hygiene` as a process (`specs/023-code-hygiene.md`, Errors and FR-10).

use std::process::Command;

#[test]
fn hygiene_without_rg_exits_with_1_naming_rg() {
    let empty = tempfile::tempdir().unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("hygiene")
        .env("PATH", empty.path())
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{:?}: {stderr}",
        output.status
    );
    assert!(stderr.starts_with("hygiene: cannot run rg"), "{stderr}");
}
