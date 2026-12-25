use std::fs;
use std::path::{Path, PathBuf};

use shuriken::library::{self, Video};
use shuriken::shows::{self, Film, Series, ShelfKind, Shows};
use tempfile::TempDir;
use xtask::demo_media::DEMO_SERIES;

type RootLayout<'a> = (&'a str, &'a [&'a str]);

/// Creates `root` and an empty file at each relative path of `files` below it.
fn touch_files<P: AsRef<Path>>(root: &Path, files: impl IntoIterator<Item = P>) {
    fs::create_dir_all(root).unwrap();
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::File::create(&path).unwrap();
    }
}

/// Builds one root folder for each layout, scans them all and shelves what the scan found.
///
/// Each layout is a folder name and the relative paths of the empty files below it. The folders
/// lie in temporary folders of their own, so two roots may share a name.
fn shelves_of(layouts: &[RootLayout]) -> Shows {
    shelves_and_videos_of(layouts).0
}

/// Like `shelves_of`, with the scanned videos that `Film::video` and the episodes index.
fn shelves_and_videos_of(layouts: &[RootLayout]) -> (Shows, Vec<Video>) {
    let parents: Vec<TempDir> = layouts.iter().map(|_| TempDir::new().unwrap()).collect();
    let roots: Vec<_> = layouts
        .iter()
        .zip(&parents)
        .map(|((name, files), parent)| {
            let root = parent.path().join(name);
            touch_files(&root, *files);
            root
        })
        .collect();
    shelve_roots(&roots)
}

/// Scans `roots` and shelves what the scan found, with the scanned videos.
fn shelve_roots(roots: &[PathBuf]) -> (Shows, Vec<Video>) {
    let scan = library::scan_roots(roots);
    assert!(scan.errors.is_empty(), "scan errors: {:?}", scan.errors);
    (shows::shelve(roots, &scan.videos), scan.videos)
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

fn films_of_shelf(shows: &Shows, shelf: usize) -> &[Film] {
    match &shows.shelves[shelf].kind {
        ShelfKind::Films(films) => films,
        ShelfKind::Series => panic!("shelf {shelf} is a series shelf"),
    }
}

fn film_titles(shows: &Shows, shelf: usize) -> Vec<(&str, Option<u16>)> {
    films_of_shelf(shows, shelf)
        .iter()
        .map(|film| (film.title.as_str(), film.year))
        .collect()
}

fn film_file_names<'a>(shows: &Shows, videos: &'a [Video], shelf: usize) -> Vec<&'a str> {
    films_of_shelf(shows, shelf)
        .iter()
        .map(|film| videos[film.video].name.as_str())
        .collect()
}

const ANIME: RootLayout = ("Anime", &["Bleach/Season 1/Bleach - 01.mkv"]);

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

#[test]
fn kind_loose_videos_make_a_films_shelf() {
    let (shows, videos) =
        shelves_and_videos_of(&[("Films", &["Akira (1988).mkv", "Totoro.mkv"]), ANIME]);

    assert_eq!(
        film_titles(&shows, 0),
        [("Akira", Some(1988)), ("Totoro", None)]
    );
    assert_eq!(
        film_file_names(&shows, &videos, 0),
        ["Akira (1988).mkv", "Totoro.mkv"]
    );
    assert_eq!(shows.shelves[1].kind, ShelfKind::Series);
}

#[test]
fn kind_folders_of_one_video_each_make_a_films_shelf() {
    let (shows, videos) = shelves_and_videos_of(&[
        (
            "Films",
            &[
                "Akira.1988.1080p.BluRay/akira-movie.mkv",
                "Totoro (1988)/Totoro.mkv",
            ],
        ),
        ANIME,
    ]);

    assert_eq!(
        film_titles(&shows, 0),
        [("Akira", Some(1988)), ("Totoro", Some(1988))]
    );
    assert_eq!(
        film_file_names(&shows, &videos, 0),
        ["akira-movie.mkv", "Totoro.mkv"]
    );
    assert_eq!(shows.shelves[1].kind, ShelfKind::Series);
}

#[test]
fn kind_a_film_folder_with_two_extras_is_one_film_without_them() {
    let (shows, videos) = shelves_and_videos_of(&[
        (
            "Films",
            &[
                "Akira (1988)/Akira.mkv",
                "Akira (1988)/Extras/Making of.mkv",
                "Akira (1988)/Extras/Trailer.mkv",
            ],
        ),
        ANIME,
    ]);

    assert_eq!(film_titles(&shows, 0), [("Akira", Some(1988))]);
    assert_eq!(film_file_names(&shows, &videos, 0), ["Akira.mkv"]);
}

