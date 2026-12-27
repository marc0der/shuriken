use std::io;
use std::iter;
use std::path::PathBuf;

use super::*;
use crate::app::Action;
use crate::app::browse::{Layout, Zone};
use crate::library::{FolderError, Video};
use crate::progress::{Entry, Store};
use crate::shows::{LOOSE_SEASON, ReportLine, Series, Shelf, ShelfKind};

fn roots_of(folders: &[&str]) -> Roots {
    Roots {
        folders: folders.iter().map(PathBuf::from).collect(),
        unreadable: Vec::new(),
    }
}

fn three_roots() -> Roots {
    roots_of(&["/sd/Anime", "/sd/Films", "/sd/TV"])
}

fn missing(path: &str) -> FolderError {
    FolderError::Unreadable {
        path: PathBuf::from(path),
        source: io::Error::from(io::ErrorKind::NotFound),
    }
}

fn episode_of_the_first_root() -> Video {
    Video::new(
        Path::new("/sd/Anime"),
        PathBuf::from("/sd/Anime/Show/Season 1/Show - 01.mkv"),
        0,
    )
}

const MEGABYTES_AND_A_HALF: u64 = 1_572_864;

/// An app over one root, `/sd/Films`, scanned with a video of each of `files`, which name a
/// path below the root.
fn films_app(files: &[(&str, u64)]) -> App {
    let root = Path::new("/sd/Films");
    let mut app = App::with_roots(&roots_of(&["/sd/Films"]), None);
    app.finish_scan(
        files
            .iter()
            .map(|&(path, size)| Video::new(root, root.join(path), size))
            .collect(),
    );
    app
}

fn row(app: &App) -> &[Series] {
    &app.shows().unwrap().series
}

#[test]
fn several_roots_give_their_count_as_the_header_folder() {
    let app = App::with_roots(&three_roots(), Some(Path::new("/sd")));

    assert_eq!(app.header_folder(), "3 folders");
}

#[test]
fn one_root_of_with_roots_keeps_its_folder_in_the_header() {
    let app = App::with_roots(&roots_of(&["/home/me/Videos"]), Some(Path::new("/home/me")));

    assert_eq!(app.header_folder(), "~/Videos");
}

#[test]
fn several_roots_name_their_count_in_both_messages() {
    let mut app = App::with_roots(&three_roots(), None);

    assert_eq!(app.message().as_deref(), Some("Scanning 3 folders…"));

    app.finish_scan(Vec::new());

    assert_eq!(
        app.message().as_deref(),
        Some("No videos were found in 3 folders")
    );
}

#[test]
fn several_roots_are_one_shelf_each_in_command_line_order() {
    let mut app = App::with_roots(&three_roots(), None);

    app.finish_scan(vec![episode_of_the_first_root()]);

    let shelves = &app.shows().unwrap().shelves;
    let names: Vec<&str> = shelves.iter().map(|shelf| shelf.name.as_str()).collect();
    assert_eq!(names, ["Anime", "Films", "TV"]);
    assert!(
        shelves
            .iter()
            .all(|shelf| matches!(shelf.kind, ShelfKind::Series))
    );
    assert_eq!(shelves[0].items, 0..1);
}

#[test]
fn several_roots_show_the_first_unreadable_one_as_the_banner_until_a_playback_starts() {
    let roots = Roots {
        unreadable: vec![missing("/sd/Films"), missing("/sd/TV")],
        ..three_roots()
    };
    let mut app = App::with_roots(&roots, None);
    let reason = io::Error::from(io::ErrorKind::NotFound);
    let banner = format!("/sd/Films: {reason}");
    assert_eq!(app.error(), Some(banner.as_str()));

    app.finish_scan(vec![episode_of_the_first_root()]);
    assert_eq!(app.error(), Some(banner.as_str()));

    let _ = app.handle(Action::Confirm);
    let _ = app.handle(Action::Confirm);

    assert!(app.playing().is_some());
    assert_eq!(app.error(), None);
}

#[test]
fn several_roots_that_are_all_readable_show_no_banner() {
    let app = App::with_roots(&three_roots(), None);

    assert_eq!(app.error(), None);
}

