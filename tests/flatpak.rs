use serde_json::Value;

const METAINFO: &str = include_str!("../flatpak/io.github.marc0der.Shuriken.metainfo.xml");
const CARGO_LOCK: &str = include_str!("../Cargo.lock");
const CRATE_LIST: &str = include_str!("../flatpak/cargo-sources.json");
const MANIFEST: &str = include_str!("../flatpak/io.github.marc0der.Shuriken.yaml");

/// The list entries of the top-level `finish-args` key of the manifest text, read past comment
/// and blank lines up to the next top-level line.
fn finish_args(manifest: &str) -> Vec<&str> {
    manifest
        .lines()
        .skip_while(|line| *line != "finish-args:")
        .skip(1)
        .map(|line| (line, line.trim()))
        .filter(|(_, entry)| !entry.is_empty() && !entry.starts_with('#'))
        .take_while(|(line, _)| line.starts_with(char::is_whitespace))
        .map(|(_, entry)| entry.strip_prefix("- ").unwrap_or(entry))
        .collect()
}

#[test]
fn finish_args_reads_entries_after_a_comment_and_a_blank_line() {
    let manifest = "id: io.github.marc0der.Shuriken
finish-args:
  - --share=ipc
  # Audio.
  - --socket=pulseaudio

  - --device=dri
# The Videos folder, read-only.
  - --filesystem=xdg-videos:ro
cleanup:
  - /include
";
    assert_eq!(
        finish_args(manifest),
        [
            "--share=ipc",
            "--socket=pulseaudio",
            "--device=dri",
            "--filesystem=xdg-videos:ro",
        ]
    );
}

#[test]
fn finish_args_keeps_a_line_without_a_list_dash() {
    let manifest = "finish-args:
  - --share=ipc
    --socket=x11
";
    assert_eq!(finish_args(manifest), ["--share=ipc", "--socket=x11"]);
}

#[test]
fn the_manifest_gives_exactly_the_permissions_of_fr_3() {
    let mut granted = finish_args(MANIFEST);
    granted.sort_unstable();
    let mut expected = [
        "--device=dri",
        "--device=input",
        "--filesystem=xdg-videos:ro",
        "--socket=x11",
        "--socket=wayland",
        "--socket=pulseaudio",
        "--share=ipc",
        "--require-version=1.16.0",
    ];
    expected.sort_unstable();
    assert_eq!(granted, expected);
}

/// The `version` attribute of the first `release` element, the newest release by AppStream order.
fn first_release_version(metainfo: &str) -> Option<&str> {
    let release = &metainfo[metainfo.find("<release ")?..];
    let release = &release[..release.find('>')?];
    let version = &release[release.find("version=\"")? + "version=\"".len()..];
    Some(&version[..version.find('"')?])
}

