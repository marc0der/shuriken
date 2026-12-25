use super::*;

fn video(root: &str, path: &str) -> Video {
    Video::new(Path::new(root), PathBuf::from(path), 0)
}

fn roots(roots: &[&str]) -> Vec<PathBuf> {
    roots.iter().map(PathBuf::from).collect()
}

fn series_names(shows: &Shows) -> Vec<&str> {
    shows
        .series
        .iter()
        .map(|series| series.name.as_str())
        .collect()
}

fn shelf_names(shows: &Shows) -> Vec<&str> {
    shows
        .shelves
        .iter()
        .map(|shelf| shelf.name.as_str())
        .collect()
}

fn episode_videos(shows: &Shows, series: usize) -> Vec<usize> {
    shows.series[series]
        .seasons
        .iter()
        .flat_map(|season| season.episodes.iter().map(|episode| episode.video))
        .collect()
}

#[test]
fn two_roots_give_two_series_shelves_in_argument_order() {
    let videos = [
        video("/b", "/b/Bleach/Season 1/Bleach - 01.mkv"),
        video("/a", "/a/Gantz/Season 1/Gantz - 01.mkv"),
    ];
    let shows = shelve(&roots(&["/b", "/a"]), &videos);
    assert_eq!(shelf_names(&shows), ["b", "a"]);
    assert!(
        shows
            .shelves
            .iter()
            .all(|shelf| shelf.kind == ShelfKind::Series)
    );
    assert_eq!(series_names(&shows), ["Bleach", "Gantz"]);
    assert_eq!(shows.shelves[0].items, 0..1);
    assert_eq!(shows.shelves[1].items, 1..2);
}

#[test]
fn the_shelf_of_a_series_is_the_one_whose_items_hold_its_index() {
    let videos = [
        video("/a", "/a/Zeta/Season 1/Zeta - 01.mkv"),
        video("/b", "/b/Alpha/Season 1/Alpha - 01.mkv"),
        video("/a", "/a/Beta/Season 1/Beta - 01.mkv"),
    ];
    let shows = shelve(&roots(&["/a", "/b"]), &videos);

    let shelf_name = |series| shows.shelf_of(series).map(|shelf| shelf.name.as_str());

    assert_eq!(shelf_name(0), Some("a"));
    assert_eq!(shelf_name(1), Some("a"));
    assert_eq!(shelf_name(2), Some("b"));
    assert_eq!(shelf_name(3), None);
}

#[test]
fn each_roots_series_are_grouped_apart_from_the_others() {
    let videos = [
        video("/a", "/a/Zeta/Season 1/Zeta - 01.mkv"),
        video("/b", "/b/Alpha/Season 1/Alpha - 01.mkv"),
        video("/a", "/a/Beta/Season 1/Beta - 01.mkv"),
    ];
    let shows = shelve(&roots(&["/a", "/b"]), &videos);
    assert_eq!(shows.shelves[0].kind, ShelfKind::Series);
    assert_eq!(shows.shelves[1].kind, ShelfKind::Series);
    assert_eq!(series_names(&shows), ["Beta", "Zeta", "Alpha"]);
    assert_eq!(shows.shelves[0].items, 0..2);
    assert_eq!(shows.shelves[1].items, 2..3);
}

#[test]
fn an_episode_keeps_the_index_of_its_video_in_the_whole_list() {
    let videos = [
        video("/a", "/a/Show/Show - 02.mkv"),
        video("/b", "/b/Other/Other - 01.mkv"),
        video("/a", "/a/Show/Show - 01.mkv"),
    ];
    let shows = shelve(&roots(&["/a", "/b"]), &videos);
    assert_eq!(episode_videos(&shows, 0), [2, 0]);
    assert_eq!(episode_videos(&shows, 1), [1]);
}

#[test]
fn a_root_without_a_video_is_an_empty_series_shelf_in_its_place() {
    let videos = [
        video("/a", "/a/First/First - 01.mkv"),
        video("/c", "/c/Third/Third - 01.mkv"),
    ];
    let shows = shelve(&roots(&["/a", "/b", "/c"]), &videos);
    assert_eq!(shelf_names(&shows), ["a", "b", "c"]);
    assert_eq!(shows.shelves[1].items, 1..1);
    assert_eq!(shows.shelves[1].kind, ShelfKind::Series);
    assert_eq!(shows.shelves[2].items, 1..2);
}