#[test]
fn film_series_with_a_year_is_named_after_the_title_and_shows_the_year_as_its_meta() {
    let app = films_app(&[(
        "Castle in the Sky (1986) RM (1080p BluRay x265 Garshasp).mkv",
        MEGABYTES_AND_A_HALF,
    )]);

    let [series] = row(&app) else {
        panic!("one film gives one series");
    };

    assert_eq!(series.name, "Castle in the Sky");
    // The hash of the title; the source name hashes to 1.
    assert_eq!(series.tint, 2);
    assert_eq!(
        (series.meta.as_str(), series.short_meta.as_str()),
        ("1986", "1986")
    );
}

#[test]
fn film_series_hold_one_episode_of_the_films_title_in_the_episodes_season() {
    let app = films_app(&[("Akira (1988).mkv", MEGABYTES_AND_A_HALF)]);

    let [series] = row(&app) else {
        panic!("one film gives one series");
    };
    let [season] = series.seasons.as_slice() else {
        panic!("a film series has one season");
    };
    let [episode] = season.episodes.as_slice() else {
        panic!("a film series has one episode");
    };

    assert_eq!(season.name, LOOSE_SEASON);
    assert_eq!(episode.title, "Akira");
    assert_eq!((episode.overline.as_deref(), episode.number), (None, None));
    assert_eq!(episode.meta, "1.5 MB");
    assert_eq!(episode.video, 0);
}

#[test]
fn film_series_without_a_year_show_the_file_size_as_both_metas() {
    let app = films_app(&[("Koe no Katachi - A Silent Voice.mkv", MEGABYTES_AND_A_HALF)]);

    let [series] = row(&app) else {
        panic!("one film gives one series");
    };

    assert_eq!(series.name, "Koe no Katachi - A Silent Voice");
    assert_eq!(
        (series.meta.as_str(), series.short_meta.as_str()),
        ("1.5 MB", "1.5 MB")
    );
}

#[test]
fn film_series_of_a_numbered_name_give_an_episode_with_no_overline_or_number() {
    let app = films_app(&[("Rambo - 2.mkv", MEGABYTES_AND_A_HALF)]);

    let episode = &row(&app)[0].seasons[0].episodes[0];

    assert_eq!(episode.title, "Rambo - 2");
    assert_eq!((episode.overline.as_deref(), episode.number), (None, None));
}

#[test]
fn film_series_leave_out_the_extras_of_a_film_folder() {
    let app = films_app(&[
        ("Akira (1988)/Akira (1988).mkv", MEGABYTES_AND_A_HALF),
        ("Akira (1988)/Extras/Trailer.mkv", MEGABYTES_AND_A_HALF),
    ]);

    let shows = app.shows().unwrap();

    assert_eq!(shows.series.len(), 1);
    assert!(shows.locate(0).is_some(), "the film itself");
    assert_eq!(shows.locate(1), None, "its extra");
}

#[test]
fn film_series_of_one_title_put_the_film_without_a_year_first_then_the_earlier_year() {
    let app = films_app(&[
        ("Dune (2021).mkv", MEGABYTES_AND_A_HALF),
        ("Dune.mkv", MEGABYTES_AND_A_HALF),
        ("Dune (1984).mkv", MEGABYTES_AND_A_HALF),
    ]);

    let names: Vec<&str> = row(&app)
        .iter()
        .map(|series| series.name.as_str())
        .collect();
    let metas: Vec<&str> = row(&app)
        .iter()
        .map(|series| series.meta.as_str())
        .collect();

    assert_eq!(names, ["Dune", "Dune", "Dune"]);
    assert_eq!(metas, ["1.5 MB", "1984", "2021"]);
}

/// An app over `roots` and the home folder `home`, scanned with a video at each of `files`,
/// which name a root and a path below it.
fn scanned_with(roots: &Roots, home: Option<&Path>, files: &[(&str, &str)]) -> App {
    let mut app = App::with_roots(roots, home);
    app.finish_scan(
        files
            .iter()
            .map(|&(root, path)| Video::new(Path::new(root), Path::new(root).join(path), 0))
            .collect(),
    );
    app
}

/// An app over `roots`, scanned with a video at each of `files`, which name a root and a path
/// below it.
fn scanned_app(roots: &[&str], files: &[(&str, &str)]) -> App {
    scanned_with(&roots_of(roots), None, files)
}

