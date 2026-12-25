//! The test library both test layers browse: a fixed list of video files with realistic sizes
//! (`specs/003-ui-test-harness.md`, FR-2 and FR-3).

use std::fs::{self, File, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

/// One line per file: its size in bytes, a tab, then its path below the library root.
const LIST: &str = include_str!("../test-library.txt");

/// `st_blocks` counts 512-byte units whatever the file system's block size.
const STAT_BLOCK_BYTES: u64 = 512;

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

/// The bytes of disk the file of `metadata` takes, less than its length where it is sparse, as
/// the files of the test library are.
#[must_use]
pub fn disk_space(metadata: &Metadata) -> u64 {
    metadata.blocks() * STAT_BLOCK_BYTES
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
    use std::collections::{BTreeMap, BTreeSet};

    const MIN_SIZE: u64 = 100_000_000;
    const MAX_SIZE: u64 = 4_000_000_000;
    const MIB: u64 = 1024 * 1024;

    const MIN_SERIES: usize = 20;
    const LONG_NAME_CHARS: usize = 200;
    const LARGE_SEASON_FILES: usize = 50;
    const MANY_SEASONS: usize = 12;
    const ANIME_SERIES: usize = 22;
    const FILMS: usize = 7;
    const SHELF_FOLDERS: [&str; 3] = ["Anime", "Films", "TV Shows"];

    /// The listed paths below each series folder of the shelves `Anime` and `TV Shows`, keyed by
    /// the folder's path below the library root.
    fn series_folders() -> BTreeMap<PathBuf, Vec<PathBuf>> {
        let mut folders: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        for entry in entries().unwrap() {
            let mut components = entry.path.components();
            let shelf = components.next().unwrap().as_os_str();
            if shelf == "Films" {
                continue;
            }
            let series = PathBuf::from(shelf).join(components.next().unwrap());
            let below = components.as_path().to_owned();
            if !below.as_os_str().is_empty() {
                folders.entry(series).or_default().push(below);
            }
        }
        folders
    }

    /// The paths below the shelf folder `shelf`, one for each file listed in it.
    fn below_shelf(shelf: &str) -> Vec<PathBuf> {
        entries()
            .unwrap()
            .into_iter()
            .filter_map(|entry| entry.path.strip_prefix(shelf).ok().map(Path::to_owned))
            .collect()
    }

    /// The names of the `Season ` folders directly inside a series folder, from the paths listed
    /// below it.
    fn season_folders(files: &[PathBuf]) -> BTreeSet<String> {
        files
            .iter()
            .filter(|file| file.components().count() > 1)
            .filter_map(|file| file.components().next())
            .map(|season| season.as_os_str().to_string_lossy().into_owned())
            .filter(|season| season.starts_with("Season "))
            .collect()
    }

    fn file_names() -> Vec<String> {
        entries()
            .unwrap()
            .iter()
            .map(|entry| {
                entry
                    .path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    fn is_kana_or_kanji(character: char) -> bool {
        matches!(character, '\u{3040}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}')
    }

    fn is_accented_latin_letter(character: char) -> bool {
        character.is_alphabetic() && matches!(character, '\u{00C0}'..='\u{024F}')
    }

    #[test]
    fn the_library_holds_the_shelf_folders_anime_films_and_tv_shows_and_nothing_at_its_top() {
        let tops: BTreeSet<String> = entries()
            .unwrap()
            .iter()
            .map(|entry| {
                assert!(entry.path.components().count() > 1, "{:?}", entry.path);
                let top = entry.path.components().next().unwrap();
                top.as_os_str().to_string_lossy().into_owned()
            })
            .collect();

        assert_eq!(tops, SHELF_FOLDERS.map(str::to_owned).into());
    }

    #[test]
    fn the_anime_shelf_holds_22_series_folders() {
        let series: BTreeSet<_> = below_shelf("Anime")
            .iter()
            .map(|path| path.components().next().unwrap().as_os_str().to_owned())
            .collect();

        assert_eq!(series.len(), ANIME_SERIES, "{series:?}");
    }

    #[test]
    fn at_least_20_series_folders_hold_2_or_more_files() {
        let series: Vec<_> = series_folders()
            .into_iter()
            .filter(|(_, files)| files.len() >= 2)
            .map(|(folder, _)| folder)
            .collect();

        assert!(series.len() >= MIN_SERIES, "{series:?}");
    }

    #[test]
    fn a_series_folder_holds_2_or_more_season_folders() {
        let has_seasons = series_folders()
            .values()
            .any(|files| season_folders(files).len() >= 2);

        assert!(has_seasons);
    }

    #[test]
    fn a_series_folder_holds_12_season_folders() {
        let twelve_seasons: BTreeSet<String> = (1..=MANY_SEASONS)
            .map(|season| format!("Season {season}"))
            .collect();
        let seasons_per_folder: BTreeMap<_, _> = series_folders()
            .into_iter()
            .map(|(folder, files)| (folder, season_folders(&files)))
            .collect();

        assert!(
            seasons_per_folder
                .values()
                .any(|seasons| *seasons == twelve_seasons),
            "{seasons_per_folder:?}"
        );
    }

    #[test]
    fn a_folder_holds_more_than_50_files() {
        let mut files_per_folder: BTreeMap<PathBuf, usize> = BTreeMap::new();
        for entry in entries().unwrap() {
            let folder = entry.path.parent().unwrap().to_owned();
            *files_per_folder.entry(folder).or_default() += 1;
        }

        let largest = files_per_folder.values().max().unwrap();
        assert!(*largest > LARGE_SEASON_FILES, "{files_per_folder:?}");
    }

    #[test]
    fn the_films_shelf_holds_7_films() {
        let films = below_shelf("Films");

        assert_eq!(films.len(), FILMS, "{films:?}");
    }

    #[test]
    fn films_lie_loose_in_the_films_shelf() {
        let loose = below_shelf("Films")
            .iter()
            .filter(|path| path.components().count() == 1)
            .count();

        assert!(loose >= 2, "{loose} loose files");
    }

    #[test]
    fn a_film_has_a_folder_of_its_own_in_the_films_shelf() {
        let films: Vec<_> = below_shelf("Films")
            .into_iter()
            .filter(|path| path.components().count() == 2)
            .collect();

        assert!(!films.is_empty());
    }

    #[test]
    fn the_tv_shows_shelf_holds_severance_in_two_seasons() {
        let folders = series_folders();

        let severance = &folders[Path::new("TV Shows/Severance")];

        assert_eq!(season_folders(severance).len(), 2, "{severance:?}");
    }

    #[test]
    fn the_tv_shows_shelf_holds_a_series_one_folder_below_its_own_folder() {
        let folders = series_folders();

        let nested = &folders[Path::new("TV Shows/Our Man In...")];

        assert_eq!(
            *nested,
            [PathBuf::from(
                "Our Man In Italy/James.May.Our.Man.In.S02E01.720p.mkv"
            )]
        );
    }

    #[test]
    fn a_name_has_200_or_more_characters() {
        let longest = file_names()
            .iter()
            .map(|name| name.chars().count())
            .max()
            .unwrap();

        assert!(longest >= LONG_NAME_CHARS, "the longest name has {longest}");
    }

    #[test]
    fn a_name_has_no_spaces() {
        assert!(file_names().iter().any(|name| !name.contains(' ')));
    }

    #[test]
    fn a_name_has_kana_or_kanji() {
        assert!(
            file_names()
                .iter()
                .any(|name| name.chars().any(is_kana_or_kanji))
        );
    }

    #[test]
    fn a_name_has_an_accented_latin_letter() {
        assert!(
            file_names()
                .iter()
                .any(|name| name.chars().any(is_accented_latin_letter))
        );
    }

    #[test]
    fn the_character_classes_tell_scripts_apart() {
        assert!(is_kana_or_kanji('ぼ'));
        assert!(is_kana_or_kanji('ロ'));
        assert!(is_kana_or_kanji('葬'));
        assert!(!is_kana_or_kanji('！'));
        assert!(!is_kana_or_kanji('e'));
        assert!(is_accented_latin_letter('é'));
        assert!(!is_accented_latin_letter('e'));
        assert!(!is_accented_latin_letter('×'));
    }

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
            .map(|(_, metadata)| disk_space(metadata))
            .sum();

        assert!(used < MIB, "the library takes {used} bytes of disk");
    }

    #[test]
    fn disk_space_counts_the_written_bytes_of_a_file_and_not_its_holes() {
        let folder = tempfile::tempdir().unwrap();
        let written = folder.path().join("written");
        fs::write(&written, [1; 64 * 1024]).unwrap();
        let sparse = folder.path().join("sparse");
        File::create(&sparse).unwrap().set_len(MAX_SIZE).unwrap();

        let written_space = disk_space(&fs::metadata(&written).unwrap());
        let sparse_space = disk_space(&fs::metadata(&sparse).unwrap());

        assert!(written_space >= 64 * 1024, "{written_space}");
        assert!(sparse_space < MIB, "{sparse_space}");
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
                size: 838_558_136,
                path: PathBuf::from("Anime/86 Eighty-Six/86 Eighty-Six - S01E01 - Undertaker.mkv"),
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
