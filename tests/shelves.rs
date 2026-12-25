use std::fs;

use shuriken::library;
use shuriken::shows::{self, ShelfKind, Shows};
use tempfile::TempDir;

type RootLayout<'a> = (&'a str, &'a [&'a str]);

/// Builds one root folder for each layout, scans them all and shelves what the scan found.
///
/// Each layout is a folder name and the relative paths of the empty files below it. The folders
/// lie in temporary folders of their own, so two roots may share a name.
fn shelves_of(layouts: &[RootLayout]) -> Shows {
    let parents: Vec<TempDir> = layouts.iter().map(|_| TempDir::new().unwrap()).collect();
    let roots: Vec<_> = layouts
        .iter()
        .zip(&parents)
        .map(|((name, files), parent)| {
            let root = parent.path().join(name);
            fs::create_dir_all(&root).unwrap();
            for file in *files {
                let path = root.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::File::create(&path).unwrap();
            }
            root
        })
        .collect();
    let scan = library::scan_roots(&roots);
    assert!(scan.errors.is_empty(), "scan errors: {:?}", scan.errors);
    shows::shelve(&roots, &scan.videos)
}

fn shelf_names(shows: &Shows) -> Vec<&str> {
    shows
        .shelves
        .iter()
        .map(|shelf| shelf.name.as_str())
        .collect()
}

fn series_of_shelf(shows: &Shows, shelf: usize) -> Vec<&str> {
    shows.series[shows.shelves[shelf].items.clone()]
        .iter()
        .map(|series| series.name.as_str())
        .collect()
}

#[test]
fn roots_give_shelves_in_argument_order() {
    let shows = shelves_of(&[
        ("TV Shows", &["Gantz/Season 1/Gantz - 01.mkv"]),
        ("Anime", &["Bleach/Season 1/Bleach - 01.mkv"]),
    ]);

    assert_eq!(shelf_names(&shows), ["TV Shows", "Anime"]);
    assert_eq!(series_of_shelf(&shows, 0), ["Gantz"]);
    assert_eq!(series_of_shelf(&shows, 1), ["Bleach"]);
}

#[test]
fn roots_without_a_video_give_an_empty_series_shelf() {
    let shows = shelves_of(&[
        ("Anime", &["Bleach/Season 1/Bleach - 01.mkv"]),
        ("Empty", &[]),
        ("Notes", &["readme.txt"]),
    ]);

    assert_eq!(shelf_names(&shows), ["Anime", "Empty", "Notes"]);
    for shelf in &shows.shelves[1..] {
        assert_eq!(shelf.kind, ShelfKind::Series);
        assert!(shelf.items.is_empty(), "items of {}", shelf.name);
    }
    assert_eq!(series_of_shelf(&shows, 0), ["Bleach"]);
}

#[test]
fn roots_of_one_name_give_two_shelves_of_that_name() {
    let shows = shelves_of(&[
        ("Anime", &["Bleach/Season 1/Bleach - 01.mkv"]),
        ("Anime", &["Gantz/Season 1/Gantz - 01.mkv"]),
    ]);

    assert_eq!(shelf_names(&shows), ["Anime", "Anime"]);
    assert_eq!(series_of_shelf(&shows, 0), ["Bleach"]);
    assert_eq!(series_of_shelf(&shows, 1), ["Gantz"]);
}