#[test]
fn a_video_belongs_to_the_longest_root_its_path_starts_with() {
    let videos = [video("/media/anime", "/media/anime/Bleach/Bleach - 01.mkv")];
    let shows = shelve(&roots(&["/media", "/media/anime"]), &videos);
    assert_eq!(shows.shelves[0].items, 0..0);
    assert_eq!(shows.shelves[1].items, 0..1);
    assert_eq!(series_names(&shows), ["Bleach"]);
    let reversed = shelve(&roots(&["/media/anime", "/media"]), &videos);
    assert_eq!(reversed.shelves[0].items, 0..1);
}

#[test]
fn a_video_whose_path_is_a_root_belongs_to_the_root_above_it() {
    let videos = [video("/v", "/v/Movie.mkv")];
    let shows = shelve(&roots(&["/v/Movie.mkv", "/v"]), &videos);
    assert_eq!(shows.shelves[0].items, 0..0);
    assert!(matches!(shows.shelves[1].kind, ShelfKind::Films(_)));
}

#[test]
fn a_video_outside_every_root_belongs_to_the_first_root() {
    let videos = [video("/b", "/elsewhere/Show/Show - 01.mkv")];
    let shows = shelve(&roots(&["/b", "/a"]), &videos);
    assert_eq!(shows.shelves[0].items, 0..1);
    assert_eq!(shows.shelves[1].items, 1..1);
}

#[test]
fn a_shelf_of_a_root_with_no_name_takes_the_path_as_given() {
    let videos = [video("/", "/Show/Show - 01.mkv")];
    let shows = shelve(&roots(&["/"]), &videos);
    assert_eq!(shelf_names(&shows), ["/"]);
    assert_eq!(series_names(&shows), ["Show"]);
}

#[test]
fn two_roots_of_one_name_give_two_shelves_of_that_name() {
    let shows = shelve(&roots(&["/sd/Anime", "/ssd/Anime"]), &[]);
    assert_eq!(shelf_names(&shows), ["Anime", "Anime"]);
}

#[test]
fn no_roots_give_no_shelves_and_no_series() {
    let videos = [video("/a", "/a/Show/Show - 01.mkv")];
    assert_eq!(shelve(&[], &videos), Shows::default());
}
fn items(root: &str, paths: &[&str]) -> Vec<Item> {
    let videos: Vec<Video> = paths.iter().map(|path| video(root, path)).collect();
    let members: Vec<usize> = (0..videos.len()).collect();
    items_of(&videos, &members, Path::new(root))
}

fn only_item(root: &str, paths: &[&str]) -> Item {
    let mut found = items(root, paths);
    assert_eq!(found.len(), 1);
    found.remove(0)
}

#[test]
fn a_loose_video_is_an_item_named_without_its_extension() {
    let item = only_item("/r", &["/r/Akira (1988).mkv"]);
    let Item::Loose { name, video } = item else {
        panic!("{item:?} is no loose video");
    };
    assert_eq!(name, "Akira (1988)");
    assert_eq!(video, 0);
}

#[test]
fn a_folder_is_an_item_named_after_it_with_its_direct_videos() {
    let item = only_item(
        "/r",
        &[
            "/r/Akira/Akira.mkv",
            "/r/Akira/Extras/Trailer.mkv",
            "/r/Akira/Akira CD2.mkv",
        ],
    );
    let Item::Folder {
        name,
        direct,
        has_season,
        ..
    } = item
    else {
        panic!("{item:?} is no folder");
    };
    assert_eq!(name, "Akira");
    assert_eq!(direct, [0, 2]);
    assert!(!has_season);
}

#[test]
fn a_season_named_folder_that_holds_a_video_gives_the_item_a_season() {
    let item = only_item("/r", &["/r/Show/Season 1/Show - 01.mkv"]);
    let Item::Folder {
        direct, has_season, ..
    } = item
    else {
        panic!("{item:?} is no folder");
    };
    assert!(has_season);
    assert!(direct.is_empty());
}

#[test]
fn a_season_named_folder_below_another_folder_gives_no_season() {
    let item = only_item("/r", &["/r/Film/Extras/Season 1/Making of.mkv"]);
    let Item::Folder { has_season, .. } = item else {
        panic!("{item:?} is no folder");
    };
    assert!(!has_season);
}

