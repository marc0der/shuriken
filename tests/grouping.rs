use std::fs;

use shuriken::library;
use shuriken::shows::{self, Shows};
use tempfile::TempDir;

type SeasonLayout = (String, Vec<String>);
type SeriesLayout = (String, Vec<SeasonLayout>);

/// Builds a media folder holding an empty file at each relative path, then scans and groups it.
/// Returns each series' name with its seasons, and each season's name with its file names.
fn group_fixture(files: &[&str]) -> Vec<SeriesLayout> {
    let media = TempDir::new().unwrap();
    for file in files {
        let path = media.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::File::create(&path).unwrap();
    }
    let scan = library::scan(media.path());
    assert!(scan.errors.is_empty(), "scan errors: {:?}", scan.errors);
    let shows = shows::group(media.path(), &scan.videos);
    layout(&shows, &scan.videos)
}

fn layout(shows: &Shows, videos: &[library::Video]) -> Vec<SeriesLayout> {
    shows
        .series
        .iter()
        .map(|series| {
            let seasons = series
                .seasons
                .iter()
                .map(|season| {
                    let names = season
                        .episodes
                        .iter()
                        .map(|episode| videos[episode.video].name.clone())
                        .collect();
                    (season.name.clone(), names)
                })
                .collect();
            (series.name.clone(), seasons)
        })
        .collect()
}

fn series(name: &str, seasons: &[(&str, &[&str])]) -> SeriesLayout {
    let seasons = seasons
        .iter()
        .map(|(season, files)| {
            let files = files.iter().map(|file| (*file).to_owned()).collect();
            ((*season).to_owned(), files)
        })
        .collect();
    (name.to_owned(), seasons)
}

#[test]
fn season_folders_become_seasons_of_their_series() {
    let layout = group_fixture(&[
        "Gantz/Season 1/Gantz S01E01.mkv",
        "Gantz/Season 1/Gantz S01E02.mkv",
        "Gantz/Season 2/Gantz S02E01.mkv",
    ]);

    assert_eq!(
        layout,
        vec![series(
            "Gantz",
            &[
                ("Season 1", &["Gantz S01E01.mkv", "Gantz S01E02.mkv"]),
                ("Season 2", &["Gantz S02E01.mkv"]),
            ],
        )]
    );
}

#[test]
fn series_folder_without_subfolders_has_one_episodes_season() {
    let layout = group_fixture(&["Frieren/Frieren - 01.mkv", "Frieren/Frieren - 02.mkv"]);

    assert_eq!(
        layout,
        vec![series(
            "Frieren",
            &[("Episodes", &["Frieren - 01.mkv", "Frieren - 02.mkv"])],
        )]
    );
}

#[test]
fn loose_videos_at_the_root_are_series_of_their_own() {
    let layout = group_fixture(&["Akira.mkv", "Paprika.mp4"]);

    assert_eq!(
        layout,
        vec![
            series("Akira", &[("Episodes", &["Akira.mkv"])]),
            series("Paprika", &[("Episodes", &["Paprika.mp4"])]),
        ]
    );
}

#[test]
fn loose_videos_in_a_series_come_before_its_seasons() {
    let layout = group_fixture(&["Show/Arc 1/Show S01E01.mkv", "Show/Special.mkv"]);

    assert_eq!(
        layout,
        vec![series(
            "Show",
            &[
                ("Episodes", &["Special.mkv"]),
                ("Arc 1", &["Show S01E01.mkv"]),
            ],
        )]
    );
}

#[test]
fn nested_video_belongs_to_its_season() {
    let layout = group_fixture(&["Show/Season 1/Disc 2/x.mkv", "Show/Season 1/a.mkv"]);

    assert_eq!(
        layout,
        vec![series("Show", &[("Season 1", &["a.mkv", "x.mkv"])])]
    );
}

#[test]
fn series_sort_in_natural_order() {
    let layout = group_fixture(&["Show 10/a.mkv", "Show 9/a.mkv"]);

    let names: Vec<&str> = layout.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Show 9", "Show 10"]);
}

#[test]
fn seasons_sort_in_natural_order() {
    let layout = group_fixture(&["Show/Season 10/a.mkv", "Show/Season 9/a.mkv"]);

    assert_eq!(
        layout,
        vec![series(
            "Show",
            &[("Season 9", &["a.mkv"]), ("Season 10", &["a.mkv"])],
        )]
    );
}

#[test]
fn episodes_sort_in_natural_order() {
    let layout = group_fixture(&["Show/Ep 10.mkv", "Show/Ep 9.mkv"]);

    assert_eq!(
        layout,
        vec![series("Show", &[("Episodes", &["Ep 9.mkv", "Ep 10.mkv"])])]
    );
}

#[test]
fn folder_without_videos_makes_no_series() {
    let layout = group_fixture(&["Artwork/cover.jpg", "Show/a.mkv"]);

    assert_eq!(layout, vec![series("Show", &[("Episodes", &["a.mkv"])])]);
}

#[test]
fn empty_media_folder_has_no_series() {
    assert!(group_fixture(&[]).is_empty());
}
