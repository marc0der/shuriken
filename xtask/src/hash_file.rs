//! The hash files that record the pixel hash of each state of a profile in place of its image: where
//! they live and how they are read (`specs/021-pixel-hashes.md`, FR-1).

use std::collections::BTreeMap;
use std::fs;
use std::io;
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

/// The hash file of `profile` under the repository at `root`.
#[must_use]
pub fn path(root: &Path, profile: &str) -> PathBuf {
    root.join("tests")
        .join("snapshots")
        .join(format!("{profile}.txt"))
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