#[test]
fn a_season_folder_before_another_folder_still_gives_the_item_a_season() {
    let item = only_item("/r", &["/r/Show/Season 1/a.mkv", "/r/Show/Trailers/b.mkv"]);
    let Item::Folder { has_season, .. } = item else {
        panic!("{item:?} is no folder");
    };
    assert!(has_season);
}

#[test]
fn items_come_in_the_order_of_their_first_video_one_for_each_name() {
    let found = items("/r", &["/r/B/b.mkv", "/r/a.mkv", "/r/B/c.mkv"]);
    let [
        Item::Folder {
            name: folder_name,
            direct,
            ..
        },
        Item::Loose {
            name: loose_name,
            video,
        },
    ] = found.as_slice()
    else {
        panic!("{found:?} is not a folder and a loose video");
    };
    assert_eq!((folder_name.as_str(), loose_name.as_str()), ("B", "a"));
    assert_eq!(direct, &[0, 2]);
    assert_eq!(*video, 1);
}

#[test]
fn season_names_are_specials_or_a_word_and_up_to_four_digits() {
    for name in [
        "Specials",
        "SPECIALS",
        "Season 1",
        "season 01",
        "Season1",
        "Series 2",
        "S1",
        "s 12",
        "S1234",
    ] {
        assert!(is_season_named(name), "{name}");
    }
}

#[test]
fn other_names_are_not_season_names() {
    for name in [
        "Season",
        "S",
        "Season 12345",
        "Season  1",
        "Seasons 1",
        "Season 1 Extras",
        "Specials 1",
        "Extras",
        "S01E01",
        "Part 1",
        "Season \u{0661}",
        "Season \u{ff11}",
    ] {
        assert!(!is_season_named(name), "{name}");
    }
}

#[test]
fn a_loose_video_and_a_folder_of_one_video_are_film_shaped() {
    assert!(is_film_shaped(&only_item("/r", &["/r/Akira.mkv"])));
    assert!(is_film_shaped(&only_item("/r", &["/r/Akira/Akira.mkv"])));
}

#[test]
fn a_film_folder_stays_film_shaped_with_extras_below_it() {
    let paths = ["/r/Akira/Akira.mkv", "/r/Akira/Extras/Trailer.mkv"];
    assert!(is_film_shaped(&only_item("/r", &paths)));
}

#[test]
fn a_folder_of_two_videos_a_season_or_no_direct_video_is_not_film_shaped() {
    let two = ["/r/Film/CD1.mkv", "/r/Film/CD2.mkv"];
    let season = ["/r/Show/Intro.mkv", "/r/Show/Season 1/Show - 01.mkv"];
    let extras_only = ["/r/Film/Extras/Trailer.mkv"];
    for paths in [&two[..], &season[..], &extras_only[..]] {
        assert!(!is_film_shaped(&only_item("/r", paths)), "{paths:?}");
    }
}

#[test]
fn no_item_gives_no_films() {
    assert!(films_of(&[]).is_none());
}

fn sized_video(root: &str, path: &str, size: u64) -> Video {
    Video::new(Path::new(root), PathBuf::from(path), size)
}

fn films_shelf(paths: &[&str]) -> Shows {
    let videos: Vec<Video> = paths.iter().map(|path| video("/r", path)).collect();
    let shows = shelve(&roots(&["/r"]), &videos);
    assert!(matches!(shows.shelves[0].kind, ShelfKind::Films(_)));
    shows
}

fn film_videos(shows: &Shows) -> Vec<usize> {
    shows
        .series
        .iter()
        .map(|series| series.seasons[0].episodes[0].video)
        .collect()
}

#[test]
fn loose_films_give_film_series_in_title_order() {
    let shows = films_shelf(&["/r/film 10.mkv", "/r/Zeta.mkv", "/r/Film 2.mkv"]);
    assert_eq!(series_names(&shows), ["Film 2", "film 10", "Zeta"]);
    assert_eq!(film_videos(&shows), [2, 0, 1]);
}

#[test]
fn films_of_one_title_sort_by_year_with_the_film_without_one_first() {
    let shows = films_shelf(&["/r/Akira (1988).mkv", "/r/Akira.mp4", "/r/Akira (1987).mkv"]);
    assert_eq!(film_videos(&shows), [1, 2, 0]);
}

#[test]
fn films_of_one_title_and_year_sort_by_path() {
    let shows = films_shelf(&["/r/Akira (1988).mp4", "/r/Akira (1988).mkv"]);
    assert_eq!(film_videos(&shows), [1, 0]);
}

