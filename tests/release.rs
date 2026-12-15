//! The release guards of `specs/010-versioned-releases.md` (FR-2 and Acceptance criteria).

const CARGO_TOML: &str = include_str!("../Cargo.toml");

/// The lines of the `[package]` table of the manifest text, up to the next table.
fn package_table(manifest: &str) -> Vec<&str> {
    manifest
        .lines()
        .skip_while(|line| line.trim() != "[package]")
        .skip(1)
        .take_while(|line| !line.trim_start().starts_with('['))
        .map(str::trim)
        .collect()
}

#[test]
fn the_shuriken_package_is_never_published() {
    assert!(package_table(CARGO_TOML).contains(&"publish = false"));
}

#[test]
fn package_table_stops_at_the_next_table() {
    let manifest = "[package]\nname = \"shuriken\"\n\n[workspace]\npublish = false\n";
    assert_eq!(package_table(manifest), ["name = \"shuriken\"", ""]);
}
