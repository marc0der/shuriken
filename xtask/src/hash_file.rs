//! The hash files that record the pixel hash of each state of a profile in place of its image.
//!
//! This is where they live, how they are read and how one line is recorded
//! (`specs/021-pixel-hashes.md`, FR-1, FR-4, FR-5).

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

const HASH_LENGTH: usize = 64;

#[derive(Debug, thiserror::Error)]
pub enum HashFileError {
    #[error("{}, line {line}: {reason}", file.display())]
    Line {
        file: PathBuf,
        line: usize,
        reason: String,
    },
    #[error("cannot access the hash file {}: {source}", file.display())]
    Io { file: PathBuf, source: io::Error },
}

/// The folder of the hash files under the repository at `root`.
#[must_use]
pub fn folder(root: &Path) -> PathBuf {
    root.join("tests").join("snapshots")
}

/// The hash file of `profile` under the repository at `root`.
#[must_use]
pub fn path(root: &Path, profile: &str) -> PathBuf {
    folder(root).join(format!("{profile}.txt"))
}

/// Whether `path` is a hash file: a regular file with the extension `txt`.
#[must_use]
pub fn is_hash_file(path: &Path) -> bool {
    path.is_file() && path.extension().is_some_and(|extension| extension == "txt")
}

/// The pixel hash of each state in the text of the hash file `file`, by state name.
///
/// # Errors
///
/// Returns [`HashFileError::Line`], naming `file` and the 1-based line, for a line that is not a
/// state without whitespace, one space and a hash of 64 characters of `0-9a-f`, and for a state
/// that is not greater than the one before it.
pub fn parse(text: &str, file: &Path) -> Result<BTreeMap<String, String>, HashFileError> {
    let mut hashes = BTreeMap::<String, String>::new();
    for (index, line) in text.split_terminator('\n').enumerate() {
        let bad_line = |reason: String| HashFileError::Line {
            file: file.to_owned(),
            line: index + 1,
            reason,
        };
        let (state, hash) = line
            .split_once(' ')
            .filter(|(state, hash)| {
                !state.is_empty()
                    && !state.contains(char::is_whitespace)
                    && hash.len() == HASH_LENGTH
                    && hash
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
            })
            .ok_or_else(|| {
                bad_line(format!(
                    "expected a state without whitespace, one space and a hash of {HASH_LENGTH} \
                 characters of 0-9a-f, found `{line}`"
                ))
            })?;
        if let Some((previous, _)) = hashes.last_key_value()
            && state <= previous.as_str()
        {
            return Err(bad_line(format!(
                "state `{state}` does not come after `{previous}`; states are sorted by name, \
                 each once"
            )));
        }
        hashes.insert(state.to_owned(), hash.to_owned());
    }
    Ok(hashes)
}

/// The pixel hash of each state in the hash file `file`, by state name: none when the file does
/// not exist.
///
/// # Errors
///
/// Returns [`HashFileError::Io`] when the file exists and cannot be read, and the errors of
/// [`parse`] for its text.
pub fn read(file: &Path) -> Result<BTreeMap<String, String>, HashFileError> {
    match fs::read_to_string(file) {
        Ok(text) => parse(&text, file),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(source) => Err(HashFileError::Io {
            file: file.to_owned(),
            source,
        }),
    }
}

/// The text of a hash file that holds `lines`, a state and its hash per line, sorted by state.
#[must_use]
pub fn render(lines: &BTreeMap<String, String>) -> String {
    lines
        .iter()
        .map(|(state, hash)| format!("{state} {hash}\n"))
        .collect()
}