/// The header's count after a scan of `/sd/Anime` and `/sd/Films`, with a video at each of
/// `anime` and `films`, which name paths below their roots.
fn header_count_after_scanning(anime: &[&str], films: &[&str]) -> Option<String> {
    let files: Vec<(&str, &str)> = anime
        .iter()
        .map(|&path| ("/sd/Anime", path))
        .chain(films.iter().map(|&path| ("/sd/Films", path)))
        .collect();
    scanned_app(&["/sd/Anime", "/sd/Films"], &files).header_count()
}

const TWO_SERIES: [&str; 2] = [
    "Bleach/Season 1/Bleach - 01.mkv",
    "Naruto/Season 1/Naruto - 01.mkv",
];

#[test]
fn header_count_of_series_only_names_the_series() {
    let count = header_count_after_scanning(&TWO_SERIES, &[]);

    assert_eq!(count.as_deref(), Some(" · 2 series"));
}

#[test]
fn header_count_of_films_only_names_the_films_and_leaves_out_the_series() {
    let count = header_count_after_scanning(&[], &["Akira (1988).mkv", "Totoro.mkv", "Ponyo.mkv"]);

    assert_eq!(count.as_deref(), Some(" · 3 films"));
}

#[test]
fn header_count_of_series_and_films_names_both() {
    let count = header_count_after_scanning(&TWO_SERIES[..1], &["Akira (1988).mkv", "Totoro.mkv"]);

    assert_eq!(count.as_deref(), Some(" · 1 series · 2 films"));
}

#[test]
fn header_count_of_one_film_is_singular() {
    let count = header_count_after_scanning(&[], &["Akira (1988).mkv"]);

    assert_eq!(count.as_deref(), Some(" · 1 film"));
}

#[test]
fn header_count_of_an_empty_scan_names_no_series() {
    let mut app = App::with_roots(&three_roots(), None);
    assert_eq!(app.header_count(), None);

    app.finish_scan(Vec::new());

    assert_eq!(app.header_count().as_deref(), Some(" · 0 series"));
}

/// Two roots, `/sd/Anime` with the series Bleach and `/sd/TV` with the series Severance of two
/// seasons, scanned, with the focus on Bleach's tile.
fn anime_and_tv() -> App {
    scanned_app(
        &["/sd/Anime", "/sd/TV"],
        &[
            ("/sd/Anime", "Bleach/Season 1/Bleach - 01.mkv"),
            ("/sd/TV", "Severance/Season 1/Severance - S01E01.mkv"),
            ("/sd/TV", "Severance/Season 2/Severance - S02E01.mkv"),
        ],
    )
}

/// `anime_and_tv` with Severance's series page open and its grid focused, then `actions` pressed.
fn severance_page(actions: &[Action]) -> App {
    let mut app = anime_and_tv();
    for action in [Action::Down, Action::Confirm].iter().chain(actions) {
        let _ = app.handle(*action);
    }
    app
}

#[test]
fn an_open_series_page_names_its_shelf_in_the_header_and_leaves_out_the_counts() {
    for (actions, zone) in [(&[][..], Zone::Grid), (&[Action::Up][..], Zone::Seasons)] {
        let app = severance_page(actions);

        assert_eq!(app.zone(), Some(zone));
        assert_eq!(app.header_folder(), "TV", "{zone:?}");
        assert_eq!(app.header_count(), None, "{zone:?}");
    }
}

#[test]
fn the_header_names_the_roots_and_their_counts_on_the_series_row() {
    let app = anime_and_tv();

    assert_eq!(app.zone(), Some(Zone::Series));
    assert_eq!(app.header_folder(), "2 folders");
    assert_eq!(app.header_count().as_deref(), Some(" · 2 series"));
}

#[test]
fn leaving_a_series_page_brings_back_the_roots_and_their_counts_in_the_header() {
    let mut app = severance_page(&[]);

    let _ = app.handle(Action::Back);

    assert_eq!(app.zone(), Some(Zone::Series));
    assert_eq!(app.header_folder(), "2 folders");
    assert_eq!(app.header_count().as_deref(), Some(" · 2 series"));
}