#[test]
fn kind_a_film_folder_whose_extras_sort_first_keeps_its_direct_video() {
    let (shows, videos) = shelves_and_videos_of(&[
        (
            "Films",
            &[
                "Totoro (1988)/Extras/Trailer.mkv",
                "Totoro (1988)/Totoro.mkv",
            ],
        ),
        ANIME,
    ]);

    assert_eq!(film_file_names(&shows, &videos, 0), ["Totoro.mkv"]);
}

#[test]
fn kind_a_shelf_of_one_folder_holding_one_video_is_a_films_shelf() {
    let shows = shelves_of(&[("Films", &["Akira/Akira.mkv"]), ANIME]);

    assert_eq!(film_titles(&shows, 0), [("Akira", None)]);
}

#[test]
fn kind_a_series_folder_with_a_loose_video_beside_season_folders_is_a_series_shelf() {
    let shows = shelves_of(&[
        (
            "TV Shows",
            &["Show/Intro.mkv", "Show/Season 1/Show - 01.mkv"],
        ),
        ANIME,
    ]);

    assert_eq!(shows.shelves[0].kind, ShelfKind::Series);
}

#[test]
fn kind_a_film_split_into_two_files_makes_a_series_shelf() {
    let shows = shelves_of(&[("Films", &["Akira/CD1.mkv", "Akira/CD2.mkv"]), ANIME]);

    assert_eq!(shows.shelves[0].kind, ShelfKind::Series);
}

#[test]
fn kind_one_series_among_films_makes_a_series_shelf() {
    let shows = shelves_of(&[
        (
            "Mixed",
            &["Akira.mkv", "Bleach/Season 1/Bleach - 01.mkv", "Totoro.mkv"],
        ),
        ANIME,
    ]);

    assert_eq!(shows.shelves[0].kind, ShelfKind::Series);
}

fn episode_file_names<'a>(series: &Series, videos: &'a [Video]) -> Vec<&'a str> {
    series
        .seasons
        .iter()
        .flat_map(|season| &season.episodes)
        .map(|episode| videos[episode.video].name.as_str())
        .collect()
}

#[test]
fn movies_folder_among_series_is_a_series() {
    let (shows, videos) = shelves_and_videos_of(&[(
        "Anime",
        &[
            "Bleach/Season 1/Bleach - 01.mkv",
            "Movies/Akira (1988).mkv",
            "Movies/Totoro.mkv",
        ],
    )]);

    assert_eq!(shelf_names(&shows), ["Anime"]);
    assert_eq!(shows.shelves[0].kind, ShelfKind::Series);
    assert_eq!(series_of_shelf(&shows, 0), ["Bleach", "Movies"]);
    let movies = &shows.series[1];
    assert!(!movies.film);
    assert_eq!(
        episode_file_names(movies, &videos),
        ["Akira (1988).mkv", "Totoro.mkv"]
    );
}

#[test]
fn movies_root_of_loose_videos_is_a_films_shelf() {
    let shows = shelves_of(&[("Movies", &["Akira (1988).mkv", "Totoro.mkv"]), ANIME]);

    assert_eq!(shelf_names(&shows), ["Movies", "Anime"]);
    assert_eq!(
        film_titles(&shows, 0),
        [("Akira", Some(1988)), ("Totoro", None)]
    );
    assert!(
        shows.series[shows.shelves[0].items.clone()]
            .iter()
            .all(|series| series.film)
    );
    assert_eq!(shows.shelves[1].kind, ShelfKind::Series);
}

fn series_names(shows: &Shows) -> Vec<&str> {
    shows
        .series
        .iter()
        .map(|series| series.name.as_str())
        .collect()
}

#[test]
fn one_root_of_shelf_folders_gives_a_shelf_for_each_in_natural_order() {
    let shows = shelves_of(&[(
        "Videos",
        &[
            "TV Shows/Gantz/Season 1/Gantz - 01.mkv",
            "Anime Movies/Totoro.mkv",
            "Anime Movies/Akira (1988).mkv",
            "Anime/Bleach/Season 1/Bleach - 01.mkv",
        ],
    )]);

    assert_eq!(shelf_names(&shows), ["Anime", "Anime Movies", "TV Shows"]);
    assert_eq!(series_of_shelf(&shows, 0), ["Bleach"]);
    assert_eq!(
        film_titles(&shows, 1),
        [("Akira", Some(1988)), ("Totoro", None)]
    );
    assert_eq!(series_of_shelf(&shows, 2), ["Gantz"]);
    assert_eq!(series_names(&shows), ["Bleach", "Akira", "Totoro", "Gantz"]);
}

