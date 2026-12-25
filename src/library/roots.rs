//! The roots: the folders given on the command line, or the Videos folder when none is given.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::{FolderError, videos_folder};

/// Every root in command-line order, and why some of them cannot be read.
#[derive(Debug)]
pub struct Roots {
    pub folders: Vec<PathBuf>,
    pub unreadable: Vec<FolderError>,
}

/// The roots: each argument after the program name, else the Videos folder that `lookup` leads
/// to, each checked with `read_dir`.
///
/// `Roots::unreadable` holds the failures of the roots that cannot be read, in the order of
/// `Roots::folders`. When none can be read, the first of them is the error. Two roots with a real
/// path that are one folder, or one inside the other, by their real paths, are an error too
/// (`specs/025-library-shelves.md, FR-1`).
pub fn roots(
    args: impl IntoIterator<Item = OsString>,
    lookup: impl Fn(&str) -> Option<OsString>,
) -> Result<Roots, FolderError> {
    let mut folders: Vec<PathBuf> = args.into_iter().skip(1).map(PathBuf::from).collect();
    if folders.is_empty() {
        folders.push(videos_folder(lookup).ok_or(FolderError::Missing)?);
    }
    let mut unreadable = Vec::new();
    let mut real_paths = Vec::new();
    for path in &folders {
        if let Err(source) = fs::read_dir(path) {
            unreadable.push(FolderError::Unreadable {
                path: path.clone(),
                source,
            });
        }
        real_paths.extend(fs::canonicalize(path).map(|real| (path.as_path(), real)));
    }
    if unreadable.len() == folders.len()
        && let Some(first) = unreadable.drain(..).next()
    {
        return Err(first);
    }
    if let Some(overlap) = first_overlap(&real_paths) {
        return Err(overlap);
    }
    Ok(Roots {
        folders,
        unreadable,
    })
}