#[test]
fn a_series_page_of_a_lone_root_names_its_shelf_not_the_folder_path() {
    let mut app = scanned_app(
        &["/sd/Anime"],
        &[("/sd/Anime", "Bleach/Season 1/Bleach - 01.mkv")],
    );
    assert_eq!(app.header_folder(), "/sd/Anime");

    let _ = app.handle(Action::Confirm);

    assert_eq!(app.header_folder(), "Anime");
}

fn report_line(label: &'static str, fields: &[(&'static str, &str)]) -> ReportLine {
    ReportLine {
        label,
        fields: fields
            .iter()
            .map(|&(key, value)| (key, value.to_owned()))
            .collect(),
        quoted: &[],
    }
}

/// The report lines of an app over `roots`, scanned with a video at each of `files`.
fn library_lines_after_scanning(roots: &[&str], files: &[(&str, &str)]) -> Vec<ReportLine> {
    scanned_app(roots, files).library_lines()
}

#[test]
fn library_lines_of_three_roots_name_a_films_shelf_and_an_empty_shelf() {
    let lines = library_lines_after_scanning(
        &["/sd/Anime", "/sd/Anime Films", "/sd/TV"],
        &[
            ("/sd/Anime", "Bleach/Season 1/Bleach - 01.mkv"),
            ("/sd/Anime Films", "Akira (1988).mkv"),
            ("/sd/Anime Films", "Totoro.mkv"),
        ],
    );

    assert_eq!(
        lines,
        [
            report_line(
                "library",
                &[
                    ("roots", "3"),
                    ("shelves", "3"),
                    ("series", "1"),
                    ("films", "2")
                ]
            ),
            report_line(
                "shelf",
                &[("name", "Anime"), ("kind", "series"), ("items", "1")]
            ),
            report_line(
                "shelf",
                &[("name", "Anime Films"), ("kind", "films"), ("items", "2")]
            ),
            report_line(
                "shelf",
                &[("name", "TV"), ("kind", "series"), ("items", "0")]
            ),
        ]
    );
}

#[test]
fn library_lines_of_one_root_of_shelves_count_the_root_once_and_each_shelf() {
    let lines = library_lines_after_scanning(
        &["/sd"],
        &[
            ("/sd", "Anime/Bleach/Season 1/Bleach - 01.mkv"),
            ("/sd", "Films/Akira (1988).mkv"),
        ],
    );

    assert_eq!(
        lines[0],
        report_line(
            "library",
            &[
                ("roots", "1"),
                ("shelves", "2"),
                ("series", "1"),
                ("films", "1")
            ]
        )
    );
    assert_eq!(lines.len(), 3);
}

#[test]
fn library_lines_are_none_before_a_scan_finishes() {
    let app = App::with_roots(&three_roots(), None);

    assert_eq!(app.library_lines(), []);
}

#[test]
fn library_lines_after_an_empty_scan_name_each_root_as_an_empty_series_shelf() {
    let lines = library_lines_after_scanning(&["/sd/Anime", "/sd/Films"], &[]);

    let empty_shelf = |name| {
        report_line(
            "shelf",
            &[("name", name), ("kind", "series"), ("items", "0")],
        )
    };
    assert_eq!(
        lines,
        [
            report_line(
                "library",
                &[
                    ("roots", "2"),
                    ("shelves", "2"),
                    ("series", "0"),
                    ("films", "0")
                ]
            ),
            empty_shelf("Anime"),
            empty_shelf("Films"),
        ]
    );
}

/// Three roots, the second without a video: two series of `/sd/Anime`, then two films of
/// `/sd/Films`, which `Shows::series` holds in that order.
fn three_shelves() -> App {
    scanned_app(
        &["/sd/Anime", "/sd/Empty", "/sd/Films"],
        &[
            ("/sd/Anime", "Bleach/Season 1/Bleach - 01.mkv"),
            ("/sd/Anime", "Naruto/Season 1/Naruto - 01.mkv"),
            ("/sd/Films", "Akira (1988).mkv"),
            ("/sd/Films", "Totoro.mkv"),
        ],
    )
}

