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
        // specs/029-screen-awake.md, FR-9
        "--talk-name=org.freedesktop.ScreenSaver",
        "--require-version=1.16.0",
    ];
    expected.sort_unstable();
    assert_eq!(granted, expected);
}

#[test]
fn the_windows_app_id_is_the_manifests_id() {
    assert_eq!(
        Some(shuriken::platform::APP_ID),
        top_level_value(MANIFEST, "id")
    );
}

#[test]
fn the_desktop_entry_and_metainfo_are_named_for_the_app_id() {
    let flatpak = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("flatpak");
    for extension in ["desktop", "metainfo.xml"] {
        let file = flatpak.join(format!("{}.{extension}", shuriken::platform::APP_ID));
        assert!(file.is_file(), "{} is no file", file.display());
    }
}

#[test]
fn the_manifest_adds_the_devel_entry_before_it_installs_the_metainfo() {
    let commands: Vec<&str> = MANIFEST.lines().map(str::trim).collect();
    let position = |command: &str| {
        commands
            .iter()
            .position(|line| *line == command)
            .unwrap_or_else(|| panic!("the manifest has no build command `{command}`"))
    };
    let devel_entry =
        position("- bash flatpak/devel-entry.sh flatpak/io.github.marc0der.Shuriken.metainfo.xml");
    let install = position(
        "- install -Dm644 flatpak/io.github.marc0der.Shuriken.metainfo.xml -t /app/share/metainfo",
    );
    assert_eq!(devel_entry + 1, install);
}

const BUILD_WORKFLOW: &str = include_str!("../.github/workflows/flatpak.yml");
const CI_WORKFLOW: &str = include_str!("../.github/workflows/ci.yml");
const RELEASE_WORKFLOW: &str = include_str!("../.github/workflows/release.yml");
const BUILDER_ACTION: &str = "flatpak/flatpak-github-actions/flatpak-builder@";
/// The reusable workflow that builds the bundle, as CI and the `Release` workflow call it.
const CALLED_BUILD_WORKFLOW: &str = "./.github/workflows/flatpak.yml";

/// The value of the top-level `key` of the manifest text, a `key: value` line with no indent.
fn top_level_value<'a>(manifest: &'a str, key: &str) -> Option<&'a str> {
    manifest
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
        .map(str::trim)
}

#[test]
fn top_level_value_reads_only_keys_without_an_indent() {
    let manifest = "id: io.github.marc0der.Shuriken
default-branch: stable
modules:
  - name: libass
    branch: main
";
    assert_eq!(top_level_value(manifest, "default-branch"), Some("stable"));
    assert_eq!(top_level_value(manifest, "branch"), None);
}

#[test]
fn the_manifest_defaults_to_the_stable_branch() {
    assert_eq!(top_level_value(MANIFEST, "default-branch"), Some("stable"));
}

#[test]
fn the_manifest_has_no_top_level_branch_which_flathub_rejects() {
    assert_eq!(top_level_value(MANIFEST, "branch"), None);
}

/// The trimmed `with` lines of the first step or job of the workflow whose `uses` starts with
/// `uses`, an action or a reusable workflow, read past comment and blank lines up to its next key.
fn with_inputs<'a>(workflow: &'a str, uses: &str) -> Vec<&'a str> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let uses = format!("uses: {uses}");
    let mut lines = workflow
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .skip_while(|line| {
            !line
                .trim_start()
                .trim_start_matches("- ")
                .starts_with(&uses)
        });
    let Some(uses_line) = lines.next() else {
        return Vec::new();
    };
    let key_indent = indent(uses_line) + uses_line.trim_start().len()
        - uses_line.trim_start().trim_start_matches("- ").len();
    lines
        .take_while(|line| indent(line) >= key_indent)
        .skip_while(|line| line.trim() != "with:")
        .skip(1)
        .take_while(|line| indent(line) > key_indent)
        .map(str::trim)
        .collect()
}

#[test]
fn with_inputs_reads_the_with_lines_of_the_named_step_only() {
    let workflow = "    steps:
      - uses: actions/checkout@v7
        with:
          branch: main
      - name: Build the bundle
        uses: flatpak/flatpak-github-actions/flatpak-builder@v6
        env:
          branch: beta
        with:
          # The branch.
          branch: stable

          bundle: x.flatpak
        timeout-minutes: 5
      - name: Lint
        with:
          branch: other
";
    assert_eq!(
        with_inputs(workflow, BUILDER_ACTION),
        ["branch: stable", "bundle: x.flatpak"]
    );
}

#[test]
fn with_inputs_reads_a_step_that_starts_with_its_action() {
    let workflow = "      - uses: flatpak/flatpak-github-actions/flatpak-builder@v6
        with:
          branch: stable
      - run: true
";
    assert_eq!(with_inputs(workflow, BUILDER_ACTION), ["branch: stable"]);
}