#[test]
fn the_first_metainfo_release_is_the_cargo_version() {
    assert_eq!(
        first_release_version(METAINFO),
        Some(env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn first_release_version_skips_the_releases_element_and_later_releases() {
    let metainfo = r#"<releases>
    <release date="2026-12-20" version="0.2.0"/>
    <release version="0.1.0" date="2026-12-14"/>
  </releases>"#;
    assert_eq!(first_release_version(metainfo), Some("0.2.0"));
}

/// The `<name> <version>` of each package with a `source` in the lock text that has no matching
/// entry in the crate list, by the check of `specs/009-flatpak-package.md`, Decisions, 'The crate list'.
fn unlisted_crates(lock: &str, list: &str) -> Vec<String> {
    let entries: Vec<Value> = serde_json::from_str(list).expect("the crate list is a JSON array");
    lock.split("[[package]]")
        .skip(1)
        .filter_map(|block| {
            let block = block.split("\n[").next().unwrap_or(block);
            let field = |key| lock_field(block, key);
            let source = field("source")?;
            let name = field("name").expect("a locked package has a name");
            let version = field("version").expect("a locked package has a version");
            let listed = if source.starts_with("registry+") {
                let url = format!("https://static.crates.io/crates/{name}/{name}-{version}.crate");
                entries.iter().any(|entry| {
                    entry["type"] == "archive"
                        && entry["url"] == url.as_str()
                        && entry["sha256"]
                            .as_str()
                            .is_some_and(|sum| field("checksum") == Some(sum))
                })
            } else if let Some((location, commit)) = source
                .strip_prefix("git+")
                .and_then(|git| git.split_once('#'))
            {
                let url = location.split('?').next().unwrap_or(location);
                entries.iter().any(|entry| {
                    entry["type"] == "git" && entry["url"] == url && entry["commit"] == commit
                })
            } else {
                false
            };
            (!listed).then(|| format!("{name} {version}"))
        })
        .collect()
}

/// The quoted value of a `<key> = "<value>"` line of a `Cargo.lock` package block.
fn lock_field<'a>(block: &'a str, key: &str) -> Option<&'a str> {
    block.lines().find_map(|line| {
        line.strip_prefix(key)?
            .strip_prefix(" = \"")?
            .strip_suffix('"')
    })
}

#[test]
fn every_locked_crate_is_in_the_crate_list() {
    let unlisted = unlisted_crates(CARGO_LOCK, CRATE_LIST);
    assert!(
        unlisted.is_empty(),
        "run `cargo xtask flatpak-sources`; flatpak/cargo-sources.json lacks {unlisted:?}"
    );
}

const FIXTURE_LOCK: &str = r#"version = 4

[[package]]
name = "ab_glyph"
version = "0.2.32"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "01c0457472c38ea5bd1c3b5ada5e368271cb550be7a4ca4a0b4634e9913f6cc2"
dependencies = [
 "owned_ttf_parser",
]

[[package]]
name = "shuriken"
version = "0.1.0"
dependencies = [
 "slint",
]

[[package]]
name = "slint"
version = "1.19.1"
source = "git+https://github.com/marc0der/slint?branch=femtovg-prefer-egl-1.19.1#1dd68f78a1e9fd49c3f73c419944dbbf243a5555"
"#;

const FIXTURE_CHECKSUM: &str = "01c0457472c38ea5bd1c3b5ada5e368271cb550be7a4ca4a0b4634e9913f6cc2";
const FIXTURE_COMMIT: &str = "1dd68f78a1e9fd49c3f73c419944dbbf243a5555";

const ARCHIVE_ENTRY: &str = r#"{
    "type": "archive",
    "archive-type": "tar-gzip",
    "url": "https://static.crates.io/crates/ab_glyph/ab_glyph-0.2.32.crate",
    "sha256": "01c0457472c38ea5bd1c3b5ada5e368271cb550be7a4ca4a0b4634e9913f6cc2",
    "dest": "cargo/vendor/ab_glyph-0.2.32"
}"#;

const GIT_ENTRY: &str = r#"{
    "type": "git",
    "url": "https://github.com/marc0der/slint",
    "commit": "1dd68f78a1e9fd49c3f73c419944dbbf243a5555",
    "dest": "flatpak-cargo/git/slint-1dd68f7"
}"#;

fn crate_list(entries: &[&str]) -> String {
    format!("[{}]", entries.join(","))
}

#[test]
fn a_lock_whose_sourced_crates_are_all_listed_has_no_unlisted_crate() {
    let list = crate_list(&[ARCHIVE_ENTRY, GIT_ENTRY]);
    assert_eq!(unlisted_crates(FIXTURE_LOCK, &list), Vec::<String>::new());
}

#[test]
fn a_crate_missing_from_the_list_is_unlisted() {
    let list = crate_list(&[GIT_ENTRY]);
    assert_eq!(unlisted_crates(FIXTURE_LOCK, &list), ["ab_glyph 0.2.32"]);
}

#[test]
fn a_crate_with_a_different_checksum_is_unlisted() {
    let archive = ARCHIVE_ENTRY.replace(FIXTURE_CHECKSUM, &"0".repeat(64));
    let list = crate_list(&[&archive, GIT_ENTRY]);
    assert_eq!(unlisted_crates(FIXTURE_LOCK, &list), ["ab_glyph 0.2.32"]);
}

#[test]
fn a_git_crate_with_a_different_commit_is_unlisted() {
    let git = GIT_ENTRY.replace(FIXTURE_COMMIT, &"0".repeat(40));
    let list = crate_list(&[ARCHIVE_ENTRY, &git]);
    assert_eq!(unlisted_crates(FIXTURE_LOCK, &list), ["slint 1.19.1"]);
}

#[test]
fn a_crate_from_a_source_the_list_cannot_hold_is_unlisted() {
    let lock = FIXTURE_LOCK.replace(
        "registry+https://github.com/rust-lang/crates.io-index",
        "sparse+https://example.org/index/",
    );
    let list = crate_list(&[ARCHIVE_ENTRY, GIT_ENTRY]);
    assert_eq!(unlisted_crates(&lock, &list), ["ab_glyph 0.2.32"]);
}

#[test]
fn no_lock_field_is_read_past_its_package_block() {
    let lock = r#"[[package]]
name = "shuriken"
version = "0.1.0"

[[patch.unused]]
name = "slint"
version = "1.19.1"
source = "git+https://github.com/marc0der/slint#1dd68f78a1e9fd49c3f73c419944dbbf243a5555"
"#;
    assert_eq!(unlisted_crates(lock, "[]"), Vec::<String>::new());
}
