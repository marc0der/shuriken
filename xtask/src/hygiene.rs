//! The checks of `cargo xtask hygiene`: each file's size against a limit and a baseline, and the rules' `rg` searches.
//!
//! What it counts and what the baseline holds are in `specs/023-code-hygiene.md`, FR-7 and FR-8,
//! which enforce `rules/code-quality.md`, RULE-005. The searches are in its FR-9.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

mod searches;

/// The most production lines a file may hold without a line in the baseline.
const LIMIT: usize = 500;

/// The baseline, from the repository root.
const BASELINE: &str = "xtask/hygiene-baseline.txt";

/// The folders, from the repository root, whose `.rs` files are counted.
const COUNTED_FOLDERS: [&str; 2] = ["src", "xtask/src"];

/// The names of the files that hold only tests, and are not counted.
const TEST_FILES: [&str; 2] = ["tests.rs", "test_support.rs"];

/// The name of a folder whose files are not counted.
const TEST_FOLDER: &str = "tests";

const CFG_TEST: &str = "#[cfg(test)]";
const TESTS_MODULE: &str = "mod tests {";

/// A place where the code breaks a rule that `cargo xtask hygiene` checks.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    #[error(
        "{} has {count} production lines, over the limit of {LIMIT}, and {BASELINE} does not list it",
        file.display()
    )]
    OverLimit { file: PathBuf, count: usize },
    #[error(
        "{} has {count} production lines, but {BASELINE} lists {listed}",
        file.display()
    )]
    CountChanged {
        file: PathBuf,
        count: usize,
        listed: usize,
    },
    #[error(
        "{} has {count} production lines, within the limit of {LIMIT}, but {BASELINE} lists it with {listed}",
        file.display()
    )]
    WithinLimit {
        file: PathBuf,
        count: usize,
        listed: usize,
    },
    #[error(
        "{BASELINE} lists {} with {listed} production lines, but no counted file has that path",
        file.display()
    )]
    Missing { file: PathBuf, listed: usize },
    #[error("{rule}: {finding}")]
    Search { rule: &'static str, finding: String },
}

