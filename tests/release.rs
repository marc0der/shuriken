//! The release guards of `specs/010-versioned-releases.md` (FR-2 and Acceptance criteria) and the
//! release notes of `specs/014-devel-channel.md` (FR-11).

use std::process::Command;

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

/// The start of the notes that the `Release` workflow passes to `gh release create` for the new
/// `tag`, with the `published` tags listed by GitHub. Runs the workflow's own lines under
/// `bash -e`, GitHub's shell for a step that names none, below a shell function `gh`.
fn notes_start(published: &[&str], tag: &str) -> String {
    let mut lines = Vec::new();
    let mut past_the_reset = false;
    for line in RELEASE_WORKFLOW
        .lines()
        .skip_while(|line| !line.trim().starts_with("releases=\"$(gh release list"))
    {
        lines.push(line);
        past_the_reset |= line.trim() == "notes_start=()";
        if past_the_reset && line.trim() == "fi" {
            break;
        }
    }
    let script = format!(
        "gh() {{ printf '%s\\n' {}; }}\nTAG='{tag}'\n{}\necho \"${{notes_start[*]}}\"",
        published
            .iter()
            .map(|published_tag| format!("'{published_tag}'"))
            .collect::<Vec<_>>()
            .join(" "),
        lines.join("\n")
    );
    let output = Command::new("bash")
        .args(["-e", "-c", &script])
        .env_remove("BASH_ENV")
        .output()
        .expect("bash runs the lines of the release workflow");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout)
        .expect("the start of the notes is UTF-8")
        .trim_end_matches('\n')
        .to_owned()
}

#[test]
fn the_release_notes_start_at_the_previous_published_tag() {
    assert_eq!(
        notes_start(
            &["v0.1.0", "v0.9.0", "v0.10.0", "devel", "v0.2.0-rc1"],
            "v0.10.1"
        ),
        "--notes-start-tag v0.10.0"
    );
    assert_eq!(
        notes_start(&["v0.2.0", "v0.9.0"], "v0.10.0"),
        "--notes-start-tag v0.9.0"
    );
    assert_eq!(
        notes_start(&["v0.1.0", "v0.3.0"], "v0.2.0"),
        "--notes-start-tag v0.1.0"
    );
    assert_eq!(notes_start(&["devel"], "v0.1.0"), "");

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