/// `three_shelves`, playing the one video of the tile that `downs` presses of Down and then
/// `rights` of Right reach: A on a series tile opens its page and a second A plays its card, and
/// A on a film tile plays the film.
fn playing_tile_of_three_shelves(downs: usize, rights: usize) -> App {
    let mut app = three_shelves();
    for action in iter::repeat_n(Action::Down, downs).chain(iter::repeat_n(Action::Right, rights)) {
        let _ = app.handle(action);
    }
    let _ = app.handle(Action::Confirm);
    if app.playing().is_none() {
        let _ = app.handle(Action::Confirm);
    }
    app
}

fn shelf_of_series(shows: &Shows, series: usize) -> &Shelf {
    shows
        .shelf_of(series)
        .expect("every series of the row belongs to a shelf")
}

fn video_of_the_only_episode(shows: &Shows, series: usize) -> usize {
    shows.series[series].seasons[0].episodes[0].video
}

#[test]
fn shelves_of_three_roots_are_a_row_each_in_shelf_order_and_the_empty_one_is_passed_over() {
    let mut app = three_shelves();
    app.set_layout(Layout {
        tiles: 4,
        columns: 1,
        rows: 1,
    });
    let names = |app: &App| -> Vec<String> {
        app.focused_row_tiles()
            .into_iter()
            .map(|tile| tile.name)
            .collect()
    };
    let first_row = names(&app);
    let _ = app.handle(Action::Down);
    let second_row = names(&app);

    let shows = app.shows().unwrap();
    let row: Vec<(&str, bool)> = shows
        .series
        .iter()
        .map(|series| (series.name.as_str(), series.film))
        .collect();
    let ranges: Vec<_> = shows
        .shelves
        .iter()
        .map(|shelf| shelf.items.clone())
        .collect();

    assert_eq!(
        row,
        [
            ("Bleach", false),
            ("Naruto", false),
            ("Akira", true),
            ("Totoro", true),
        ]
    );
    assert_eq!(ranges, [0..2, 2..2, 2..4]);
    assert_eq!(first_row, ["Bleach", "Naruto"]);
    assert_eq!(second_row, ["Akira", "Totoro"]);
}

#[test]
fn shelves_of_one_root_key_a_video_by_its_path_through_the_shelf_folder() {
    const EPISODE_KEY: &str = "Anime/Bleach/Season 1/Bleach - 01.mkv";
    const FILM_KEY: &str = "Films/Akira (1988).mkv";
    let mut app = scanned_app(&["/sd"], &[("/sd", EPISODE_KEY), ("/sd", FILM_KEY)]);
    let mut store = Store::default();
    for (key, position) in [(EPISODE_KEY, 11), (FILM_KEY, 22)] {
        *store.entry_mut(key) = Entry {
            position: Some(position),
            ..Entry::default()
        };
    }
    app.set_progress(store);

    let shows = app.shows().unwrap();
    let names: Vec<&str> = shows
        .shelves
        .iter()
        .map(|shelf| shelf.name.as_str())
        .collect();
    let episode = video_of_the_only_episode(shows, 0);
    let film = video_of_the_only_episode(shows, 1);

    assert_eq!(names, ["Anime", "Films"]);
    assert_eq!(
        app.progress_of(episode).and_then(|entry| entry.position),
        Some(11)
    );
    assert_eq!(
        app.progress_of(film).and_then(|entry| entry.position),
        Some(22)
    );
}

#[test]
fn shelves_of_two_roots_share_one_entry_for_the_same_relative_path() {
    let mut app = scanned_app(
        &["/sd/A", "/sd/B"],
        &[
            ("/sd/A", "Show/Season 1/Show - 01.mkv"),
            ("/sd/B", "Show/Season 1/Show - 01.mkv"),
        ],
    );
    let _ = app.handle(Action::Confirm);
    let _ = app.handle(Action::Confirm);
    assert_eq!(
        app.playing().map(|video| video.path.as_path()),
        Some(Path::new("/sd/A/Show/Season 1/Show - 01.mkv"))
    );

    let _ = app.playback_started();
    let _ = app.playback_ended();

    assert!(app.progress_of(1).unwrap().watched, "the video of root B");
    assert_eq!(app.progress_snapshot().len(), 1);
}

