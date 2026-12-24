//! The `rg` searches of `cargo xtask hygiene`: the Quality Gates of the rules, each judged by the result its rule states.
//!
//! Which searches run and how each is judged is in `specs/023-code-hygiene.md`, FR-9.

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use super::{Failure, HygieneError};

const RG: &str = "rg";

/// One search a rule's Quality Gates list, with the result the rule states for it.
#[derive(Debug)]
struct Search {
    rule: &'static str,
    flags: &'static [&'static str],
    pattern: &'static str,
    paths: &'static [&'static str],
    expect: Expect,
}

/// The result a rule states for its search's output.
#[derive(Debug, Clone, Copy)]
enum Expect {
    Nothing,
    /// Nothing but `path:line:` lines whose text starts with `//`, as `grep -vP '^\S+:\d+:\s*//'`
    /// drops them.
    NothingOutsideComments,
    /// Every one of these texts, somewhere in the output.
    All(&'static [&'static str]),
    /// This output, line for line.
    Exactly(&'static str),
}

/// The flags of `rules/design.md`'s searches, after their pattern.
const DESIGN_FLAGS: [&str; 5] = ["-nP", "--glob", "*.slint", "--glob", "!theme.slint"];

const SEARCHES: [Search; 6] = [
    Search {
        rule: "rules/architecture.md",
        flags: &["-n"],
        pattern: "slint|libmpv2|gilrs|glow",
        paths: &[
            "src/app*",
            "src/library*",
            "src/tracks*",
            "src/segments*",
            "src/shows*",
            "src/progress*",
            "src/volume*",
        ],
        expect: Expect::Nothing,
    },
    Search {
        rule: "rules/platform.md",
        flags: &["-n"],
        pattern: "BLOCK_FOR_TARGET_TIME|ADVANCED_CONTROL",
        paths: &["src/video*"],
        expect: Expect::All(&["BLOCK_FOR_TARGET_TIME", "ADVANCED_CONTROL"]),
    },
    Search {
        rule: "rules/design.md",
        flags: &DESIGN_FLAGS,
        pattern: r"#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsva?)\s*\(|(?<!-)\b(?:white|black|red|green|blue|gr[ae]y|yellow|orange|purple|pink|cyan|magenta)\b(?!-)",
        paths: &["ui"],
        expect: Expect::NothingOutsideComments,
    },
    Search {
        rule: "rules/design.md",
        flags: &DESIGN_FLAGS,
        pattern: r"(?<![\w.#-])(?!(?:0|1)px\b)\d+(?:\.\d+)?(?:px|phx|rem|pt|mm|cm|in)\b",
        paths: &["ui"],
        expect: Expect::Nothing,
    },
    Search {
        rule: "rules/design.md",
        flags: &DESIGN_FLAGS,
        pattern: r"(?<![\w.#-])\d+(?:\.\d+)?m?s\b|font-weight\s*:\s*\d",
        paths: &["ui"],
        expect: Expect::Nothing,
    },
    Search {
        rule: "rules/specs.md",
        // `-n` prints both lines of the note that spans two; counting matches checks the three notes.
        flags: &["--count-matches", "-U", "-i"],
        pattern: r"(replaced|amended) by\s+`specs/",
        paths: &["specs"],
        expect: Expect::Exactly("specs/001-steel-thread.md:3"),
    },
];

/// The failures of the rules' searches, run with `rg` from `root`.
pub(super) fn failures(root: &Path) -> Result<Vec<Failure>, HygieneError> {
    failures_of(&SEARCHES, root, RG)
}

fn failures_of(searches: &[Search], root: &Path, rg: &str) -> Result<Vec<Failure>, HygieneError> {
    let mut failures = Vec::new();
    for search in searches {
        let printed = run(search, root, rg)?;
        if let Some(finding) = search.expect.judge(&printed) {
            failures.push(Failure::Search {
                rule: search.rule,
                finding,
            });
        }
    }
    Ok(failures)
}

/// What `rg` prints for `search` from `root`, whether it matched or not.
fn run(search: &Search, root: &Path, rg: &str) -> Result<String, HygieneError> {
    let output = Command::new(rg)
        .current_dir(root)
        .arg("--no-config")
        .args(search.flags)
        .arg(search.pattern)
        .args(expand_paths(root, search.paths))
        .stdin(Stdio::null())
        .output()
        .map_err(|source| HygieneError::RgMissing { source })?;
    // rg exits 1 when it matches nothing, and 2 on an error.
    match output.status.code() {
        Some(0 | 1) => Ok(String::from_utf8_lossy(&output.stdout).into_owned()),
        _ => Err(HygieneError::RgFailed {
            rule: search.rule,
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        }),
    }
}