#[test]
fn one_root_of_series_folders_is_one_shelf() {
    let shows = shelves_of(&[(
        "Anime",
        &[
            "Bleach/Season 1/Bleach - 01.mkv",
            "Gantz/Season 1/Gantz - 01.mkv",
        ],
    )]);

    assert_eq!(shelf_names(&shows), ["Anime"]);
    assert_eq!(shows.shelves[0].kind, ShelfKind::Series);
    assert_eq!(series_of_shelf(&shows, 0), ["Bleach", "Gantz"]);
}

#[test]
fn one_root_of_shelf_folders_and_loose_videos_ends_with_a_shelf_of_the_loose_videos() {
    let (shows, videos) = shelves_and_videos_of(&[(
        "Videos",
        &[
            "Totoro.mkv",
            "Anime/Bleach/Season 1/Bleach - 01.mkv",
            "TV Shows/Gantz/Season 1/Gantz - 01.mkv",
            "Akira (1988).mkv",
        ],
    )]);

    assert_eq!(shelf_names(&shows), ["Anime", "TV Shows", "Videos"]);
    assert_eq!(series_of_shelf(&shows, 0), ["Bleach"]);
    assert_eq!(series_of_shelf(&shows, 1), ["Gantz"]);
    assert_eq!(
        film_file_names(&shows, &videos, 2),
        ["Akira (1988).mkv", "Totoro.mkv"]
    );
}

#[test]
fn one_root_with_a_folder_of_numbered_loose_episodes_is_one_shelf() {
    let shows = shelves_of(&[(
        "Videos",
        &[
            "Anime/Bleach/Season 1/Bleach - 01.mkv",
            "Anime Movies/Show - 01.mkv",
            "Anime Movies/Show - 02.mkv",
        ],
    )]);

    assert_eq!(shelf_names(&shows), ["Videos"]);
    assert_eq!(shows.shelves[0].kind, ShelfKind::Series);
    assert_eq!(series_of_shelf(&shows, 0), ["Anime", "Anime Movies"]);
}

#[test]
fn one_root_with_a_season_folder_directly_inside_a_folder_is_one_shelf() {
    let shows = shelves_of(&[(
        "Videos",
        &[
            "Anime/Season 1/Bleach - 01.mkv",
            "Anime/Season 1/Bleach - 02.mkv",
            "TV Shows/Gantz/Season 1/Gantz - 01.mkv",
        ],
    )]);

    assert_eq!(shelf_names(&shows), ["Videos"]);
    assert_eq!(shows.shelves[0].kind, ShelfKind::Series);
    assert_eq!(series_of_shelf(&shows, 0), ["Anime", "TV Shows"]);
}

#[test]
fn one_root_of_part_folders_reads_each_series_as_a_shelf_of_its_seasons() {
    let shows = shelves_of(&[(
        "Anime",
        &[
            "Bleach/Part 1/Bleach - 01.mkv",
            "Bleach/Part 1/Bleach - 02.mkv",
            "Bleach/Part 2/Bleach - 03.mkv",
            "Bleach/Part 2/Bleach - 04.mkv",
            "Gantz/Part 1/Gantz - 01.mkv",
            "Gantz/Part 1/Gantz - 02.mkv",
        ],
    )]);

    assert_eq!(shelf_names(&shows), ["Bleach", "Gantz"]);
    assert_eq!(series_of_shelf(&shows, 0), ["Part 1", "Part 2"]);
    assert_eq!(series_of_shelf(&shows, 1), ["Part 1"]);
}

#[test]
fn one_root_with_a_numbered_loose_film_in_a_folder_gives_a_films_shelf() {
    let shows = shelves_of(&[(
        "Videos",
        &[
            "Anime/Bleach/Season 1/Bleach - 01.mkv",
            "Anime Movies/Evangelion - 3.33.mkv",
        ],
    )]);

    assert_eq!(shelf_names(&shows), ["Anime", "Anime Movies"]);
    assert_eq!(film_titles(&shows, 1), [("Evangelion - 3.33", None)]);
}

#[test]
fn one_root_of_series_folders_with_unnumbered_loose_episodes_is_one_series_shelf() {
    let shows = shelves_of(&[(
        "Anime",
        &[
            "Show/Show 1x01.mkv",
            "Show/Show 1x02.mkv",
            "Other/Other 1x01.mkv",
            "Other/Other 1x02.mkv",
        ],
    )]);

    assert_eq!(shelf_names(&shows), ["Anime"]);
    assert_eq!(shows.shelves[0].kind, ShelfKind::Series);
    assert_eq!(series_of_shelf(&shows, 0), ["Other", "Show"]);
}

#[test]
fn one_root_of_film_folders_is_one_films_shelf() {
    let shows = shelves_of(&[(
        "Films",
        &["Akira (1988)/Akira.mkv", "Totoro (1988)/Totoro.mkv"],
    )]);

    assert_eq!(shelf_names(&shows), ["Films"]);
    assert_eq!(
        film_titles(&shows, 0),
        [("Akira", Some(1988)), ("Totoro", Some(1988))]
    );
}