/// What stops the check before it can judge the code.
#[derive(Debug, thiserror::Error)]
pub enum HygieneError {
    #[error("cannot read {}: {source}", path.display())]
    Unreadable { path: PathBuf, source: io::Error },
    #[error("{}, line {line}: {reason}", file.display())]
    BaselineLine {
        file: PathBuf,
        line: usize,
        reason: String,
    },
    #[error("cannot run rg, which shell.nix provides: {source}")]
    RgMissing { source: io::Error },
    #[error("rg failed on the search of {rule}: {stderr}")]
    RgFailed { rule: &'static str, stderr: String },
}

/// Every failure of the repository at `root`: each counted file's production lines against the
/// limit and the baseline, then each of the rules' searches against its stated result.
///
/// # Errors
///
/// Returns [`HygieneError::Unreadable`] when the baseline, a counted folder or a counted file
/// cannot be read as UTF-8 text, [`HygieneError::BaselineLine`] for a malformed or repeated
/// baseline line, [`HygieneError::RgMissing`] when `rg` cannot run, and
/// [`HygieneError::RgFailed`] when a search ends with an error.
pub fn check(root: &Path) -> Result<Vec<Failure>, HygieneError> {
    let mut failures = size_failures(root)?;
    failures.extend(searches::failures(root)?);
    Ok(failures)
}

/// Each counted file's production lines in the repository at `root` against the limit and the
/// baseline.
fn size_failures(root: &Path) -> Result<Vec<Failure>, HygieneError> {
    let baseline = root.join(BASELINE);
    let listed = parse_baseline(&read_text(&baseline)?, &baseline)?;
    let mut counts = BTreeMap::new();
    for file in counted_files(root)? {
        let count = production_lines(&read_text(&root.join(&file))?);
        counts.insert(file, count);
    }
    Ok(check_sizes(&counts, &listed))
}

fn read_text(path: &Path) -> Result<String, HygieneError> {
    fs::read_to_string(path).map_err(|source| HygieneError::Unreadable {
        path: path.to_owned(),
        source,
    })
}

/// The lines of `text` above its tests module, or all of them when it has none.
fn production_lines(text: &str) -> usize {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .windows(2)
        .position(|pair| pair[0] == CFG_TEST && opens_tests_module(pair[1]))
        .unwrap_or(lines.len())
}

/// Whether `line` is `mod tests {`, with or without a visibility, from its first character on.
fn opens_tests_module(line: &str) -> bool {
    let Some(after_pub) = line.strip_prefix("pub") else {
        return line == TESTS_MODULE;
    };
    let after_visibility = match after_pub.strip_prefix('(') {
        Some(restriction) => restriction.split_once(')').map(|(_, rest)| rest),
        None => Some(after_pub),
    };
    after_visibility.and_then(|rest| rest.strip_prefix(' ')) == Some(TESTS_MODULE)
}

/// The paths, from `root` and sorted component by component, of the files whose production lines are counted.
fn counted_files(root: &Path) -> Result<Vec<PathBuf>, HygieneError> {
    let mut files = Vec::new();
    let mut folders: Vec<PathBuf> = COUNTED_FOLDERS.iter().map(PathBuf::from).collect();
    while let Some(folder) = folders.pop() {
        let unreadable = |source| HygieneError::Unreadable {
            path: root.join(&folder),
            source,
        };
        for entry in fs::read_dir(root.join(&folder)).map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            let path = folder.join(entry.file_name());
            if entry.file_type().map_err(unreadable)?.is_dir() {
                folders.push(path);
            } else if is_counted(&path) {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn is_counted(file: &Path) -> bool {
    let is_rust = file.extension().is_some_and(|extension| extension == "rs");
    let is_test_file = file
        .file_name()
        .is_some_and(|name| TEST_FILES.iter().any(|test_file| name == *test_file));
    let is_below_test_folder = file.parent().is_some_and(|folder| {
        folder
            .components()
            .any(|component| component.as_os_str() == TEST_FOLDER)
    });
    is_rust && !is_test_file && !is_below_test_folder
}

/// The count of each file the baseline text `text` lists, by path, skipping its `#` lines.
fn parse_baseline(text: &str, file: &Path) -> Result<BTreeMap<PathBuf, usize>, HygieneError> {
    let mut listed = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        if line.starts_with('#') {
            continue;
        }
        let bad_line = |reason: String| HygieneError::BaselineLine {
            file: file.to_owned(),
            line: index + 1,
            reason,
        };
        let (path, count) = line
            .split_once(' ')
            .filter(|(path, count)| {
                !path.is_empty()
                    && !path.contains(char::is_whitespace)
                    && !count.is_empty()
                    && count.bytes().all(|byte| byte.is_ascii_digit())
            })
            .and_then(|(path, count)| Some((path, count.parse::<usize>().ok()?)))
            .ok_or_else(|| {
                bad_line(format!(
                    "expected a path without whitespace, a space and a number, found `{line}`"
                ))
            })?;
        if listed.insert(PathBuf::from(path), count).is_some() {
            return Err(bad_line(format!("{path} is listed a second time")));
        }
    }
    Ok(listed)
}

/// The failures of the production line `counts` of the counted files against the `listed` counts
/// of the baseline, both by path.
fn check_sizes(
    counts: &BTreeMap<PathBuf, usize>,
    listed: &BTreeMap<PathBuf, usize>,
) -> Vec<Failure> {
    let mut failures: Vec<Failure> = counts
        .iter()
        .filter_map(|(file, &count)| {
            let file = file.clone();
            match listed.get(&file).copied() {
                None if count > LIMIT => Some(Failure::OverLimit { file, count }),
                None => None,
                Some(listed) if count <= LIMIT => Some(Failure::WithinLimit {
                    file,
                    count,
                    listed,
                }),
                Some(listed) if count != listed => Some(Failure::CountChanged {
                    file,
                    count,
                    listed,
                }),
                Some(_) => None,
            }
        })
        .collect();
    failures.extend(
        listed
            .iter()
            .filter(|(file, _)| !counts.contains_key(*file))
            .map(|(file, &listed)| Failure::Missing {
                file: file.clone(),
                listed,
            }),
    );
    failures
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn lines(count: usize) -> String {
        "fn f() {}\n".repeat(count)
    }

    fn with_tests_module(production: usize) -> String {
        format!(
            "{}#[cfg(test)]\nmod tests {{\n{}}}\n",
            lines(production),
            lines(600)
        )
    }

    fn repository(files: &[(&str, &[u8])]) -> TempDir {
        let root = tempfile::tempdir().unwrap();
        for folder in COUNTED_FOLDERS {
            fs::create_dir_all(root.path().join(folder)).unwrap();
        }
        for (path, contents) in files {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        }
        root
    }

    fn paths(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    fn by_path(entries: &[(&str, usize)]) -> BTreeMap<PathBuf, usize> {
        entries
            .iter()
            .map(|(path, count)| (PathBuf::from(path), *count))
            .collect()
    }

    /// Asserts that `error` is [`HygieneError::Unreadable`] for `path`, and that its text names it.
    fn assert_unreadable(error: &HygieneError, path: &Path) {
        let HygieneError::Unreadable { path: read, .. } = error else {
            panic!("not an unreadable error: {error}");
        };
        assert_eq!(read, path);
        assert!(
            error.to_string().contains(&path.display().to_string()),
            "{error}"
        );
    }

    fn failing_line(text: &str) -> usize {
        let file = Path::new(BASELINE);
        let error = parse_baseline(text, file).unwrap_err();
        let HygieneError::BaselineLine {
            file: named, line, ..
        } = &error
        else {
            panic!("not a baseline line error: {error}");
        };
        assert_eq!(named, file);
        assert!(
            error
                .to_string()
                .starts_with(&format!("{BASELINE}, line {line}:")),
            "{error}"
        );
        *line
    }

    #[test]
    fn a_file_without_a_tests_module_counts_every_line() {
        assert_eq!(production_lines("use std::fs;\n\nfn f() {}\n"), 3);
        assert_eq!(production_lines("use std::fs;\nfn f() {}"), 2);
        assert_eq!(production_lines(""), 0);
    }

    #[test]
    fn the_lines_above_a_private_tests_module_are_production_lines() {
        let text = "use std::fs;\n\nfn f() {}\n#[cfg(test)]\nmod tests {\n    fn g() {}\n}\n";
        assert_eq!(production_lines(text), 3);
    }

    #[test]
    fn a_tests_module_of_any_visibility_ends_production_code() {
        for visibility in ["pub", "pub(crate)", "pub(super)", "pub(in crate::app)"] {
            let text = format!("fn f() {{}}\n#[cfg(test)]\n{visibility} mod tests {{\n}}\n");
            assert_eq!(production_lines(&text), 1, "{visibility}");
        }
    }

    #[test]
    fn a_tests_module_declared_elsewhere_counts_the_whole_file() {
        assert_eq!(production_lines("fn f() {}\n#[cfg(test)]\nmod tests;\n"), 3);
    }

    #[test]
    fn only_cfg_test_directly_above_mod_tests_at_line_start_ends_production_code() {
        for text in [
            "fn f() {}\n#[cfg(test)]\n\nmod tests {\n}\n",
            "fn f() {}\n#[cfg(test)]\n#[rustfmt::skip]\nmod tests {\n}\n",
            "fn f() {}\nmod outer {\n    #[cfg(test)]\n    mod tests {\n    }\n}\n",
            "fn f() {}\n#[cfg(test)]\n    mod tests {\n}\n",
            "fn f() {}\n    #[cfg(test)]\nmod tests {\n}\n",
            "fn f() {}\n#[cfg(test)] // the tests\nmod tests {\n}\n",
            "fn f() {}\n#[cfg(test)]\nmod test_support {\n}\n",
            "fn f() {}\n#[cfg(test)]\nmod testsuite {\n}\n",
            "fn f() {}\n#[cfg(test)]\npub(crate)mod tests {\n}\n",
            "fn f() {}\n#[cfg(test)]\npubmod tests {\n}\n",
        ] {
            assert_eq!(production_lines(text), text.lines().count(), "{text}");
        }
    }

    #[test]
    fn counted_files_are_the_rust_files_below_both_source_folders_sorted() {
        let root = repository(&[
            ("src/main.rs", b""),
            ("src/app/browse.rs", b""),
            ("src/app/browse/keys.rs", b""),
            ("xtask/src/lib.rs", b""),
            ("src/notes.md", b""),
            ("src/rs", b""),
            ("tests/ui/main.rs", b""),
            ("build.rs", b""),
        ]);
        assert_eq!(
            counted_files(root.path()).unwrap(),
            paths(&[
                "src/app/browse/keys.rs",
                "src/app/browse.rs",
                "src/main.rs",
                "xtask/src/lib.rs",
            ])
        );
    }

    #[test]
    fn test_files_and_files_below_a_tests_folder_are_not_counted() {
        let root = repository(&[
            ("src/tests.rs", b""),
            ("src/app/tests.rs", b""),
            ("src/test_support.rs", b""),
            ("xtask/src/test_support.rs", b""),
            ("src/app/browse/tests/keys.rs", b""),
            ("src/app/browse/tests/deep/more.rs", b""),
            ("xtask/src/tests/mod.rs", b""),
            ("src/contests.rs", b""),
            ("src/tests_of_mine/kept.rs", b""),
        ]);
        assert_eq!(
            counted_files(root.path()).unwrap(),
            paths(&["src/contests.rs", "src/tests_of_mine/kept.rs"])
        );
    }

    #[test]
    fn a_missing_source_folder_is_an_error_naming_it() {
        let root = repository(&[]);
        fs::remove_dir_all(root.path().join("xtask")).unwrap();
        let error = counted_files(root.path()).unwrap_err();
        assert_unreadable(&error, &root.path().join("xtask/src"));
    }

    #[test]
    fn the_baseline_lists_paths_and_counts_after_comments() {
        let text = "# Files over the limit.\n#\nsrc/app.rs 1200\nxtask/src/run.rs 3000\n";
        assert_eq!(
            parse_baseline(text, Path::new(BASELINE)).unwrap(),
            by_path(&[("src/app.rs", 1200), ("xtask/src/run.rs", 3000)])
        );
        assert_eq!(
            parse_baseline("", Path::new(BASELINE)).unwrap(),
            BTreeMap::new()
        );
    }

    #[test]
    fn a_malformed_baseline_line_is_an_error_naming_its_number() {
        for bad in [
            "",
            "src/app.rs",
            "src/app.rs ",
            " 600",
            "src/app.rs  600",
            "src/app.rs 600 ",
            "src/app.rs 6x0",
            "src/app.rs -600",
            "src/app.rs +600",
            "src/my app.rs 600",
            "src/app.rs 99999999999999999999999",
        ] {
            let text = format!("# header\nsrc/main.rs 700\n{bad}\nsrc/video.rs 800\n");
            assert_eq!(failing_line(&text), 3, "`{bad}`");
        }
    }

    #[test]
    fn a_file_listed_twice_is_an_error_naming_the_second_line() {
        let text = "# header\nsrc/app.rs 600\nsrc/main.rs 700\nsrc/app.rs 600\n";
        assert_eq!(failing_line(text), 4);
    }

    #[test]
    fn an_unlisted_file_over_the_limit_fails() {
        let listed = BTreeMap::new();
        assert_eq!(
            check_sizes(&by_path(&[("src/app.rs", 501)]), &listed),
            vec![Failure::OverLimit {
                file: PathBuf::from("src/app.rs"),
                count: 501,
            }]
        );
        assert_eq!(
            check_sizes(&by_path(&[("src/app.rs", 500)]), &listed),
            vec![]
        );
    }

    #[test]
    fn a_listed_file_at_its_listed_count_passes() {
        let listed = by_path(&[("src/app.rs", 501)]);
        assert_eq!(check_sizes(&listed, &listed), vec![]);
    }

    #[test]
    fn a_listed_file_whose_count_differs_fails() {
        let listed = by_path(&[("src/app.rs", 600)]);
        for count in [599, 601] {
            assert_eq!(
                check_sizes(&by_path(&[("src/app.rs", count)]), &listed),
                vec![Failure::CountChanged {
                    file: PathBuf::from("src/app.rs"),
                    count,
                    listed: 600,
                }]
            );
        }
    }

    #[test]
    fn a_listed_file_within_the_limit_fails() {
        for (count, listed) in [(500, 600), (500, 500), (12, 12)] {
            assert_eq!(
                check_sizes(
                    &by_path(&[("src/app.rs", count)]),
                    &by_path(&[("src/app.rs", listed)])
                ),
                vec![Failure::WithinLimit {
                    file: PathBuf::from("src/app.rs"),
                    count,
                    listed,
                }]
            );
        }
    }

    #[test]
    fn a_listed_file_that_is_not_counted_fails() {
        assert_eq!(
            check_sizes(
                &by_path(&[("src/app.rs", 600)]),
                &by_path(&[("src/app.rs", 600), ("src/gone.rs", 700)])
            ),
            vec![Failure::Missing {
                file: PathBuf::from("src/gone.rs"),
                listed: 700,
            }]
        );
    }

    #[test]
    fn each_size_failure_names_the_file_its_count_and_the_listed_count_or_limit() {
        let file = PathBuf::from("src/app.rs");
        let messages = [
            Failure::OverLimit {
                file: file.clone(),
                count: 612,
            },
            Failure::CountChanged {
                file: file.clone(),
                count: 612,
                listed: 734,
            },
            Failure::WithinLimit {
                file: file.clone(),
                count: 412,
                listed: 734,
            },
            Failure::Missing { file, listed: 734 },
        ]
        .map(|failure| failure.to_string());
        assert_eq!(
            messages,
            [
                "src/app.rs has 612 production lines, over the limit of 500, and \
                 xtask/hygiene-baseline.txt does not list it",
                "src/app.rs has 612 production lines, but xtask/hygiene-baseline.txt lists 734",
                "src/app.rs has 412 production lines, within the limit of 500, but \
                 xtask/hygiene-baseline.txt lists it with 734",
                "xtask/hygiene-baseline.txt lists src/app.rs with 734 production lines, but no \
                 counted file has that path",
            ]
        );
    }

    #[test]
    fn the_size_check_counts_each_file_against_the_baseline() {
        let baseline = "# header\nsrc/listed.rs 502\nsrc/gone.rs 700\n";
        let root = repository(&[
            (BASELINE, baseline.as_bytes()),
            ("src/over.rs", with_tests_module(501).as_bytes()),
            ("src/listed.rs", lines(502).as_bytes()),
            ("xtask/src/under.rs", with_tests_module(500).as_bytes()),
            ("src/app/tests.rs", lines(900).as_bytes()),
        ]);
        assert_eq!(
            size_failures(root.path()).unwrap(),
            vec![
                Failure::OverLimit {
                    file: PathBuf::from("src/over.rs"),
                    count: 501,
                },
                Failure::Missing {
                    file: PathBuf::from("src/gone.rs"),
                    listed: 700,
                },
            ]
        );
    }

    #[test]
    fn the_size_check_without_a_baseline_is_an_error_naming_it() {
        let root = repository(&[("src/main.rs", b"fn main() {}\n")]);
        let error = size_failures(root.path()).unwrap_err();
        assert_unreadable(&error, &root.path().join(BASELINE));
    }

    #[test]
    fn the_size_check_on_a_file_that_is_not_utf8_is_an_error_naming_it() {
        let root = repository(&[
            (BASELINE, b"# header\n"),
            ("src/main.rs", b"fn \xff() {}\n"),
        ]);
        let error = size_failures(root.path()).unwrap_err();
        assert_unreadable(&error, &root.path().join("src/main.rs"));
    }

    #[test]
    fn the_size_check_on_a_malformed_baseline_is_an_error_naming_the_line() {
        let root = repository(&[(BASELINE, b"# header\nsrc/main.rs\n")]);
        let error = size_failures(root.path()).unwrap_err();
        assert!(
            error.to_string().starts_with(&format!(
                "{}, line 2:",
                root.path().join(BASELINE).display()
            )),
            "{error}"
        );
    }

    #[test]
    fn check_reports_the_size_failures_then_the_search_failures() {
        let notes = "Replaced by `specs/002-a.md`.\nAmended by\n`specs/003-b.md`.\nreplaced by `specs/004-c.md`.\n";
        let root = repository(&[
            (BASELINE, b"# header\n"),
            ("src/over.rs", lines(501).as_bytes()),
            ("src/app.rs", b"use slint;\n"),
            ("src/library.rs", b""),
            ("src/tracks.rs", b""),
            ("src/segments.rs", b""),
            ("src/shows.rs", b""),
            ("src/progress.rs", b""),
            ("src/volume.rs", b""),
            ("src/video.rs", b"BLOCK_FOR_TARGET_TIME\nADVANCED_CONTROL\n"),
            ("ui/main.slint", b"// white\n"),
            ("specs/001-steel-thread.md", notes.as_bytes()),
        ]);
        let failures = check(root.path()).unwrap();
        assert_eq!(
            failures,
            vec![
                Failure::OverLimit {
                    file: PathBuf::from("src/over.rs"),
                    count: 501,
                },
                Failure::Search {
                    rule: "rules/architecture.md",
                    finding: "rg must find nothing, but found:\nsrc/app.rs:1:use slint;".to_owned(),
                },
            ]
        );
        assert_eq!(
            failures[1].to_string(),
            "rules/architecture.md: rg must find nothing, but found:\nsrc/app.rs:1:use slint;"
        );
    }
}