#[test]
fn the_films_of_a_shelf_are_in_the_order_of_its_film_series() {
    let shows = films_shelf(&["/r/b.mkv", "/r/c.mkv", "/r/a.mkv"]);
    let ShelfKind::Films(films) = &shows.shelves[0].kind else {
        unreachable!("films_shelf checks the kind");
    };
    let titles: Vec<&str> = films.iter().map(|film| film.title.as_str()).collect();
    assert_eq!(titles, ["a", "b", "c"]);
    assert_eq!(film_videos(&shows), [2, 0, 1]);
    assert_eq!(shows.shelves[0].items, 0..3);
}

#[test]
fn a_film_series_has_one_episodes_season_of_one_episode_titled_as_the_film() {
    let videos = [sized_video("/r", "/r/Akira 2.1988.mkv", 1536)];
    let shows = shelve(&roots(&["/r"]), &videos);
    let series = &shows.series[0];
    assert!(series.film);
    assert_eq!(series.name, "Akira 2");
    assert_eq!(series.tint, crate::shows::tint_index("Akira 2"));
    assert_eq!(series.seasons.len(), 1);
    assert_eq!(series.seasons[0].name, LOOSE_SEASON);
    assert_eq!(
        series.seasons[0].episodes,
        [Episode {
            title: "Akira 2".to_owned(),
            overline: None,
            number: None,
            meta: "1.5 KB".to_owned(),
            video: 0,
        }]
    );
}

#[test]
fn a_film_series_shows_the_year_as_both_metas_and_the_size_as_its_episodes() {
    let videos = [sized_video("/r", "/r/Akira (1988).mkv", 2048)];
    let series = &shelve(&roots(&["/r"]), &videos).series[0];
    assert_eq!(
        (series.meta.as_str(), series.short_meta.as_str()),
        ("1988", "1988")
    );
    assert_eq!(series.seasons[0].episodes[0].meta, "2.0 KB");
}

#[test]
fn a_film_series_without_a_year_shows_the_size_as_both_metas() {
    let videos = [sized_video("/r", "/r/Akira.mkv", 2048)];
    let series = &shelve(&roots(&["/r"]), &videos).series[0];
    assert_eq!(
        (series.meta.as_str(), series.short_meta.as_str()),
        ("2.0 KB", "2.0 KB")
    );
}

#[test]
fn a_film_whose_name_gives_a_number_has_no_overline_or_number() {
    let shows = films_shelf(&["/r/Rambo - 2.mkv"]);
    let episode = &shows.series[0].seasons[0].episodes[0];
    assert_eq!(episode.title, "Rambo - 2");
    assert_eq!((episode.overline.as_deref(), episode.number), (None, None));
}

fn looks_like_a_series_of(paths: &[&str]) -> bool {
    let videos: Vec<Video> = paths.iter().map(|path| video("/r", path)).collect();
    let members: Vec<usize> = (0..videos.len()).collect();
    let found = items_of(&videos, &members, Path::new("/r"));
    assert_eq!(found.len(), 1);
    looks_like_a_series(&found[0], &videos)
}

#[test]
fn a_folder_item_holds_every_video_below_it_and_has_its_own_path() {
    let item = only_item(
        "/r",
        &[
            "/r/Show/a.mkv",
            "/r/Show/Season 1/b.mkv",
            "/r/Show/Extras/c.mkv",
        ],
    );
    let Item::Folder {
        path,
        direct,
        videos,
        ..
    } = item
    else {
        panic!("{item:?} is no folder");
    };
    assert_eq!(videos, [0, 1, 2]);
    assert_eq!(direct, [0]);
    assert_eq!(path, Path::new("/r/Show"));
}

#[test]
fn a_folder_with_a_season_folder_looks_like_a_series() {
    assert!(looks_like_a_series_of(&["/r/Show/Season 1/Show - 01.mkv"]));
}

#[test]
fn a_folder_of_two_numbered_videos_looks_like_a_series_whatever_else_it_holds() {
    let numbered = ["/r/Show/Show - 01.mkv", "/r/Show/Show - 02.mkv"];
    assert!(looks_like_a_series_of(&numbered));
    let with_extra = [numbered[0], numbered[1], "/r/Show/Recap.mkv"];
    assert!(looks_like_a_series_of(&with_extra));
}