#[test]
fn one_root_of_loose_videos_is_one_films_shelf_named_after_the_root() {
    let shows = shelves_of(&[("Films", &["Akira (1988).mkv", "Totoro.mkv"])]);

    assert_eq!(shelf_names(&shows), ["Films"]);
    assert_eq!(
        film_titles(&shows, 0),
        [("Akira", Some(1988)), ("Totoro", None)]
    );
    let film_flags: Vec<bool> = shows.series.iter().map(|series| series.film).collect();
    assert_eq!(film_flags, [true, true]);
}

/// Generates the test library in a folder of its own, scans it and shelves what the scan found.
fn shelves_of_the_test_library() -> Shows {
    let parent = TempDir::new().unwrap();
    let root = parent.path().join("Videos");
    xtask::library::generate(&root).unwrap();
    shelve_roots(&[root]).0
}

fn shelf_kinds(shows: &Shows) -> Vec<&'static str> {
    shows
        .shelves
        .iter()
        .map(|shelf| match shelf.kind {
            ShelfKind::Series => "series",
            ShelfKind::Films(_) => "films",
        })
        .collect()
}

#[test]
fn test_library_layout_is_the_shelves_anime_films_and_tv_shows() {
    let shows = shelves_of_the_test_library();

    assert_eq!(shelf_names(&shows), ["Anime", "Films", "TV Shows"]);
    assert_eq!(shelf_kinds(&shows), ["series", "films", "series"]);
}

#[test]
fn test_library_anime_shelf_holds_22_series_from_86_to_frieren() {
    let shows = shelves_of_the_test_library();

    let anime = series_of_shelf(&shows, 0);

    assert_eq!(anime.len(), 22, "{anime:?}");
    assert_eq!(anime.first(), Some(&"86 Eighty-Six"));
    assert_eq!(anime.get(14), Some(&"One Piece"));
    assert_eq!(anime.last(), Some(&"葬送のフリーレン"));
}

#[test]
fn test_library_films_shelf_holds_7_films_named_from_files_and_folders() {
    let shows = shelves_of_the_test_library();

    assert_eq!(
        film_titles(&shows, 1),
        [
            ("Akira", Some(1988)),
            ("Amélie", Some(2001)),
            ("My Neighbor Totoro", Some(1988)),
            ("Paprika", Some(2006)),
            ("Perfect Blue", Some(1997)),
            ("Spirited Away", Some(2001)),
            ("Tokyo Godfathers", Some(2003)),
        ]
    );
}

#[test]
fn test_library_tv_shows_shelf_holds_2_series() {
    let shows = shelves_of_the_test_library();

    assert_eq!(series_of_shelf(&shows, 2).len(), 2);
    assert!(series_of_shelf(&shows, 2).contains(&"Severance"));
}

/// Generates the demo library, as `cargo xtask demo-library` lays it out, in a folder of its own
/// and shelves what a scan of it finds.
fn shelves_and_videos_of_the_demo_library() -> (Shows, Vec<Video>) {
    let parent = TempDir::new().unwrap();
    let root = parent.path().join("shuriken-demo");
    let listed: Vec<_> = xtask::library::entries()
        .unwrap()
        .into_iter()
        .map(|entry| entry.path)
        .collect();
    touch_files(&root, &listed);
    touch_files(&root, DEMO_SERIES.map(|episode| episode.path));
    shelve_roots(&[root])
}

#[test]
fn demo_layout_is_the_shelves_anime_films_and_tv_shows() {
    let (shows, _) = shelves_and_videos_of_the_demo_library();

    assert_eq!(shelf_names(&shows), ["Anime", "Films", "TV Shows"]);
    assert_eq!(shelf_kinds(&shows), ["series", "films", "series"]);
}

#[test]
fn demo_series_is_gantz_of_the_anime_shelf_with_its_three_episodes() {
    let (shows, videos) = shelves_and_videos_of_the_demo_library();

    let anime = series_of_shelf(&shows, 0);
    assert_eq!(anime.len(), 23, "{anime:?}");
    assert!(anime.contains(&"Gantz"), "{anime:?}");
    let gantz = shows.series[shows.shelves[0].items.clone()]
        .iter()
        .find(|series| series.name == "Gantz")
        .unwrap();
    assert!(!gantz.film);
    assert_eq!(
        episode_file_names(gantz, &videos),
        [
            "Gantz - S01E01.mkv",
            "Gantz - S01E02.mkv",
            "Gantz - S01E03.mkv"
        ]
    );
    assert!(
        !series_of_shelf(&shows, 2).contains(&"Gantz"),
        "Gantz is no series of TV Shows"
    );
}