#[test]
fn shelves_a_playing_film_is_its_film_series_and_its_video_is_in_its_films_shelf() {
    let app = playing_tile_of_three_shelves(1, 1);

    let at = app.playing_episode().unwrap();
    let shows = app.shows().unwrap();
    let series = &shows.series[at.series];
    let video = series.seasons[at.season].episodes[at.episode].video;
    let shelf = shelf_of_series(shows, at.series);
    let ShelfKind::Films(films) = &shelf.kind else {
        panic!("the shelf of a playing film holds films");
    };

    assert_eq!((series.name.as_str(), series.film), ("Totoro", true));
    assert_eq!(shelf.name, "Films");
    assert_eq!(films[at.series - shelf.items.start].video, video);
    assert_eq!(
        app.playing().map(|video| video.name.as_str()),
        Some("Totoro.mkv")
    );
}

#[test]
fn shelves_a_playing_episode_is_in_a_series_that_is_not_a_film_series() {
    let app = playing_tile_of_three_shelves(0, 0);

    let at = app.playing_episode().unwrap();
    let shows = app.shows().unwrap();
    let series = &shows.series[at.series];

    assert_eq!(
        series.seasons[at.season].episodes.len(),
        1,
        "a series of one video"
    );
    assert_eq!((series.name.as_str(), series.film), ("Bleach", false));
    assert_eq!(shelf_of_series(shows, at.series).kind, ShelfKind::Series);
}

const BLEACH: (&str, &str) = ("/sd/Anime", "Bleach/Season 1/Bleach - 01.mkv");

fn row_messages(app: &App) -> Vec<String> {
    app.home().rows.into_iter().map(|row| row.message).collect()
}

#[test]
fn the_row_of_a_readable_root_without_video_says_so_with_its_folder_as_the_header_writes_it() {
    let roots = roots_of(&[
        "/home/me/Videos/Anime",
        "/home/me/Videos/Cartoons",
        "/mnt/Films",
    ]);
    let app = scanned_with(
        &roots,
        Some(Path::new("/home/me")),
        &[("/home/me/Videos/Anime", "Bleach/Season 1/Bleach - 01.mkv")],
    );

    assert_eq!(
        row_messages(&app),
        [
            "",
            "No videos were found in ~/Videos/Cartoons",
            "No videos were found in /mnt/Films"
        ]
    );
}

#[test]
fn the_row_of_an_unreadable_root_shows_the_error_of_that_root_and_a_readable_one_does_not() {
    let roots = Roots {
        unreadable: vec![missing("/sd/TV")],
        ..three_roots()
    };
    let app = scanned_with(&roots, None, &[BLEACH]);
    let reason = io::Error::from(io::ErrorKind::NotFound);

    assert_eq!(
        row_messages(&app),
        [
            String::new(),
            "No videos were found in /sd/Films".to_owned(),
            format!("/sd/TV: {reason}"),
        ]
    );
}

#[test]
fn each_unreadable_root_shows_its_own_error_after_the_banner_has_cleared() {
    let roots = Roots {
        unreadable: vec![missing("/sd/Films"), missing("/sd/TV")],
        ..three_roots()
    };
    let mut app = scanned_with(&roots, None, &[BLEACH]);
    let _ = app.handle(Action::Confirm);
    let _ = app.handle(Action::Confirm);
    assert!(app.playing().is_some());
    assert_eq!(app.error(), None);
    let reason = io::Error::from(io::ErrorKind::NotFound);

    assert_eq!(
        row_messages(&app),
        [
            String::new(),
            format!("/sd/Films: {reason}"),
            format!("/sd/TV: {reason}"),
        ]
    );
}

#[test]
fn several_roots_of_which_one_has_items_are_a_row_each_with_tiles_in_the_first_alone() {
    let app = scanned_with(&three_roots(), None, &[BLEACH]);

    let rows = app.home().rows;

    let headings: Vec<&str> = rows.iter().map(|row| row.heading.as_str()).collect();
    assert_eq!(headings, ["Anime", "Films", "TV"]);
    let tiles: Vec<usize> = rows.iter().map(|row| row.tiles.len()).collect();
    assert_eq!(tiles, [1, 0, 0]);
    assert!(rows[0].tiles[0].focused);
}