#[test]
fn with_inputs_reads_a_job_that_calls_a_reusable_workflow() {
    let workflow = "jobs:
  check:
    steps:
      - uses: actions/checkout@v7
        with:
          ref: main
  flatpak:
    name: Flatpak
    uses: ./.github/workflows/flatpak.yml
    with:
      # The branch.
      branch: devel
  summary:
    with:
      branch: other
";
    assert_eq!(
        with_inputs(workflow, CALLED_BUILD_WORKFLOW),
        ["branch: devel"]
    );
}

#[test]
fn the_flatpak_workflow_builds_the_branch_its_caller_passes() {
    let inputs = with_inputs(BUILD_WORKFLOW, BUILDER_ACTION);
    assert!(
        inputs.contains(&"branch: ${{ inputs.branch }}"),
        "{inputs:?}"
    );
}

#[test]
fn the_manifest_fill_step_runs_in_bash() {
    let step = BUILD_WORKFLOW
        .split("- name: ")
        .find(|step| step.starts_with("Fill in the checked-out commit\n"))
        .expect("the step that fills in the manifest");
    assert!(
        step.lines().any(|line| line == "        shell: bash"),
        "{step}"
    );
}

#[test]
fn ci_builds_the_bundle_on_the_devel_branch() {
    let inputs = with_inputs(CI_WORKFLOW, CALLED_BUILD_WORKFLOW);
    assert!(inputs.contains(&"branch: devel"), "{inputs:?}");
}

#[test]
fn the_release_builds_the_bundle_on_the_stable_branch() {
    let inputs = with_inputs(RELEASE_WORKFLOW, CALLED_BUILD_WORKFLOW);
    assert!(inputs.contains(&"branch: stable"), "{inputs:?}");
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

/// The text of every `image` element of the metainfo, trimmed, in order.
fn screenshot_urls(metainfo: &str) -> Vec<&str> {
    metainfo
        .split("<image")
        .skip(1)
        .filter_map(|rest| {
            let text = &rest[rest.find('>')? + 1..];
            Some(text[..text.find("</image>")?].trim())
        })
        .collect()
}

#[test]
fn screenshot_urls_reads_each_image_and_skips_the_images_element() {
    let metainfo = r#"<screenshots>
    <screenshot type="default">
      <image>https://a/1.png</image>
    </screenshot>
    <screenshot>
      <image type="source">
        https://a/2.png
      </image>
    </screenshot>
  </screenshots>"#;
    assert_eq!(
        screenshot_urls(metainfo),
        ["https://a/1.png", "https://a/2.png"]
    );
}

/// Whether `url` is a jsDelivr URL of a file of Shuriken's repository at a full commit hash
/// (`specs/028-screenshot-host.md`, Terms).
fn is_pinned_jsdelivr_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://cdn.jsdelivr.net/gh/marc0der/shuriken@") else {
        return false;
    };
    let Some((commit, path)) = rest.split_once('/') else {
        return false;
    };
    commit.len() == 40
        && commit
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        && !path.is_empty()
}

#[test]
fn is_pinned_jsdelivr_url_needs_the_repository_a_full_commit_and_a_path() {
    let commit = "b2a74208e27216428162d87e06aea13743a994ee";
    let pinned = format!("https://cdn.jsdelivr.net/gh/marc0der/shuriken@{commit}/a.png");
    assert!(is_pinned_jsdelivr_url(&pinned));
    for url in [
        format!("https://raw.githubusercontent.com/marc0der/shuriken/{commit}/a.png"),
        "https://cdn.jsdelivr.net/gh/marc0der/shuriken@main/a.png".to_owned(),
        "https://cdn.jsdelivr.net/gh/marc0der/shuriken@b2a7420/a.png".to_owned(),
        format!(
            "https://cdn.jsdelivr.net/gh/marc0der/shuriken@{}/a.png",
            commit.to_uppercase()
        ),
        format!("https://cdn.jsdelivr.net/gh/marc0der/shuriken@{commit}/"),
        format!("https://cdn.jsdelivr.net/gh/other/shuriken@{commit}/a.png"),
    ] {
        assert!(!is_pinned_jsdelivr_url(&url), "{url}");
    }
}

#[test]
fn every_screenshot_is_a_jsdelivr_url_pinned_to_a_commit() {
    let urls = screenshot_urls(METAINFO);
    assert!(
        !urls.is_empty(),
        "the metainfo needs a screenshot (specs/009, FR-5)"
    );
    for url in urls {
        assert!(is_pinned_jsdelivr_url(url), "{url}");
    }
}

#[test]
fn the_flatpak_workflow_checks_the_screenshot_urls_before_it_builds() {
    let position = |name: &str| {
        BUILD_WORKFLOW
            .find(&format!("- name: {name}\n"))
            .unwrap_or_else(|| panic!("no step {name}"))
    };
    assert!(position("Check the screenshot URLs") < position("Build the bundle"));
    let check = BUILD_WORKFLOW
        .split("- name: ")
        .find(|step| step.starts_with("Check the screenshot URLs\n"))
        .expect("the step that checks the screenshot URLs");
    assert!(
        check.contains("flatpak/io.github.marc0der.Shuriken.metainfo.xml"),
        "{check}"
    );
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