/// The first overlap in command-line order of the later root: one real folder given twice, or one
/// real folder inside another.
fn first_overlap(roots: &[(&Path, PathBuf)]) -> Option<FolderError> {
    for (index, (later, later_real)) in roots.iter().enumerate() {
        for (earlier, earlier_real) in &roots[..index] {
            if later_real == earlier_real {
                return Some(FolderError::GivenTwice {
                    path: later.to_path_buf(),
                });
            }
            let (inner, outer) = if later_real.starts_with(earlier_real) {
                (later, earlier)
            } else if earlier_real.starts_with(later_real) {
                (earlier, later)
            } else {
                continue;
            };
            return Some(FolderError::Inside {
                path: inner.to_path_buf(),
                other: outer.to_path_buf(),
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::super::{Scan, scan_roots};
    use super::*;

    fn arguments(folders: &[&Path]) -> Vec<OsString> {
        let program = OsString::from("shuriken");
        let folders = folders.iter().map(|folder| folder.as_os_str().to_owned());
        std::iter::once(program).chain(folders).collect()
    }

    fn no_environment(_: &str) -> Option<OsString> {
        None
    }

    fn environment_with_videos_folder(
        config_home: &Path,
        videos: &Path,
    ) -> impl Fn(&str) -> Option<OsString> + use<> {
        let user_dirs = format!("XDG_VIDEOS_DIR=\"{}\"\n", videos.display());
        fs::write(config_home.join("user-dirs.dirs"), user_dirs).unwrap();
        let config_home = config_home.as_os_str().to_owned();
        move |name| (name == "XDG_CONFIG_HOME").then(|| config_home.clone())
    }

    fn unreadable_path(error: &FolderError) -> &Path {
        let FolderError::Unreadable { path, .. } = error else {
            panic!("expected Unreadable, got {error:?}");
        };
        path
    }

    #[test]
    fn every_argument_after_the_program_name_is_a_root_in_order() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();

        let roots = roots(arguments(&[first.path(), second.path()]), no_environment).unwrap();

        assert_eq!(roots.folders, [first.path(), second.path()]);
        assert!(roots.unreadable.is_empty());
    }

    #[test]
    fn an_argument_wins_over_the_videos_folder() {
        let argument = tempfile::tempdir().unwrap();
        let videos = tempfile::tempdir().unwrap();
        let config_home = tempfile::tempdir().unwrap();
        let environment = environment_with_videos_folder(config_home.path(), videos.path());

        let roots = roots(arguments(&[argument.path()]), environment).unwrap();

        assert_eq!(roots.folders, [argument.path()]);
    }

    #[test]
    fn without_an_argument_the_videos_folder_is_the_only_root() {
        let videos = tempfile::tempdir().unwrap();
        let config_home = tempfile::tempdir().unwrap();
        let environment = environment_with_videos_folder(config_home.path(), videos.path());

        let roots = roots(arguments(&[]), environment).unwrap();

        assert_eq!(roots.folders, [videos.path()]);
        assert!(roots.unreadable.is_empty());
    }

    #[test]
    fn without_an_argument_or_a_videos_folder_the_usage_is_the_error() {
        let error = roots(arguments(&[]), no_environment).unwrap_err();

        assert!(matches!(error, FolderError::Missing));
        assert_eq!(error.to_string(), "usage: shuriken <media-folder>...");
    }

    #[test]
    fn without_an_argument_a_missing_videos_folder_gives_its_path_and_reason() {
        let base = tempfile::tempdir().unwrap();
        let missing = base.path().join("Videos");
        let config_home = tempfile::tempdir().unwrap();
        let environment = environment_with_videos_folder(config_home.path(), &missing);

        let error = roots(arguments(&[]), environment).unwrap_err();

        let FolderError::Unreadable { path, source } = &error else {
            panic!("expected Unreadable, got {error:?}");
        };
        assert_eq!(path, &missing);
        assert_eq!(source.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_missing_root_beside_readable_ones_stays_a_root_and_is_listed_as_unreadable() {
        let first = tempfile::tempdir().unwrap();
        let base = tempfile::tempdir().unwrap();
        let missing = base.path().join("absent");
        let last = tempfile::tempdir().unwrap();

        let roots = roots(
            arguments(&[first.path(), &missing, last.path()]),
            no_environment,
        )
        .unwrap();

        assert_eq!(roots.folders, [first.path(), &missing, last.path()]);
        let [error] = roots.unreadable.as_slice() else {
            panic!("expected one failure, got {:?}", roots.unreadable);
        };
        let FolderError::Unreadable { path, source } = error else {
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
    fn a_file_given_as_a_root_is_unreadable_and_the_others_are_kept() {
        let file_folder = tempfile::tempdir().unwrap();
        let file = file_folder.path().join("Movie.mkv");
        fs::write(&file, b"").unwrap();
        let base = tempfile::tempdir().unwrap();

        let roots = roots(arguments(&[&file, base.path()]), no_environment).unwrap();

        assert_eq!(roots.folders, [file.as_path(), base.path()]);
        let [error] = roots.unreadable.as_slice() else {
            panic!("expected one failure, got {:?}", roots.unreadable);
        };
        assert_eq!(unreadable_path(error), file);
    }

    #[test]
    fn a_file_inside_another_root_is_inside_it() {
        let base = tempfile::tempdir().unwrap();
        let file = base.path().join("Movie.mkv");
        fs::write(&file, b"").unwrap();

        let error = roots(arguments(&[&file, base.path()]), no_environment).unwrap_err();

        let FolderError::Inside { path, other } = &error else {
            panic!("expected Inside, got {error:?}");
        };
        assert_eq!(
            (path.as_path(), other.as_path()),
            (file.as_path(), base.path())
        );
    }

    #[test]
    fn an_unreadable_root_given_twice_is_given_twice() {
        let file_folder = tempfile::tempdir().unwrap();
        let file = file_folder.path().join("Movie.mkv");
        fs::write(&file, b"").unwrap();
        let readable = tempfile::tempdir().unwrap();

        let error = roots(arguments(&[&file, readable.path(), &file]), no_environment).unwrap_err();

        assert!(matches!(&error, FolderError::GivenTwice { path } if path == &file));
    }

    #[test]
    fn unreadable_roots_are_listed_in_the_order_of_the_folders() {
        let base = tempfile::tempdir().unwrap();
        let readable = tempfile::tempdir().unwrap();
        let first = base.path().join("first");
        let second = base.path().join("second");

        let roots = roots(
            arguments(&[&second, readable.path(), &first]),
            no_environment,
        )
        .unwrap();

        let listed: Vec<&Path> = roots.unreadable.iter().map(unreadable_path).collect();
        assert_eq!(listed, [second.as_path(), first.as_path()]);
    }

    #[test]
    fn no_readable_root_returns_the_first_error() {
        let base = tempfile::tempdir().unwrap();
        let first = base.path().join("first");
        let second = base.path().join("second");

        let error = roots(arguments(&[&first, &second]), no_environment).unwrap_err();

        assert_eq!(unreadable_path(&error), first);
    }

    #[test]
    fn a_single_unreadable_root_returns_its_error() {
        let base = tempfile::tempdir().unwrap();
        let missing = base.path().join("absent");

        let error = roots(arguments(&[&missing]), no_environment).unwrap_err();

        assert_eq!(unreadable_path(&error), missing);
    }

    fn link(target: &Path, link: &Path) {
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    fn folder_in(base: &Path, name: &str) -> PathBuf {
        let folder = base.join(name);
        fs::create_dir(&folder).unwrap();
        folder
    }

    #[test]
    fn a_folder_given_twice_names_the_later_argument() {
        let folder = tempfile::tempdir().unwrap();
        let again = folder.path().join(".");

        let error = roots(arguments(&[folder.path(), &again]), no_environment).unwrap_err();

        assert!(matches!(&error, FolderError::GivenTwice { path } if path == &again));
        assert_eq!(
            error.to_string(),
            format!("{}: given twice", again.display())
        );
    }

    #[test]
    fn a_link_given_after_its_folder_is_the_one_given_twice() {
        let base = tempfile::tempdir().unwrap();
        let folder = folder_in(base.path(), "Anime");
        let alias = base.path().join("Alias");
        link(&folder, &alias);

        let error = roots(arguments(&[&folder, &alias]), no_environment).unwrap_err();

        assert!(matches!(&error, FolderError::GivenTwice { path } if path == &alias));
    }

    #[test]
    fn a_folder_given_after_its_link_is_the_one_given_twice() {
        let base = tempfile::tempdir().unwrap();
        let folder = folder_in(base.path(), "Anime");
        let alias = base.path().join("Alias");
        link(&folder, &alias);

        let error = roots(arguments(&[&alias, &folder]), no_environment).unwrap_err();

        assert!(matches!(&error, FolderError::GivenTwice { path } if path == &folder));
    }

    #[test]
    fn a_link_into_another_root_is_inside_it() {
        let base = tempfile::tempdir().unwrap();
        let outer = folder_in(base.path(), "Videos");
        let target = folder_in(&outer, "Anime");
        let elsewhere = tempfile::tempdir().unwrap();
        let alias = elsewhere.path().join("Alias");
        link(&target, &alias);

        let error = roots(arguments(&[&outer, &alias]), no_environment).unwrap_err();

        let FolderError::Inside { path, other } = &error else {
            panic!("expected Inside, got {error:?}");
        };
        assert_eq!((path, other), (&alias, &outer));
        assert_eq!(
            error.to_string(),
            format!("{}: inside {}", alias.display(), outer.display())
        );
    }

    #[test]
    fn a_folder_below_an_earlier_root_is_inside_it() {
        let outer = tempfile::tempdir().unwrap();
        let inner = folder_in(outer.path(), "Anime");

        let error = roots(arguments(&[outer.path(), &inner]), no_environment).unwrap_err();

        let FolderError::Inside { path, other } = &error else {
            panic!("expected Inside, got {error:?}");
        };
        assert_eq!(
            (path.as_path(), other.as_path()),
            (inner.as_path(), outer.path())
        );
    }

    #[test]
    fn an_outer_root_given_later_still_names_the_inner_one_as_inside() {
        let outer = tempfile::tempdir().unwrap();
        let inner = folder_in(outer.path(), "Anime");

        let error = roots(arguments(&[&inner, outer.path()]), no_environment).unwrap_err();

        let FolderError::Inside { path, other } = &error else {
            panic!("expected Inside, got {error:?}");
        };
        assert_eq!(
            (path.as_path(), other.as_path()),
            (inner.as_path(), outer.path())
        );
    }

    #[test]
    fn a_root_whose_name_only_begins_like_another_is_not_inside_it() {
        let base = tempfile::tempdir().unwrap();
        let anime = folder_in(base.path(), "Anime");
        let movies = folder_in(base.path(), "Anime Movies");

        let roots = roots(arguments(&[&anime, &movies]), no_environment).unwrap();

        assert_eq!(roots.folders, [anime, movies]);
    }

    #[test]
    fn a_root_given_twice_is_an_error_beside_an_unreadable_root() {
        let folder = tempfile::tempdir().unwrap();
        let base = tempfile::tempdir().unwrap();
        let missing = base.path().join("absent");

        let error = roots(
            arguments(&[folder.path(), &missing, folder.path()]),
            no_environment,
        )
        .unwrap_err();

        assert!(matches!(error, FolderError::GivenTwice { .. }));
    }

    #[test]
    fn a_missing_root_given_twice_is_not_compared() {
        let readable = tempfile::tempdir().unwrap();
        let base = tempfile::tempdir().unwrap();
        let missing = base.path().join("absent");

        let roots = roots(
            arguments(&[&missing, readable.path(), &missing]),
            no_environment,
        )
        .unwrap();

        let listed: Vec<&Path> = roots.unreadable.iter().map(unreadable_path).collect();
        assert_eq!(listed, [missing.as_path(), missing.as_path()]);
    }

    fn empty_file(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
    }

    fn video_paths(scan: &Scan) -> Vec<&Path> {
        scan.videos
            .iter()
            .map(|video| video.path.as_path())
            .collect()
    }

    #[test]
    fn scan_roots_lists_each_root_in_turn_with_folders_relative_to_its_own_root() {
        let base = tempfile::tempdir().unwrap();
        let first = folder_in(base.path(), "Zeta");
        let second = folder_in(base.path(), "Alpha");
        empty_file(&first.join("Show/Show - 01.mkv"));
        empty_file(&second.join("Film.mkv"));

        let scan = scan_roots(&[first.clone(), second.clone()]);

        assert_eq!(
            video_paths(&scan),
            [first.join("Show/Show - 01.mkv"), second.join("Film.mkv")],
        );
        let folders: Vec<&str> = scan
            .videos
            .iter()
            .map(|video| video.folder.as_str())
            .collect();
        assert_eq!(folders, ["Show", ""]);
    }

    #[test]
    fn scan_roots_leaves_a_folder_linked_from_another_root_to_the_root_it_lies_in() {
        let base = tempfile::tempdir().unwrap();
        let linking = folder_in(base.path(), "Linking");
        let owning = folder_in(base.path(), "Owning");
        empty_file(&owning.join("Anime/Bleach - 01.mkv"));
        link(&owning.join("Anime"), &linking.join("Alias"));
        link(&owning.join("Anime"), &linking.join("Anime"));

        for roots in [[linking.clone(), owning.clone()], [owning.clone(), linking]] {
            let scan = scan_roots(&roots);

            assert_eq!(video_paths(&scan), [owning.join("Anime/Bleach - 01.mkv")]);
            assert_eq!(scan.videos[0].folder, "Anime");
        }
    }

    #[test]
    fn scan_roots_gives_a_folder_linked_from_two_roots_to_the_first_root() {
        let base = tempfile::tempdir().unwrap();
        let first = folder_in(base.path(), "First");
        let second = folder_in(base.path(), "Second");
        let outside = folder_in(base.path(), "Outside");
        empty_file(&outside.join("Film.mkv"));
        link(&outside, &first.join("Shared"));
        link(&outside, &second.join("Shared"));

        let scan = scan_roots(&[first.clone(), second.clone()]);
        assert_eq!(video_paths(&scan), [first.join("Shared/Film.mkv")]);
        assert_eq!(scan.videos[0].folder, "Shared");

        let scan = scan_roots(&[second.clone(), first]);
        assert_eq!(video_paths(&scan), [second.join("Shared/Film.mkv")]);
    }

    #[test]
    fn scan_roots_records_a_missing_root_and_scans_the_others() {
        let base = tempfile::tempdir().unwrap();
        let before = folder_in(base.path(), "Before");
        let missing = base.path().join("Absent");
        let after = folder_in(base.path(), "After");
        empty_file(&before.join("A.mkv"));
        empty_file(&after.join("B.mkv"));

        let scan = scan_roots(&[before.clone(), missing.clone(), after.clone()]);

        assert_eq!(
            video_paths(&scan),
            [before.join("A.mkv"), after.join("B.mkv")]
        );
        let [error] = scan.errors.as_slice() else {
            panic!("expected one error, got {:?}", scan.errors);
        };
        assert_eq!(error.path, missing);
        assert_eq!(
            error.reason,
            fs::read_dir(&missing).unwrap_err().to_string()
        );
    }

    fn error_paths(scan: &Scan) -> Vec<&Path> {
        scan.errors
            .iter()
            .map(|error| error.path.as_path())
            .collect()
    }

    #[test]
    fn scan_roots_records_a_missing_root_below_another_root() {
        let base = tempfile::tempdir().unwrap();
        let outer = fs::canonicalize(base.path()).unwrap();
        let missing = outer.join("Absent");
        empty_file(&outer.join("Film.mkv"));

        let scan = scan_roots(&[outer.clone(), missing.clone()]);

        assert_eq!(video_paths(&scan), [outer.join("Film.mkv")]);
        assert_eq!(error_paths(&scan), [missing.as_path()]);
    }

    #[test]
    fn scan_roots_records_a_missing_root_given_twice_each_time() {
        let readable = tempfile::tempdir().unwrap();
        let base = tempfile::tempdir().unwrap();
        let missing = base.path().join("Absent");

        let scan = scan_roots(&[
            missing.clone(),
            readable.path().to_path_buf(),
            missing.clone(),
        ]);

        assert_eq!(error_paths(&scan), [missing.as_path(), missing.as_path()]);
    }

    #[test]
    fn scan_roots_scans_the_roots_after_an_empty_path() {
        let base = tempfile::tempdir().unwrap();
        let second = folder_in(base.path(), "Films");
        empty_file(&second.join("Film.mkv"));

        let scan = scan_roots(&[PathBuf::new(), second.clone()]);

        assert_eq!(video_paths(&scan), [second.join("Film.mkv")]);
        assert_eq!(error_paths(&scan), [Path::new("")]);
    }
}
