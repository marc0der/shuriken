//! Finding video files in the media folder and ordering them in natural path order.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::iter::Peekable;
use std::path::{Path, PathBuf};
use std::str::Chars;

mod roots;
mod user_dirs;

pub use roots::{Roots, roots};
pub use user_dirs::videos_folder;

const VIDEO_EXTENSIONS: [&str; 9] = [
    "mkv", "mp4", "m4v", "avi", "mov", "webm", "ts", "m2ts", "wmv",
];

const SIZE_UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// A video file found under the media folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    pub path: PathBuf,
    pub name: String,
    /// The parent folder relative to its root, empty for files in the root itself.
    pub folder: String,
    pub size: u64,
}

impl Video {
    #[must_use]
    pub fn new(root: &Path, path: PathBuf, size: u64) -> Self {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let parent = path.parent().unwrap_or(Path::new(""));
        let folder = parent
            .strip_prefix(root)
            .unwrap_or(parent)
            .to_string_lossy()
            .into_owned();
        Self {
            path,
            name,
            folder,
            size,
        }
    }
}

/// The videos of every root scanned, each root's in natural path order, and the folders the scan
/// could not read.
#[derive(Debug, Default)]
pub struct Scan {
    pub videos: Vec<Video>,
    pub errors: Vec<ScanError>,
}

#[derive(Debug, thiserror::Error)]
#[error("{}: {reason}", path.display())]
pub struct ScanError {
    pub path: PathBuf,
    pub reason: String,
}

/// Why no media folder can be used.
#[derive(Debug, thiserror::Error)]
pub enum FolderError {
    #[error("usage: shuriken <media-folder>...")]
    Missing,
    #[error("{}: {source}", path.display())]
    Unreadable { path: PathBuf, source: io::Error },
    #[error("{}: given twice", path.display())]
    GivenTwice { path: PathBuf },
    #[error("{}: inside {}", path.display(), other.display())]
    Inside { path: PathBuf, other: PathBuf },
}

/// The media folder: the first argument after the program name, else the Videos folder `videos`
/// gives, checked with `read_dir`.
pub fn media_folder(
    args: impl IntoIterator<Item = OsString>,
    videos: impl FnOnce() -> Option<PathBuf>,
) -> Result<PathBuf, FolderError> {
    let path = args
        .into_iter()
        .nth(1)
        .map(PathBuf::from)
        .or_else(videos)
        .ok_or(FolderError::Missing)?;
    match fs::read_dir(&path) {
        Ok(_) => Ok(path),
        Err(source) => Err(FolderError::Unreadable { path, source }),
    }
}

#[must_use]
pub fn scan(root: &Path) -> Scan {
    scan_with(root, list_folder)
}

fn list_folder(folder: &Path) -> io::Result<Vec<PathBuf>> {
    fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect()
}

/// Walks `root` and its subfolders in natural order, following links and skipping hidden names,
/// listing each folder with `read_dir`. A folder inside `root` is scanned only at its real
/// location; a folder outside it only through the first link to reach it. A folder that
/// `read_dir` fails on, a link whose target cannot be read, and a child whose metadata cannot be
/// read, are recorded and skipped. A child that no longer exists, and is no link, is skipped
/// without a record.
#[must_use]
fn scan_with<F>(root: &Path, read_dir: F) -> Scan
where
    F: FnMut(&Path) -> io::Result<Vec<PathBuf>>,
{
    scan_roots_with(&[root.to_path_buf()], read_dir)
}