/// `paths` from `root` as the shell expands them: a path ending in `*` becomes the sorted entries
/// of its folder whose names begin with the text before the `*`, or stays as written when none do.
fn expand_paths(root: &Path, paths: &[&str]) -> Vec<OsString> {
    paths.iter().flat_map(|path| expand(root, path)).collect()
}

fn expand(root: &Path, path: &str) -> Vec<OsString> {
    let as_written = || vec![OsString::from(path)];
    let Some(stem) = path.strip_suffix('*') else {
        return as_written();
    };
    let (folder, prefix) = match stem.rsplit_once('/') {
        Some((folder, prefix)) => (Some(folder), prefix),
        None => (None, stem),
    };
    let Ok(entries) = fs::read_dir(root.join(folder.unwrap_or("."))) else {
        return as_written();
    };
    let mut expanded: Vec<OsString> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .filter(|name| {
            let name = name.as_encoded_bytes();
            let hidden_from_star = prefix.is_empty() && name.first() == Some(&b'.');
            name.starts_with(prefix.as_bytes()) && !hidden_from_star
        })
        .map(|name| match folder {
            Some(folder) => {
                let mut joined = OsString::from(format!("{folder}/"));
                joined.push(name);
                joined
            }
            None => name,
        })
        .collect();
    if expanded.is_empty() {
        return as_written();
    }
    expanded.sort();
    expanded
}

impl Expect {
    /// What `printed` holds against this result, or `None` when it meets it.
    fn judge(self, printed: &str) -> Option<String> {
        match self {
            Self::Nothing => found_nothing(printed.lines()),
            Self::NothingOutsideComments => {
                found_nothing(printed.lines().filter(|line| !is_comment_line(line)))
            }
            Self::All(texts) => {
                let missed: Vec<String> = texts
                    .iter()
                    .filter(|text| !printed.contains(*text))
                    .map(|text| format!("`{text}`"))
                    .collect();
                (!missed.is_empty()).then(|| format!("rg did not find {}", missed.join(", ")))
            }
            Self::Exactly(expected) => (!printed.lines().eq(expected.lines())).then(|| {
                format!(
                    "rg must print `{expected}`, but printed `{}`",
                    printed.trim_end()
                )
            }),
        }
    }
}

fn found_nothing<'a>(lines: impl Iterator<Item = &'a str>) -> Option<String> {
    let found: Vec<&str> = lines.collect();
    (!found.is_empty()).then(|| format!("rg must find nothing, but found:\n{}", found.join("\n")))
}

