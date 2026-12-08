//! Grouping the scanned videos into series, seasons and episodes, with the labels they show.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use crate::library::{Video, format_size};

const LOOSE_SEASON: &str = "Episodes";

/// The media folder's videos grouped into series.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shows {
    pub series: Vec<Series>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub name: String,
    pub seasons: Vec<Season>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Season {
    pub name: String,
    pub episodes: Vec<Episode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Episode {
    pub title: String,
    pub meta: String,
    /// The index of the episode's video in the list `group` was given.
    pub video: usize,
}

/// Groups `videos` into series by the folder directly inside `root` that holds them, or by
/// themselves when they lie directly inside `root`, and each series into seasons by the folder
/// directly inside the series folder. Reads only each video's path and size.
#[must_use]
pub fn group(root: &Path, videos: &[Video]) -> Shows {
    let mut shows = Shows::default();
    let mut series_at: HashMap<PathBuf, usize> = HashMap::new();
    let mut season_at: HashMap<(usize, Option<PathBuf>), usize> = HashMap::new();
    for (index, video) in videos.iter().enumerate() {
        let place = place_of(root, &video.path);
        let series = *series_at.entry(place.series_key).or_insert_with(|| {
            shows.series.push(Series {
                name: place.series_name,
                seasons: Vec::new(),
            });
            shows.series.len() - 1
        });
        let seasons = &mut shows.series[series].seasons;
        let season = *season_at
            .entry((series, place.season_key))
            .or_insert_with(|| {
                seasons.push(Season {
                    name: place.season_name,
                    episodes: Vec::new(),
                });
                seasons.len() - 1
            });
        seasons[season].episodes.push(Episode {
            title: stem(&video.path),
            meta: format_size(video.size),
            video: index,
        });
    }
    shows
}

/// Where a video belongs. Keys tell series and seasons apart by path, never by name; the
/// `Episodes` season has no key of its own.
struct Place {
    series_key: PathBuf,
    series_name: String,
    season_key: Option<PathBuf>,
    season_name: String,
}

fn place_of(root: &Path, path: &Path) -> Place {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let folders: Vec<&OsStr> = relative
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect();
    let loose = |series_key, series_name| Place {
        series_key,
        series_name,
        season_key: None,
        season_name: LOOSE_SEASON.to_owned(),
    };
    match folders.as_slice() {
        [] => loose(path.to_path_buf(), stem(path)),
        [series, rest @ ..] => {
            let series_key = root.join(series);
            let series_name = series.to_string_lossy().into_owned();
            match rest.first() {
                Some(season) if !is_loose_season(season) => Place {
                    season_key: Some(series_key.join(season)),
                    season_name: season.to_string_lossy().into_owned(),
                    series_key,
                    series_name,
                },
                _ => loose(series_key, series_name),
            }
        }
    }
}

fn is_loose_season(folder: &OsStr) -> bool {
    folder.to_string_lossy().eq_ignore_ascii_case(LOOSE_SEASON)
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn videos(paths: &[&str]) -> Vec<Video> {
        paths
            .iter()
            .map(|path| Video::new(Path::new("/media"), PathBuf::from(path), 0))
            .collect()
    }

    fn grouped(paths: &[&str]) -> Shows {
        group(Path::new("/media"), &videos(paths))
    }

    fn series_names(shows: &Shows) -> Vec<&str> {
        shows
            .series
            .iter()
            .map(|series| series.name.as_str())
            .collect()
    }

    fn season_names(series: &Series) -> Vec<&str> {
        series
            .seasons
            .iter()
            .map(|season| season.name.as_str())
            .collect()
    }

    fn episode_videos(series: &Series) -> Vec<Vec<usize>> {
        series
            .seasons
            .iter()
            .map(|season| {
                season
                    .episodes
                    .iter()
                    .map(|episode| episode.video)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn no_videos_give_no_series() {
        assert_eq!(grouped(&[]), Shows::default());
    }

    #[test]
    fn video_in_media_folder_is_a_series_named_by_its_stem() {
        let shows = grouped(&["/media/Movie.mkv", "/media/Other Movie.mp4"]);

        assert_eq!(series_names(&shows), ["Movie", "Other Movie"]);
        for (index, series) in shows.series.iter().enumerate() {
            assert_eq!(series.seasons.len(), 1);
            assert_eq!(series.seasons[0].name, "Episodes");
            assert_eq!(episode_videos(series), [[index]]);
        }
    }

    #[test]
    fn media_folder_videos_with_one_stem_stay_separate_series() {
        let shows = grouped(&["/media/Movie.mkv", "/media/Movie.mp4"]);

        assert_eq!(series_names(&shows), ["Movie", "Movie"]);
        assert_eq!(episode_videos(&shows.series[0]), [[0]]);
        assert_eq!(episode_videos(&shows.series[1]), [[1]]);
    }

    #[test]
    fn videos_at_any_depth_join_the_series_of_their_first_folder() {
        let shows = grouped(&[
            "/media/Frieren/Frieren - 01.mkv",
            "/media/Frieren/Season 2/Frieren - 02.mkv",
            "/media/Frieren/Season 2/Disc 1/Frieren - 03.mkv",
        ]);

        assert_eq!(series_names(&shows), ["Frieren"]);
        assert_eq!(episode_videos(&shows.series[0]).concat(), [0, 1, 2]);
    }

    #[test]
    fn subfolders_of_a_series_are_seasons_named_after_them() {
        let shows = grouped(&[
            "/media/Show/Season 1/a.mkv",
            "/media/Show/Season 1/b.mkv",
            "/media/Show/Season 2/c.mkv",
        ]);

        assert_eq!(series_names(&shows), ["Show"]);
        assert_eq!(season_names(&shows.series[0]), ["Season 1", "Season 2"]);
        assert_eq!(episode_videos(&shows.series[0]), [vec![0, 1], vec![2]]);
    }

    #[test]
    fn series_without_subfolders_has_one_episodes_season() {
        let shows = grouped(&["/media/Show/a.mkv", "/media/Show/b.mkv"]);

        assert_eq!(season_names(&shows.series[0]), ["Episodes"]);
        assert_eq!(episode_videos(&shows.series[0]), [[0, 1]]);
    }

    #[test]
    fn loose_videos_beside_seasons_form_the_episodes_season() {
        let shows = grouped(&[
            "/media/Show/Season 1/a.mkv",
            "/media/Show/b.mkv",
            "/media/Show/Season 2/c.mkv",
            "/media/Show/d.mkv",
        ]);

        assert_eq!(
            season_names(&shows.series[0]),
            ["Season 1", "Episodes", "Season 2"]
        );
        assert_eq!(
            episode_videos(&shows.series[0]),
            [vec![0], vec![1, 3], vec![2]]
        );
    }

    #[test]
    fn nested_video_joins_its_season() {
        let shows = grouped(&[
            "/media/Show/Season 1/a.mkv",
            "/media/Show/Season 1/Disc 2/x.mkv",
        ]);

        assert_eq!(season_names(&shows.series[0]), ["Season 1"]);
        assert_eq!(episode_videos(&shows.series[0]), [[0, 1]]);
    }

    #[test]
    fn episodes_folder_joins_loose_videos() {
        let shows = grouped(&["/media/Show/EPISODES/a.mkv", "/media/Show/b.mkv"]);

        assert_eq!(season_names(&shows.series[0]), ["Episodes"]);
        assert_eq!(episode_videos(&shows.series[0]), [[0, 1]]);
    }

    #[test]
    fn seasons_with_one_name_in_two_series_stay_apart() {
        let shows = grouped(&["/media/A/Season 1/a.mkv", "/media/B/Season 1/b.mkv"]);

        assert_eq!(series_names(&shows), ["A", "B"]);
        assert_eq!(episode_videos(&shows.series[0]), [[0]]);
        assert_eq!(episode_videos(&shows.series[1]), [[1]]);
    }

    #[test]
    fn series_keep_the_order_their_first_video_appears_in() {
        let shows = grouped(&[
            "/media/Zeta/a.mkv",
            "/media/Alpha.mkv",
            "/media/Beta/b.mkv",
            "/media/Zeta/c.mkv",
        ]);

        assert_eq!(series_names(&shows), ["Zeta", "Alpha", "Beta"]);
        assert_eq!(episode_videos(&shows.series[0]), [[0, 3]]);
        assert_eq!(episode_videos(&shows.series[1]), [[1]]);
        assert_eq!(episode_videos(&shows.series[2]), [[2]]);
    }

    #[test]
    fn episode_has_stem_title_size_meta_and_list_index() {
        let videos = vec![
            Video::new(Path::new("/media"), PathBuf::from("/media/Show/a.mkv"), 0),
            Video::new(
                Path::new("/media"),
                PathBuf::from("/media/Show/Frieren - 05.mkv"),
                1536,
            ),
        ];

        let shows = group(Path::new("/media"), &videos);

        assert_eq!(
            shows.series[0].seasons[0].episodes[1],
            Episode {
                title: "Frieren - 05".to_owned(),
                meta: "1.5 KB".to_owned(),
                video: 1,
            }
        );
    }
}