/// Scans every root, in command-line order, as `scan_with` scans its root, into one list: each
/// root's videos in natural path order, one root after the other. A real folder that lies in a
/// root is scanned only by that root's walk, at its real location. A folder that lies in none is
/// scanned once, by the first root to reach it (`specs/025-library-shelves.md`, FR-2).
#[must_use]
fn scan_roots_with<F>(roots: &[PathBuf], mut read_dir: F) -> Scan
where
    F: FnMut(&Path) -> io::Result<Vec<PathBuf>>,
{
    let mut scan = Scan::default();
    let real_roots: Vec<PathBuf> = roots
        .iter()
        .map(|root| fs::canonicalize(root).unwrap_or_else(|_| root.clone()))
        .collect();
    let mut visited = HashSet::new();
    for (index, root) in roots.iter().enumerate() {
        let first_video = scan.videos.len();
        let mut folders = vec![root.clone()];
        while let Some(folder) = folders.pop() {
            let real_folder = fs::canonicalize(&folder).unwrap_or_else(|_| folder.clone());
            let owner = real_roots
                .iter()
                .enumerate()
                .find_map(|(owner, real_root)| {
                    let below_root = real_folder.strip_prefix(real_root).ok()?;
                    Some((owner, below_root))
                });
            match owner {
                Some((owner, below_root)) => {
                    if owner != index || folder != root.join(below_root) {
                        continue;
                    }
                }
                None => {
                    if !visited.insert(real_folder) {
                        continue;
                    }
                }
            }
            match read_dir(&folder) {
                Ok(children) => folders.extend(take_children(root, children, &mut scan)),
                Err(error) => scan.errors.push(ScanError {
                    path: folder,
                    reason: error.to_string(),
                }),
            }
        }
        scan.videos[first_video..].sort_by(|a, b| compare_paths(&a.path, &b.path));
    }
    scan
}

/// Adds the videos among `children` to `scan`, built with `root`, and records the children whose
/// metadata cannot be read. Returns the child folders, last in natural order first, so that
/// popping them walks the first one next.
fn take_children(root: &Path, children: Vec<PathBuf>, scan: &mut Scan) -> Vec<PathBuf> {
    let mut children: Vec<PathBuf> = children
        .into_iter()
        .filter(|child| !is_hidden(child))
        .collect();
    children.sort_by(|a, b| compare_paths(a, b));
    let mut child_folders = Vec::new();
    for child in children {
        let metadata = match fs::metadata(&child) {
            Ok(metadata) => metadata,
            Err(error) => {
                if let Ok(target) = fs::read_link(&child) {
                    scan.errors.push(ScanError {
                        path: child,
                        reason: format!("link to {}: {error}", target.display()),
                    });
                    continue;
                }
                if error.kind() == io::ErrorKind::NotFound {
                    continue;
                }
                scan.errors.push(ScanError {
                    path: child,
                    reason: error.to_string(),
                });
                continue;
            }
        };
        if metadata.is_dir() {
            child_folders.push(child);
        } else if metadata.is_file() && is_video(&child) {
            scan.videos.push(Video::new(root, child, metadata.len()));
        }
    }
    child_folders.reverse();
    child_folders
}

#[must_use]
pub fn scan_roots(roots: &[PathBuf]) -> Scan {
    scan_roots_with(roots, list_folder)
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
}

#[must_use]
fn is_video(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        VIDEO_EXTENSIONS
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    })
}