#[test]
fn a_folder_with_one_numbered_video_does_not_look_like_a_series() {
    assert!(!looks_like_a_series_of(&["/r/Show/Show - 01.mkv"]));
    let beside_another = ["/r/Show/Show - 01.mkv", "/r/Show/Recap.mkv"];
    assert!(!looks_like_a_series_of(&beside_another));
}

#[test]
fn numbered_videos_below_a_subfolder_do_not_make_a_folder_look_like_a_series() {
    let below = [
        "/r/Show/Part 1/Show - 01.mkv",
        "/r/Show/Part 1/Show - 02.mkv",
    ];
    assert!(!looks_like_a_series_of(&below));
}

#[test]
fn a_lone_roots_folders_are_shelves_in_natural_order_whatever_the_order_of_the_videos() {
    let videos = [
        video("/r", "/r/Shelf 10/Show A/Season 1/A - 01.mkv"),
        video("/r", "/r/shelf 2/Show B/Season 1/B - 01.mkv"),
    ];
    let shows = shelve(&roots(&["/r"]), &videos);
    assert_eq!(shelf_names(&shows), ["shelf 2", "Shelf 10"]);
    assert_eq!(series_names(&shows), ["Show B", "Show A"]);
    assert_eq!(shows.shelves[0].items, 0..1);
    assert_eq!(shows.shelves[1].items, 1..2);
    assert_eq!(episode_videos(&shows, 0), [1]);
    assert_eq!(episode_videos(&shows, 1), [0]);
}

#[test]
fn a_lone_roots_loose_videos_are_a_last_shelf_named_after_the_root() {
    let videos = [
        video("/r", "/r/Akira.mkv"),
        video("/r", "/r/Anime/Show/Season 1/Show - 01.mkv"),
    ];
    let shows = shelve(&roots(&["/r"]), &videos);
    assert_eq!(shelf_names(&shows), ["Anime", "r"]);
    assert_eq!(shows.shelves[0].kind, ShelfKind::Series);
    assert!(matches!(shows.shelves[1].kind, ShelfKind::Films(_)));
    assert_eq!(series_names(&shows), ["Show", "Akira"]);
    assert_eq!(episode_videos(&shows, 1), [0]);
}

#[test]
fn several_roots_are_one_shelf_each_whatever_their_folders_look_like() {
    let videos = [
        video("/a", "/a/Anime/Bleach/Season 1/Bleach - 01.mkv"),
        video("/b", "/b/TV Shows/Gantz/Season 1/Gantz - 01.mkv"),
    ];
    let shows = shelve(&roots(&["/a", "/b"]), &videos);
    assert_eq!(shelf_names(&shows), ["a", "b"]);
}

#[cfg(unix)]
#[test]
fn a_lone_roots_folder_whose_name_is_not_utf8_is_still_a_shelf() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let folder = PathBuf::from("/r").join(OsStr::from_bytes(b"Caf\xe9"));
    let videos = [
        Video::new(
            Path::new("/r"),
            folder.join("Bleach/Season 1/Bleach - 01.mkv"),
            0,
        ),
        video("/r", "/r/TV/Gantz/Season 1/Gantz - 01.mkv"),
    ];
    let shows = shelve(&roots(&["/r"]), &videos);
    assert_eq!(shelf_names(&shows), ["Caf\u{fffd}", "TV"]);
    assert_eq!(series_names(&shows), ["Bleach", "Gantz"]);
}

#[test]
fn a_films_shelf_holds_one_film_series_and_a_series_shelf_holds_none() {
    let videos = [
        video("/a", "/a/Akira.mkv"),
        video("/b", "/b/Bleach/Season 1/Bleach - 01.mkv"),
        video("/b", "/b/Lone.mkv"),
        video("/c", "/c/Perfect Blue.mkv"),
    ];
    let shows = shelve(&roots(&["/a", "/b", "/c"]), &videos);
    assert_eq!(
        series_names(&shows),
        ["Akira", "Bleach", "Lone", "Perfect Blue"]
    );
    let flags: Vec<bool> = shows.series.iter().map(|series| series.film).collect();
    assert_eq!(flags, [true, false, false, true]);
    let ranges: Vec<_> = shows
        .shelves
        .iter()
        .map(|shelf| shelf.items.clone())
        .collect();
    assert_eq!(ranges, [0..1, 1..3, 3..4]);
}