/// Whether `line`, an `rg -n` line, matches `^\S+:\d+:\s*//`.
fn is_comment_line(line: &str) -> bool {
    line.match_indices(':').any(|(colon, _)| {
        let path = &line[..colon];
        let after_path = &line[colon + 1..];
        let digits = after_path.bytes().take_while(u8::is_ascii_digit).count();
        !path.is_empty()
            && !path.contains(char::is_whitespace)
            && digits > 0
            && after_path[digits..]
                .strip_prefix(':')
                .is_some_and(|text| text.trim_start().starts_with("//"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn folder(files: &[(&str, &str)]) -> TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, contents) in files {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }
        root
    }

    fn expanded(root: &Path, paths: &[&str]) -> Vec<String> {
        expand_paths(root, paths)
            .into_iter()
            .map(|path| path.into_string().unwrap())
            .collect()
    }

    fn search(expect: Expect, paths: &'static [&'static str]) -> Search {
        Search {
            rule: "rules/test.md",
            flags: &["-n"],
            pattern: "ALPHA|BETA",
            paths,
            expect,
        }
    }

    #[test]
    fn nothing_passes_only_when_rg_prints_nothing() {
        assert_eq!(Expect::Nothing.judge(""), None);
        assert_eq!(
            Expect::Nothing.judge("src/app.rs:3:use slint;\nsrc/app.rs:9:// glow\n"),
            Some(
                "rg must find nothing, but found:\nsrc/app.rs:3:use slint;\nsrc/app.rs:9:// glow"
                    .to_owned()
            )
        );
    }

    #[test]
    fn nothing_outside_comments_ignores_only_lines_whose_text_starts_with_slashes() {
        let comments =
            "ui/a.slint:4:// white\nui/b.slint:12:    // black bars\nui/c.slint:7:\t//red\n";
        assert_eq!(Expect::NothingOutsideComments.judge(comments), None);
        let code = [
            "ui/a.slint:5:    color: white; // a comment after code",
            "ui/a.slint:// no line number",
            ":6:// no path",
            "ui/a.slint:x6:// a line number that is not one",
            "ui/a.slint:6:/ white",
            "ui/a.slint:5:    a: b; c:7:// d",
        ];
        assert_eq!(
            Expect::NothingOutsideComments.judge(&format!("{comments}{}\n", code.join("\n"))),
            Some(format!(
                "rg must find nothing, but found:\n{}",
                code.join("\n")
            ))
        );
    }

    #[test]
    fn all_passes_when_every_text_is_found_and_names_each_missed_one() {
        let expect = Expect::All(&["BLOCK_FOR_TARGET_TIME", "ADVANCED_CONTROL"]);
        assert_eq!(
            expect.judge("15:    ADVANCED_CONTROL,\n17:    BLOCK_FOR_TARGET_TIME,\n"),
            None
        );
        assert_eq!(
            expect.judge("15:    ADVANCED_CONTROL,\n"),
            Some("rg did not find `BLOCK_FOR_TARGET_TIME`".to_owned())
        );
        assert_eq!(
            expect.judge(""),
            Some("rg did not find `BLOCK_FOR_TARGET_TIME`, `ADVANCED_CONTROL`".to_owned())
        );
    }

    #[test]
    fn exactly_passes_only_on_the_expected_lines() {
        let expect = Expect::Exactly("specs/001-steel-thread.md:3");
        assert_eq!(expect.judge("specs/001-steel-thread.md:3\n"), None);
        for printed in [
            "",
            "specs/001-steel-thread.md:4\n",
            "specs/001-steel-thread.md:3\nspecs/022-skip-countdown.md:1\n",
        ] {
            assert_eq!(
                expect.judge(printed),
                Some(format!(
                    "rg must print `specs/001-steel-thread.md:3`, but printed `{}`",
                    printed.trim_end()
                )),
                "{printed}"
            );
        }
    }

    #[test]
    fn a_path_ending_in_a_star_becomes_the_sorted_entries_beginning_with_its_text() {
        let root = folder(&[
            ("src/app.rs", ""),
            ("src/app/browse.rs", ""),
            ("src/application.rs", ""),
            ("src/main.rs", ""),
            ("src/ap.rs", ""),
            ("video.rs", ""),
            ("vid.rs", ""),
        ]);
        assert_eq!(
            expanded(root.path(), &["src/app*", "vide*", "specs"]),
            [
                "src/app",
                "src/app.rs",
                "src/application.rs",
                "video.rs",
                "specs"
            ]
        );
    }

    #[test]
    fn a_star_alone_skips_hidden_entries_unless_its_text_starts_with_a_dot() {
        let root = folder(&[("src/.hidden.rs", ""), ("src/main.rs", "")]);
        assert_eq!(expanded(root.path(), &["src/*"]), ["src/main.rs"]);
        assert_eq!(expanded(root.path(), &["src/.h*"]), ["src/.hidden.rs"]);
    }

    #[test]
    fn a_star_path_that_matches_nothing_stays_as_written() {
        let root = folder(&[("src/main.rs", "")]);
        assert_eq!(
            expanded(root.path(), &["src/volume*", "missing/app*"]),
            ["src/volume*", "missing/app*"]
        );
    }

    #[test]
    fn rg_judges_each_search_from_the_root() {
        let root = folder(&[("src/video.rs", "ALPHA\nBETA\n"), ("src/app.rs", "ALPHA\n")]);
        let searches = [
            search(Expect::All(&["ALPHA", "BETA"]), &["src/vid*"]),
            search(Expect::Nothing, &["src/app*"]),
        ];
        assert_eq!(
            failures_of(&searches, root.path(), RG).unwrap(),
            vec![Failure::Search {
                rule: "rules/test.md",
                finding: "rg must find nothing, but found:\n1:ALPHA".to_owned(),
            }]
        );
    }

    #[test]
    fn rg_ending_with_an_error_names_the_rule_and_what_rg_wrote() {
        let root = folder(&[("src/main.rs", "")]);
        let error =
            failures_of(&[search(Expect::Nothing, &["src/app*"])], root.path(), RG).unwrap_err();
        let HygieneError::RgFailed { rule, stderr } = &error else {
            panic!("not an rg failure: {error}");
        };
        assert_eq!(*rule, "rules/test.md");
        assert!(stderr.contains("src/app*"), "{stderr}");
        assert!(error.to_string().contains("rules/test.md"), "{error}");
    }

    #[test]
    fn a_missing_rg_is_an_error_naming_rg_and_shell_nix() {
        let root = folder(&[]);
        let error = failures_of(
            &[search(Expect::Nothing, &["src"])],
            root.path(),
            "/nonexistent/rg",
        )
        .unwrap_err();
        assert!(matches!(error, HygieneError::RgMissing { .. }), "{error}");
        assert!(
            error
                .to_string()
                .starts_with("cannot run rg, which shell.nix provides: "),
            "{error}"
        );
    }

    #[test]
    fn a_tree_breaking_every_rule_fails_each_search_in_table_order() {
        let design_breaches = "background: white;\nwidth: 12px;\nduration: 150ms;\n";
        let root = folder(&[
            ("src/app.rs", "use slint;\n"),
            ("src/library.rs", ""),
            ("src/tracks.rs", ""),
            ("src/segments.rs", ""),
            ("src/shows.rs", ""),
            ("src/progress.rs", ""),
            ("src/volume.rs", ""),
            ("src/video.rs", ""),
            ("ui/main.slint", design_breaches),
            ("ui/theme.slint", design_breaches),
            ("ui/notes.txt", design_breaches),
            ("specs/002-next.md", "Replaced by `specs/003-later.md`.\n"),
        ]);
        let search_failure = |rule, finding: &str| Failure::Search {
            rule,
            finding: finding.to_owned(),
        };
        assert_eq!(
            failures(root.path()).unwrap(),
            vec![
                search_failure(
                    "rules/architecture.md",
                    "rg must find nothing, but found:\nsrc/app.rs:1:use slint;"
                ),
                search_failure(
                    "rules/platform.md",
                    "rg did not find `BLOCK_FOR_TARGET_TIME`, `ADVANCED_CONTROL`"
                ),
                search_failure(
                    "rules/design.md",
                    "rg must find nothing, but found:\nui/main.slint:1:background: white;"
                ),
                search_failure(
                    "rules/design.md",
                    "rg must find nothing, but found:\nui/main.slint:2:width: 12px;"
                ),
                search_failure(
                    "rules/design.md",
                    "rg must find nothing, but found:\nui/main.slint:3:duration: 150ms;"
                ),
                search_failure(
                    "rules/specs.md",
                    "rg must print `specs/001-steel-thread.md:3`, but printed `specs/002-next.md:1`"
                ),
            ]
        );
    }

    #[test]
    fn rg_gets_no_config_then_the_flags_the_pattern_and_the_expanded_paths() {
        let root = folder(&[("src/app.rs", "")]);
        let echoed = Search {
            rule: "rules/test.md",
            flags: &["-n", "--glob", "*.slint", "--glob", "!theme.slint"],
            pattern: "ALPHA|BETA",
            paths: &["src/app*", "ui"],
            expect: Expect::Exactly(
                "--no-config -n --glob *.slint --glob !theme.slint ALPHA|BETA src/app.rs ui",
            ),
        };
        assert_eq!(failures_of(&[echoed], root.path(), "echo").unwrap(), []);
    }

    #[test]
    fn each_search_has_its_rules_pattern_and_paths() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for search in &SEARCHES {
            let rule = fs::read_to_string(root.join(search.rule)).unwrap();
            let paths = search.paths.join(" ");
            let in_rule = ['\'', '"']
                .map(|quote| format!("{quote}{}{quote} {paths}", search.pattern))
                .iter()
                .any(|command| {
                    ["`", "\n", " --glob"]
                        .iter()
                        .any(|end| rule.contains(&format!("{command}{end}")))
                });
            assert!(in_rule, "{}: {} {paths}", search.rule, search.pattern);
        }
    }
}
