//! The test library both test layers browse: a fixed list of video files with realistic sizes
//! (`specs/003-ui-test-harness.md`, FR-2 and FR-3).

use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

/// One line per file: its size in bytes, a tab, then its path below the library root.
const LIST: &str = include_str!("../test-library.txt");

/// A file of the test library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub size: u64,
    /// The path below the library root.
    pub path: PathBuf,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("test-library.txt line {line}: {problem}")]
pub struct MalformedLine {
    pub line: usize,
    pub problem: Problem,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("no tab between the size and the path")]
    MissingTab,
    #[error("`{0}` is not a size in bytes")]
    NotASize(String),
    #[error("`{0}` is not a path below the library root")]
    NotBelowRoot(String),
}

#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    #[error(transparent)]
    List(#[from] MalformedLine),
    #[error("cannot create `{path}`: {source}")]
    Create { path: PathBuf, source: io::Error },
}

/// Creates every file of the test library below `root` as a sparse file of its listed size,
/// creating `root` and the folders on the way.
///
/// # Errors
///
/// Returns [`GenerateError::List`] when the list is malformed, and [`GenerateError::Create`]
/// naming the folder or file that could not be created or sized.
pub fn generate(root: &Path) -> Result<(), GenerateError> {
    for entry in entries()? {
        let path = root.join(&entry.path);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|source| GenerateError::Create {
                path: folder.to_owned(),
                source,
            })?;
        }
        File::create(&path)
            .and_then(|file| file.set_len(entry.size))
            .map_err(|source| GenerateError::Create { path, source })?;
    }
    Ok(())
}

/// The files of the test library, in the order of its list.
///
/// # Errors
///
/// Returns [`MalformedLine`] for the first line that is not a size, a tab and a relative path.
pub fn entries() -> Result<Vec<Entry>, MalformedLine> {
    parse(LIST)
}

fn parse(list: &str) -> Result<Vec<Entry>, MalformedLine> {
    list.lines()
        .enumerate()
        .map(|(index, line)| {
            parse_line(line).map_err(|problem| MalformedLine {
                line: index + 1,
                problem,
            })
        })
        .collect()
}

fn parse_line(line: &str) -> Result<Entry, Problem> {
    let (size, path) = line.split_once('\t').ok_or(Problem::MissingTab)?;
    let size = size
        .parse()
        .map_err(|_| Problem::NotASize(size.to_owned()))?;
    if !is_below_root(Path::new(path)) {
        return Err(Problem::NotBelowRoot(path.to_owned()));
    }
    Ok(Entry {
        size,
        path: PathBuf::from(path),
    })
}

fn is_below_root(path: &Path) -> bool {
    path.components().next().is_some()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    const MIN_SIZE: u64 = 100_000_000;
    const MAX_SIZE: u64 = 4_000_000_000;
    const MIB: u64 = 1024 * 1024;
    /// `st_blocks` counts 512-byte units whatever the file system's block size.
    const STAT_BLOCK_BYTES: u64 = 512;

    fn generated() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        generate(root.path()).unwrap();
        root
    }

    /// Every path below `root`, files and folders, with its metadata, in no particular order.
    fn walk(root: &Path) -> Vec<(PathBuf, fs::Metadata)> {
        let mut found = Vec::new();
        let mut folders = vec![root.to_owned()];
        while let Some(folder) = folders.pop() {
            for item in fs::read_dir(&folder).unwrap() {
                let path = item.unwrap().path();
                let metadata = fs::symlink_metadata(&path).unwrap();
                if metadata.is_dir() {
                    folders.push(path.clone());
                }
                found.push((path.strip_prefix(root).unwrap().to_owned(), metadata));
            }
        }
        found
    }

    fn sorted_files(root: &Path) -> Vec<(PathBuf, u64)> {
        let mut files: Vec<_> = walk(root)
            .into_iter()
            .filter(|(_, metadata)| metadata.is_file())
            .map(|(path, metadata)| (path, metadata.len()))
            .collect();
        files.sort();
        files
    }

    #[test]
    fn generate_creates_the_same_listed_files_on_every_run() {
        let first = generated();
        let second = generated();
        let mut listed: Vec<_> = entries()
            .unwrap()
            .into_iter()
            .map(|entry| (entry.path, entry.size))
            .collect();
        listed.sort();

        assert_eq!(sorted_files(first.path()), listed);
        assert_eq!(sorted_files(second.path()), listed);
    }

    #[test]
    fn generate_takes_less_than_1_mib_of_disk() {
        let root = generated();

        let used: u64 = walk(root.path())
            .iter()
            .map(|(_, metadata)| metadata.blocks() * STAT_BLOCK_BYTES)
            .sum();

        assert!(used < MIB, "the library takes {used} bytes of disk");
    }

    #[test]
    fn generate_names_the_path_it_cannot_create() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("a file");
        File::create(&root).unwrap();

        let error = generate(&root).unwrap_err();

        let GenerateError::Create { path, .. } = &error else {
            panic!("expected a create error, got {error:?}");
        };
        assert!(path.starts_with(&root), "{}", path.display());
        assert!(error.to_string().contains("a file"), "{error}");
    }

    #[test]
    fn entries_read_every_line_of_the_repository_list() {
        let entries = entries().unwrap();

        assert_eq!(entries.len(), LIST.lines().count());
        assert_eq!(
            entries[0],
            Entry {
                size: 3_042_687_774,
                path: PathBuf::from("Akira (1988).mkv"),
            }
        );
    }

    #[test]
    fn every_size_lies_between_100_mb_and_4_gb() {
        for entry in entries().unwrap() {
            assert!(
                (MIN_SIZE..=MAX_SIZE).contains(&entry.size),
                "{}: {} bytes",
                entry.path.display(),
                entry.size
            );
        }
    }

    #[test]
    fn parse_reads_a_size_and_a_path_below_the_root_per_line() {
        let entries = parse("1500\tShow/Season 1/Episode 1.mkv\n200\tMovie.mp4\n").unwrap();

        assert_eq!(
            entries,
            [
                Entry {
                    size: 1500,
                    path: PathBuf::from("Show/Season 1/Episode 1.mkv"),
                },
                Entry {
                    size: 200,
                    path: PathBuf::from("Movie.mp4"),
                },
            ]
        );
    }

    #[test]
    fn parse_rejects_a_line_without_a_tab() {
        let error = parse("1500\tMovie.mkv\n1500 Show.mkv\n").unwrap_err();

        assert_eq!(
            error,
            MalformedLine {
                line: 2,
                problem: Problem::MissingTab,
            }
        );
        assert_eq!(
            error.to_string(),
            "test-library.txt line 2: no tab between the size and the path"
        );
    }

    #[test]
    fn parse_rejects_a_size_that_is_not_a_number() {
        let error = parse("1.4 GB\tMovie.mkv\n").unwrap_err();

        assert_eq!(error.problem, Problem::NotASize("1.4 GB".to_owned()));
    }

    #[test]
    fn parse_rejects_a_path_that_is_not_below_the_root() {
        for path in [
            "",
            "/media/Movie.mkv",
            "../Movie.mkv",
            "Show/../../Movie.mkv",
        ] {
            let error = parse(&format!("1500\t{path}")).unwrap_err();

            assert_eq!(error.problem, Problem::NotBelowRoot(path.to_owned()));
        }
    }
}