/// Sets the pixel hash of `state` in the hash file `file`, adding the line when it is missing and
/// keeping every other line, and creates the file and its folders when they do not exist.
///
/// Concurrent calls from threads each hold the file's exclusive lock while they read and write
/// it, so none loses another's line (FR-5).
///
/// # Errors
///
/// Returns [`HashFileError::Io`] when the file cannot be opened, locked, read or written, and
/// [`HashFileError::Line`] when its text, or the line to record, breaks the rules of
/// [`parse`]. The file keeps its text in that case.
pub fn record(file: &Path, state: &str, hash: &str) -> Result<(), HashFileError> {
    let io_error = |source: io::Error| HashFileError::Io {
        file: file.to_owned(),
        source,
    };
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(io_error)?;
    }
    let mut handle = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(file)
        .map_err(io_error)?;
    handle.lock().map_err(io_error)?;
    let mut text = String::new();
    handle.read_to_string(&mut text).map_err(io_error)?;
    let mut lines = parse(&text, file)?;
    lines.insert(state.to_owned(), hash.to_owned());
    let updated = render(&lines);
    // Refuses a state or hash that `read` would reject, before the file is truncated.
    parse(&updated, file)?;
    handle.set_len(0).map_err(io_error)?;
    handle.rewind().map_err(io_error)?;
    handle.write_all(updated.as_bytes()).map_err(io_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;
    use std::thread;

    const FILE: &str = "tests/snapshots/tv-720.txt";
    const HASH_A: &str = "08bdd2476193f2d7d7a363e4f46ca51c272e31fec7d1be729a831909ccc7674e";
    const HASH_B: &str = "1111111111111111111111111111111111111111111111111111111111111111";

    fn failing_line(text: &str) -> usize {
        let error = parse(text, Path::new(FILE)).unwrap_err();
        let HashFileError::Line { file, line, .. } = &error else {
            panic!("not a line error: {error}");
        };
        assert_eq!(file, Path::new(FILE), "{error}");
        assert!(
            error
                .to_string()
                .starts_with(&format!("{FILE}, line {line}:")),
            "{error}"
        );
        *line
    }

    #[test]
    fn only_a_regular_txt_file_is_a_hash_file() {
        let folder = tempfile::tempdir().unwrap();
        let hash_file = folder.path().join("tv-720.txt");
        let other_file = folder.path().join("notes.md");
        let folder_named_txt = folder.path().join("ally.txt");
        fs::write(&hash_file, "").unwrap();
        fs::write(&other_file, "").unwrap();
        fs::create_dir(&folder_named_txt).unwrap();

        assert!(is_hash_file(&hash_file));
        assert!(!is_hash_file(&other_file));
        assert!(!is_hash_file(&folder_named_txt));
        assert!(!is_hash_file(&folder.path().join("missing.txt")));
    }

    #[test]
    fn the_hash_files_are_in_tests_snapshots() {
        assert_eq!(
            folder(Path::new("/repository")),
            Path::new("/repository/tests/snapshots")
        );
    }

    #[test]
    fn the_hash_file_of_a_profile_is_in_the_snapshots_folder() {
        assert_eq!(
            path(Path::new("/repository"), "tv-4k-2x"),
            Path::new("/repository/tests/snapshots/tv-4k-2x.txt")
        );
    }

    #[test]
    fn a_hash_file_parses_to_the_hash_of_each_state() {
        let text = format!("library {HASH_A}\nseasons {HASH_B}\n");

        let hashes = parse(&text, Path::new(FILE)).unwrap();

        assert_eq!(
            hashes,
            BTreeMap::from([
                ("library".to_owned(), HASH_A.to_owned()),
                ("seasons".to_owned(), HASH_B.to_owned()),
            ])
        );
    }

    #[test]
    fn an_empty_hash_file_has_no_state() {
        assert!(parse("", Path::new(FILE)).unwrap().is_empty());
    }

    #[test]
    fn a_missing_hash_file_reads_as_no_state() {
        let folder = tempfile::tempdir().unwrap();

        let hashes = read(&folder.path().join("tv-720.txt")).unwrap();

        assert!(hashes.is_empty());
    }

    #[test]
    fn a_hash_file_on_disk_reads_as_the_hash_of_each_state() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("tv-720.txt");
        fs::write(&file, format!("library {HASH_A}\n")).unwrap();

        let hashes = read(&file).unwrap();

        assert_eq!(
            hashes,
            BTreeMap::from([("library".to_owned(), HASH_A.to_owned())])
        );
    }

    #[test]
    fn a_hash_file_on_disk_that_is_misordered_fails_naming_its_file_and_line() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("tv-720.txt");
        fs::write(&file, format!("seasons {HASH_A}\nlibrary {HASH_B}\n")).unwrap();

        let error = read(&file).unwrap_err();

        assert!(
            matches!(&error, HashFileError::Line { file: named, line: 2, .. } if *named == file),
            "{error}"
        );
    }

    #[test]
    fn a_hash_file_that_cannot_be_read_fails_naming_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("tv-720.txt");
        fs::create_dir(&file).unwrap();

        let error = read(&file).unwrap_err();

        assert!(
            matches!(&error, HashFileError::Io { file: named, .. } if *named == file),
            "{error}"
        );
        assert!(error.to_string().contains("tv-720.txt"), "{error}");
    }

    #[test]
    fn a_line_out_of_order_fails_naming_the_file_and_line() {
        let text = format!("library {HASH_A}\nseasons {HASH_A}\nepisodes {HASH_A}\n");

        assert_eq!(failing_line(&text), 3);
    }

    #[test]
    fn a_state_that_repeats_fails_naming_the_file_and_line() {
        let text = format!("library {HASH_A}\nlibrary {HASH_B}\n");

        assert_eq!(failing_line(&text), 2);
    }

    #[test]
    fn a_hash_of_the_wrong_length_fails_naming_the_file_and_line() {
        for hash in [&HASH_A[1..], &format!("{HASH_A}0")] {
            let text = format!("library {HASH_B}\nseasons {hash}\n");

            assert_eq!(failing_line(&text), 2, "{hash}");
        }
    }

    #[test]
    fn a_blank_line_fails_naming_the_file_and_line() {
        let text = format!("library {HASH_A}\n\nseasons {HASH_A}\n");

        assert_eq!(failing_line(&text), 2);
    }

    #[test]
    fn a_line_with_a_third_word_fails_naming_the_file_and_line() {
        let text = format!("library {HASH_A}\nseasons {HASH_A} more\n");

        assert_eq!(failing_line(&text), 2);
    }

    #[test]
    fn a_line_of_other_content_fails_naming_the_file_and_line() {
        let upper_case = HASH_A.to_uppercase();
        let not_hexadecimal = format!("{}g", &HASH_A[1..]);
        let lines = [
            format!("seasons {upper_case}"),
            format!("seasons {not_hexadecimal}"),
            format!(" {HASH_A}"),
            format!("seasons  {HASH_A}"),
            format!("seasons\t{HASH_A}"),
            format!("sea sons {HASH_A}"),
            format!("sea\tsons {HASH_A}"),
            format!("seasons {HASH_A}\r"),
            "seasons".to_owned(),
        ];
        for line in lines {
            assert_eq!(failing_line(&format!("{line}\n")), 1, "{line:?}");
        }
    }

    const HASH_C: &str = "2222222222222222222222222222222222222222222222222222222222222222";

    fn eight_states() -> Vec<(String, String)> {
        (0..8)
            .map(|index| (format!("state-{index}"), format!("{index:x}").repeat(64)))
            .collect()
    }

    fn recorded_one_at_a_time(file: &Path, states: &[(String, String)]) -> String {
        for (state, hash) in states {
            record(file, state, hash).unwrap();
        }
        fs::read_to_string(file).unwrap()
    }

    fn recorded_at_the_same_moment(file: &Path, states: &[(String, String)]) -> String {
        let start = Barrier::new(states.len());
        thread::scope(|scope| {
            for (state, hash) in states {
                scope.spawn(|| {
                    start.wait();
                    record(file, state, hash).unwrap();
                });
            }
        });
        fs::read_to_string(file).unwrap()
    }

    #[test]
    fn a_hash_file_renders_a_line_per_state_sorted_by_name() {
        let lines = BTreeMap::from([
            ("seasons".to_owned(), HASH_B.to_owned()),
            ("library".to_owned(), HASH_A.to_owned()),
        ]);

        assert_eq!(
            render(&lines),
            format!("library {HASH_A}\nseasons {HASH_B}\n")
        );
        assert_eq!(render(&BTreeMap::new()), "");
    }

    #[test]
    fn a_rendered_hash_file_parses_back_to_its_lines() {
        let lines = BTreeMap::from([
            ("library".to_owned(), HASH_A.to_owned()),
            ("seasons".to_owned(), HASH_B.to_owned()),
        ]);

        assert_eq!(parse(&render(&lines), Path::new(FILE)).unwrap(), lines);
    }

    #[test]
    fn eight_threads_recording_give_the_file_of_one_thread() {
        let states = eight_states();
        for round in 0..40 {
            let folder = tempfile::tempdir().unwrap();
            let one_thread = recorded_one_at_a_time(&folder.path().join("one.txt"), &states);

            let eight_threads =
                recorded_at_the_same_moment(&folder.path().join("eight.txt"), &states);

            assert_eq!(eight_threads, one_thread, "round {round}");
            assert_eq!(eight_threads.lines().count(), 8, "round {round}");
        }
    }

    #[test]
    fn recording_one_state_keeps_the_other_lines() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("tv-720.txt");
        fs::write(
            &file,
            format!("episodes {HASH_A}\nlibrary {HASH_A}\nseasons {HASH_A}\n"),
        )
        .unwrap();

        record(&file, "library", HASH_B).unwrap();

        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            format!("episodes {HASH_A}\nlibrary {HASH_B}\nseasons {HASH_A}\n")
        );
    }

    #[test]
    fn recording_a_new_state_adds_its_line_in_sorted_place() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("tv-720.txt");
        fs::write(&file, format!("episodes {HASH_A}\nseasons {HASH_A}\n")).unwrap();

        record(&file, "library", HASH_B).unwrap();

        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            format!("episodes {HASH_A}\nlibrary {HASH_B}\nseasons {HASH_A}\n")
        );
    }

    #[test]
    fn recording_a_state_twice_keeps_the_last_hash_only() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("tv-720.txt");

        record(&file, "library", HASH_A).unwrap();
        record(&file, "library", HASH_B).unwrap();

        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            format!("library {HASH_B}\n")
        );
    }

    #[test]
    fn recording_creates_the_file_and_its_folders() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder
            .path()
            .join("tests")
            .join("snapshots")
            .join("tv-720.txt");

        record(&file, "library", HASH_A).unwrap();

        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            format!("library {HASH_A}\n")
        );
    }

    #[test]
    fn recording_into_a_misordered_file_fails_and_leaves_it_unchanged() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("tv-720.txt");
        let misordered = format!("seasons {HASH_A}\nlibrary {HASH_B}\n");
        fs::write(&file, &misordered).unwrap();

        let error = record(&file, "episodes", HASH_C).unwrap_err();

        assert!(
            matches!(&error, HashFileError::Line { file: named, line: 2, .. } if *named == file),
            "{error}"
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), misordered);
    }

    #[test]
    fn recording_a_line_that_would_not_read_back_fails_and_leaves_the_file_unchanged() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("tv-720.txt");
        let before = format!("library {HASH_A}\n");
        fs::write(&file, &before).unwrap();

        for (state, hash) in [("sea sons", HASH_B), ("seasons", "abc"), ("", HASH_B)] {
            let error = record(&file, state, hash).unwrap_err();

            assert!(
                matches!(&error, HashFileError::Line { file: named, .. } if *named == file),
                "{state:?} {hash:?}: {error}"
            );
            assert_eq!(fs::read_to_string(&file).unwrap(), before);
        }
    }

    #[test]
    fn recording_into_a_hash_file_that_cannot_be_opened_fails_naming_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("tv-720.txt");
        fs::create_dir(&file).unwrap();

        let error = record(&file, "library", HASH_A).unwrap_err();

        assert!(
            matches!(&error, HashFileError::Io { file: named, .. } if *named == file),
            "{error}"
        );
    }
}
