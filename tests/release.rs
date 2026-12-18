//! The release guards of `specs/010-versioned-releases.md` (FR-2 and Acceptance criteria) and the
//! release notes of `specs/014-devel-channel.md` (FR-11).

const CARGO_TOML: &str = include_str!("../Cargo.toml");
const RELEASE_WORKFLOW: &str = include_str!("../.github/workflows/release.yml");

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

/// The lines of the shell command that starts with `start`, up to the first line without a
/// trailing backslash.
fn command<'a>(workflow: &'a str, start: &str) -> Vec<&'a str> {
    let mut command = Vec::new();
    for line in workflow
        .lines()
        .map(str::trim)
        .skip_while(|line| !line.starts_with(start))
    {
        command.push(line);
        if !line.ends_with('\\') {
            break;
        }
    }
    command
}

#[test]
fn the_release_notes_start_at_the_previous_published_tag() {
    let published = command(RELEASE_WORKFLOW, "releases=\"$(gh release list");
    assert!(
        published.concat().contains("--exclude-drafts"),
        "{published:?}"
    );
    assert!(RELEASE_WORKFLOW.contains(r#"grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' <<< "$releases""#));
    assert!(RELEASE_WORKFLOW.contains(r#"notes_start=(--notes-start-tag "$previous")"#));
    let create = command(RELEASE_WORKFLOW, "gh release create");
    assert!(create.contains(&"--generate-notes \\"), "{create:?}");
    assert!(create.contains(&r#""${notes_start[@]}" \"#), "{create:?}");
}

#[test]
fn command_stops_at_the_line_without_a_continuation() {
    let workflow = "  echo before\n  gh release create a \\\n    --b \\\n    --c\n  echo after\n";
    assert_eq!(
        command(workflow, "gh release create"),
        ["gh release create a \\", "--b \\", "--c"]
    );
}