/// Orders paths folder by folder, comparing each pair of components with `natural_cmp`.
#[must_use]
pub(crate) fn compare_paths(a: &Path, b: &Path) -> Ordering {
    let mut a = a.components();
    let mut b = b.components();
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = natural_cmp(
                    &x.as_os_str().to_string_lossy(),
                    &y.as_os_str().to_string_lossy(),
                );
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// Compares ignoring case and with digit runs by value, then exactly, so the order is total.
fn natural_cmp(a: &str, b: &str) -> Ordering {
    natural_cmp_ignoring_case(a, b).then_with(|| a.cmp(b))
}

pub(crate) fn natural_cmp_ignoring_case(a: &str, b: &str) -> Ordering {
    let mut a = a.chars().peekable();
    let mut b = b.chars().peekable();
    loop {
        let order = match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                compare_digit_runs(&take_digit_run(&mut a), &take_digit_run(&mut b))
            }
            (Some(x), Some(y)) => {
                a.next();
                b.next();
                x.to_lowercase().cmp(y.to_lowercase())
            }
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

fn take_digit_run(chars: &mut Peekable<Chars>) -> String {
    let mut run = String::new();
    while let Some(digit) = chars.next_if(char::is_ascii_digit) {
        run.push(digit);
    }
    run
}

/// Compares as strings so that runs of any length compare by value without overflow.
fn compare_digit_runs(a: &str, b: &str) -> Ordering {
    let a = a.trim_start_matches('0');
    let b = b.trim_start_matches('0');
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

#[expect(
    clippy::cast_precision_loss,
    reason = "exact up to 2^53; past it rounds to the nearest f64"
)]
fn bytes_f64(bytes: u64) -> f64 {
    bytes as f64
}

#[must_use]
pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes_f64(bytes);
    let mut unit = 0;
    // 1023.95 and above would print as 1024.0, so it moves to the next unit.
    while value >= 1023.95 && unit < SIZE_UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", SIZE_UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    fn no_videos_folder() -> Option<PathBuf> {
        None
    }

    #[test]
    fn missing_argument_without_a_videos_folder_gives_usage_error() {
        let error = media_folder(args(&["shuriken"]), no_videos_folder).unwrap_err();
        assert!(matches!(error, FolderError::Missing));
        assert_eq!(error.to_string(), "usage: shuriken <media-folder>...");
    }

    #[test]
    fn missing_folder_gives_path_and_reason() {
        let root = tempfile::tempdir().unwrap();
        let missing = root.path().join("absent");
        let error = media_folder(
            args(&["shuriken", missing.to_str().unwrap()]),
            no_videos_folder,
        )
        .unwrap_err();
        let FolderError::Unreadable { path, source } = &error else {
            panic!("expected Unreadable, got {error:?}");
        };
        assert_eq!(path, &missing);
        assert_eq!(source.kind(), io::ErrorKind::NotFound);
        assert_eq!(
            error.to_string(),
            format!("{}: {source}", missing.display())
        );
    }

    #[test]
    fn file_argument_is_unreadable_as_folder() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("Movie.mkv");
        fs::write(&file, b"").unwrap();
        let error = media_folder(
            args(&["shuriken", file.to_str().unwrap()]),
            no_videos_folder,
        )
        .unwrap_err();
        assert!(matches!(error, FolderError::Unreadable { path, .. } if path == file));
    }

    #[test]
    fn readable_folder_is_returned_and_later_arguments_ignored() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().to_str().unwrap();
        assert_eq!(
            media_folder(args(&["shuriken", folder, "extra"]), no_videos_folder).unwrap(),
            root.path()
        );
    }

    #[test]
    fn missing_argument_opens_the_videos_folder() {
        let videos = tempfile::tempdir().unwrap();
        assert_eq!(
            media_folder(args(&["shuriken"]), || Some(videos.path().to_owned())).unwrap(),
            videos.path()
        );
    }

    #[test]
    fn an_argument_wins_over_the_videos_folder() {
        let videos = tempfile::tempdir().unwrap();
        let argument = tempfile::tempdir().unwrap();
        let folder = argument.path().to_str().unwrap();
        assert_eq!(
            media_folder(args(&["shuriken", folder]), || Some(
                videos.path().to_owned()
            ))
            .unwrap(),
            argument.path()
        );
    }

    #[test]
    fn missing_argument_with_a_missing_videos_folder_gives_its_path_and_reason() {
        let root = tempfile::tempdir().unwrap();
        let missing = root.path().join("Videos");
        let error = media_folder(args(&["shuriken"]), || Some(missing.clone())).unwrap_err();
        let FolderError::Unreadable { path, source } = &error else {
            panic!("expected Unreadable, got {error:?}");
        };
        assert_eq!(path, &missing);
        assert_eq!(source.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn extension_match_ignores_case() {
        assert!(is_video(Path::new("Show/Episode.MKV")));
        assert!(is_video(Path::new("Show/Episode.Mp4")));
        assert!(is_video(Path::new("Show/Episode.webM")));
    }

    #[test]
    fn every_listed_extension_is_a_video() {
        for extension in [
            "mkv", "mp4", "m4v", "avi", "mov", "webm", "ts", "m2ts", "wmv",
        ] {
            assert!(is_video(&Path::new("clip").with_extension(extension)));
        }
    }

    #[test]
    fn other_files_are_not_videos() {
        assert!(!is_video(Path::new("notes.txt")));
        assert!(!is_video(Path::new("cover.jpg")));
        assert!(!is_video(Path::new("Episode.mkv.part")));
        assert!(!is_video(Path::new("mkv")));
    }

    #[test]
    fn video_in_media_folder_has_empty_folder() {
        let video = Video::new(Path::new("/media"), PathBuf::from("/media/Movie.mkv"), 2048);
        assert_eq!(video.path, PathBuf::from("/media/Movie.mkv"));
        assert_eq!(video.name, "Movie.mkv");
        assert_eq!(video.folder, "");
        assert_eq!(video.size, 2048);
    }

    #[test]
    fn video_in_subfolder_has_folder_relative_to_media_folder() {
        let video = Video::new(
            Path::new("/media"),
            PathBuf::from("/media/Frieren/Season 1/Frieren - 9.mkv"),
            0,
        );
        assert_eq!(video.name, "Frieren - 9.mkv");
        assert_eq!(video.folder, "Frieren/Season 1");
    }

    #[test]
    fn video_outside_media_folder_keeps_its_whole_parent_folder() {
        let video = Video::new(
            Path::new("/media"),
            PathBuf::from("/elsewhere/Movie.mkv"),
            0,
        );
        assert_eq!(video.folder, "/elsewhere");
    }

    #[test]
    fn frieren_9_sorts_before_frieren_10() {
        assert_eq!(
            compare_paths(
                Path::new("/media/Frieren - 9.mkv"),
                Path::new("/media/Frieren - 10.mkv"),
            ),
            Ordering::Less,
        );
    }

    #[test]
    fn leading_zeros_do_not_change_numeric_value() {
        assert_eq!(natural_cmp("Ep 007", "Ep 10"), Ordering::Less);
        assert_eq!(natural_cmp("Ep 010", "Ep 9"), Ordering::Greater);
    }

    #[test]
    fn digit_runs_longer_than_u64_compare_by_value() {
        assert_eq!(
            natural_cmp("x 99999999999999999999999", "x 100000000000000000000000"),
            Ordering::Less,
        );
    }

    #[test]
    fn natural_order_ignores_case() {
        assert_eq!(natural_cmp("apple.mkv", "Banana.mkv"), Ordering::Less);
        assert_eq!(natural_cmp("ZULU.mkv", "alpha.mkv"), Ordering::Greater);
    }

    #[test]
    fn names_equal_but_for_case_or_zeros_still_have_an_order() {
        assert_ne!(natural_cmp("Movie.mkv", "movie.mkv"), Ordering::Equal);
        assert_ne!(natural_cmp("Ep 01.mkv", "Ep 1.mkv"), Ordering::Equal);
        assert_eq!(natural_cmp("Movie.mkv", "Movie.mkv"), Ordering::Equal);
    }

    #[test]
    fn paths_compare_folder_by_folder() {
        assert_eq!(
            compare_paths(
                Path::new("/media/Show/Season 2/z.mkv"),
                Path::new("/media/Show/Season 10/a.mkv"),
            ),
            Ordering::Less,
        );
        assert_eq!(
            compare_paths(Path::new("/media/a/z.mkv"), Path::new("/media/a b/a.mkv")),
            Ordering::Less,
        );
    }

    #[test]
    fn bytes_f64_pins_every_input() {
        assert_eq!(bytes_f64(1024), 1024.0);
        assert_eq!(bytes_f64(u64::MAX), 18_446_744_073_709_551_616.0);
    }

    #[test]
    fn sizes_below_one_kilobyte_show_whole_bytes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
    }

    #[test]
    fn sizes_from_one_kilobyte_show_one_decimal() {
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(734_003_200), "700.0 MB");
        assert_eq!(format_size(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
    }

    #[test]
    fn size_that_rounds_to_1024_moves_to_the_next_unit() {
        assert_eq!(format_size(1024 * 1024 - 1), "1.0 MB");
    }

    #[test]
    fn sizes_above_terabytes_stay_in_terabytes() {
        assert_eq!(format_size(2048 * 1024_u64.pow(4)), "2048.0 TB");
    }

    fn create_file(path: &Path, size: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0; size]).unwrap();
    }

    fn video_paths(scan: &Scan, root: &Path) -> Vec<PathBuf> {
        scan.videos
            .iter()
            .map(|video| video.path.strip_prefix(root).unwrap().to_path_buf())
            .collect()
    }

    #[test]
    fn scan_finds_videos_in_subfolders_in_natural_order() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Show/Show - 10.mkv"), 0);
        create_file(&root.path().join("Show/Show - 9.mkv"), 0);
        create_file(&root.path().join("Movie.mp4"), 0);
        create_file(&root.path().join("Show/cover.jpg"), 0);

        let scan = scan(root.path());

        assert_eq!(
            video_paths(&scan, root.path()),
            ["Movie.mp4", "Show/Show - 9.mkv", "Show/Show - 10.mkv"].map(PathBuf::from),
        );
    }

    #[test]
    fn scanned_video_has_its_size_and_relative_folder() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Show/Season 1/Episode.mkv"), 3);

        let scan = scan(root.path());

        assert_eq!(scan.videos.len(), 1);
        assert_eq!(scan.videos[0].folder, "Show/Season 1");
        assert_eq!(scan.videos[0].size, 3);
    }

    #[test]
    fn scan_follows_a_linked_folder() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        create_file(&elsewhere.path().join("Movie.mkv"), 0);
        std::os::unix::fs::symlink(elsewhere.path(), root.path().join("Linked")).unwrap();

        let scan = scan(root.path());

        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("Linked/Movie.mkv")],
        );
    }

    #[test]
    fn folder_reached_through_two_links_is_scanned_once() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        create_file(&elsewhere.path().join("Movie.mkv"), 0);
        std::os::unix::fs::symlink(elsewhere.path(), root.path().join("First")).unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), root.path().join("Second")).unwrap();

        let scan = scan(root.path());

        assert_eq!(scan.videos.len(), 1);
    }

    #[test]
    fn scan_with_lists_folders_through_the_given_read_dir() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Listed.mkv"), 0);
        create_file(&root.path().join("Unlisted.mkv"), 0);
        let listed = root.path().join("Listed.mkv");
        let mut folders_read = Vec::new();

        let scan = scan_with(root.path(), |folder| {
            folders_read.push(folder.to_path_buf());
            Ok(vec![listed.clone()])
        });

        assert_eq!(folders_read, [root.path().to_path_buf()]);
        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("Listed.mkv")]
        );
    }

    #[test]
    fn scan_descends_through_nested_folders() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Show/Season 1/Disc 2/Episode.mkv"), 0);

        let scan = scan(root.path());

        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("Show/Season 1/Disc 2/Episode.mkv")],
        );
    }

    #[test]
    fn scan_keeps_videos_with_mixed_case_extensions() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("A.MKV"), 0);
        create_file(&root.path().join("B.Mp4"), 0);
        create_file(&root.path().join("C.m2TS"), 0);

        let scan = scan(root.path());

        assert_eq!(
            video_paths(&scan, root.path()),
            ["A.MKV", "B.Mp4", "C.m2TS"].map(PathBuf::from),
        );
    }

    #[test]
    fn scan_leaves_out_non_video_files() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Movie.mkv"), 0);
        create_file(&root.path().join("notes.txt"), 0);
        create_file(&root.path().join("Movie.mkv.part"), 0);
        create_file(&root.path().join("Extras/poster.jpg"), 0);

        let scan = scan(root.path());

        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("Movie.mkv")]
        );
    }

    #[test]
    fn empty_folder_scans_to_no_videos_and_no_errors() {
        let root = tempfile::tempdir().unwrap();

        let scan = scan(root.path());

        assert!(scan.videos.is_empty());
        assert!(scan.errors.is_empty());
    }

    #[test]
    fn hidden_files_and_folders_are_skipped() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Movie.mkv"), 0);
        create_file(&root.path().join(".Hidden.mkv"), 0);
        create_file(&root.path().join(".trash/Deleted.mkv"), 0);
        create_file(&root.path().join("Show/.Sample.mkv"), 0);

        let scan = scan(root.path());

        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("Movie.mkv")]
        );
    }

    #[test]
    fn link_loop_is_visited_once() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Show/Episode.mkv"), 0);
        std::os::unix::fs::symlink(root.path(), root.path().join("Show/Back to root")).unwrap();
        std::os::unix::fs::symlink(root.path().join("Show"), root.path().join("Show/Again"))
            .unwrap();

        let scan = scan(root.path());

        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("Show/Episode.mkv")],
        );
        assert!(scan.errors.is_empty());
    }

    #[test]
    fn link_inside_keeps_real_path() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Show/Episode.mkv"), 0);
        std::os::unix::fs::symlink(root.path().join("Show"), root.path().join("Alias")).unwrap();

        let scan = scan(root.path());

        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("Show/Episode.mkv")],
        );
    }

    fn scan_root_listed_as(root: &Path, names: [&str; 2]) -> Scan {
        scan_with(root, |folder| {
            if folder == root {
                Ok(names.map(|name| folder.join(name)).to_vec())
            } else {
                list_folder(folder)
            }
        })
    }

    fn link_twice_to_one_outside_folder(root: &Path, outside: &Path) {
        create_file(&outside.join("Movie.mkv"), 0);
        std::os::unix::fs::symlink(outside, root.join("A")).unwrap();
        std::os::unix::fs::symlink(outside, root.join("B")).unwrap();
    }

    #[test]
    fn first_link_wins() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        link_twice_to_one_outside_folder(root.path(), outside.path());

        let scan = scan_root_listed_as(root.path(), ["A", "B"]);

        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("A/Movie.mkv")]
        );
    }

    #[test]
    fn scan_ignores_read_dir_order() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        link_twice_to_one_outside_folder(root.path(), outside.path());

        let scan = scan_root_listed_as(root.path(), ["B", "A"]);

        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("A/Movie.mkv")]
        );
    }

    #[test]
    fn unreadable_subfolder_is_skipped_and_recorded() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Locked/Secret.mkv"), 0);
        create_file(&root.path().join("Open/Episode.mkv"), 0);
        create_file(&root.path().join("Movie.mkv"), 0);
        let locked = root.path().join("Locked");

        let scan = scan_with(root.path(), |folder| {
            if folder == root.path() {
                Ok(["Open", "Locked", "Movie.mkv"]
                    .map(|name| folder.join(name))
                    .to_vec())
            } else if folder == locked {
                Err(io::ErrorKind::PermissionDenied.into())
            } else {
                list_folder(folder)
            }
        });

        assert_eq!(
            video_paths(&scan, root.path()),
            ["Movie.mkv", "Open/Episode.mkv"].map(PathBuf::from),
        );
        assert_eq!(scan.errors.len(), 1);
        assert_eq!(scan.errors[0].path, locked);
        assert_eq!(
            scan.errors[0].reason,
            io::Error::from(io::ErrorKind::PermissionDenied).to_string(),
        );
    }

    #[test]
    fn unreadable_child_is_skipped_and_recorded() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Movie.mkv"), 0);
        let movie = root.path().join("Movie.mkv");
        let ghost = movie.join("Ghost.mkv");

        let scan = scan_with(root.path(), |_| Ok(vec![movie.clone(), ghost.clone()]));

        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("Movie.mkv")]
        );
        assert_eq!(scan.errors.len(), 1);
        assert_eq!(scan.errors[0].path, ghost);
        assert_eq!(
            scan.errors[0].reason,
            fs::metadata(&ghost).unwrap_err().to_string(),
        );
    }

    #[test]
    fn vanished_child_is_skipped_without_a_record() {
        let root = tempfile::tempdir().unwrap();
        let vanished = root.path().join("Vanished.mkv");

        let scan = scan_with(root.path(), |_| Ok(vec![vanished.clone()]));

        assert!(scan.videos.is_empty());
        assert!(scan.errors.is_empty());
    }

    #[test]
    fn a_link_to_a_missing_folder_is_recorded_with_its_target() {
        let root = tempfile::tempdir().unwrap();
        create_file(&root.path().join("Movie.mkv"), 0);
        let missing = root.path().join("Missing");
        let link = root.path().join("Linked");
        std::os::unix::fs::symlink(&missing, &link).unwrap();

        let scan = scan(root.path());

        assert_eq!(
            video_paths(&scan, root.path()),
            [PathBuf::from("Movie.mkv")]
        );
        assert_eq!(scan.errors.len(), 1);
        assert_eq!(scan.errors[0].path, link);
        assert_eq!(
            scan.errors[0].reason,
            format!(
                "link to {}: {}",
                missing.display(),
                fs::metadata(&missing).unwrap_err(),
            ),
        );
    }

    #[test]
    fn scan_error_shows_path_and_reason() {
        let error = ScanError {
            path: PathBuf::from("/media/Locked"),
            reason: "Permission denied (os error 13)".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            "/media/Locked: Permission denied (os error 13)",
        );
    }
}
