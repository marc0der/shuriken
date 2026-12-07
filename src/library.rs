//! Finding video files in the media folder and ordering them for the list.

use std::cmp::Ordering;
use std::iter::Peekable;
use std::path::{Path, PathBuf};
use std::str::Chars;

const VIDEO_EXTENSIONS: [&str; 9] = [
    "mkv", "mp4", "m4v", "avi", "mov", "webm", "ts", "m2ts", "wmv",
];

const SIZE_UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// A video file found under the media folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    pub path: PathBuf,
    pub name: String,
    /// The parent folder relative to the media folder, empty for files in the media folder itself.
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

#[must_use]
pub fn is_video(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        VIDEO_EXTENSIONS
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    })
}

/// Orders paths folder by folder, comparing each pair of components with `natural_cmp`.
#[must_use]
pub fn compare_paths(a: &Path, b: &Path) -> Ordering {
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

fn natural_cmp_ignoring_case(a: &str, b: &str) -> Ordering {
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

#[must_use]
pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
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
}
