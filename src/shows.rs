//! Grouping the scanned videos into series, seasons and episodes, with the labels they show.

use std::collections::HashMap;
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
/// themselves when they lie directly inside `root`. Reads only each video's path and size.
#[must_use]
pub fn group(root: &Path, videos: &[Video]) -> Shows {
    let mut shows = Shows::default();
    let mut series_at: HashMap<PathBuf, usize> = HashMap::new();
    for (index, video) in videos.iter().enumerate() {
        let (key, name) = series_of(root, &video.path);
        let series = *series_at.entry(key).or_insert_with(|| {
            shows.series.push(Series {
                name,
                seasons: vec![Season {
                    name: LOOSE_SEASON.to_owned(),
                    episodes: Vec::new(),
                }],
            });
            shows.series.len() - 1
        });
        shows.series[series].seasons[0].episodes.push(Episode {
            title: stem(&video.path),
            meta: format_size(video.size),
            video: index,
        });
    }
    shows
}

/// The path that tells a video's series apart from every other, and the series' name.
fn series_of(root: &Path, path: &Path) -> (PathBuf, String) {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let mut folders = relative.parent().into_iter().flat_map(|parent| {
        parent.components().filter_map(|component| match component {
            Component::Normal(name) => Some(name),
            _ => None,
        })
    });
    match folders.next() {
        Some(folder) => (root.join(folder), folder.to_string_lossy().into_owned()),
        None => (path.to_path_buf(), stem(path)),
    }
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
        assert_eq!(shows.series[0].seasons.len(), 1);
        assert_eq!(shows.series[0].seasons[0].name, "Episodes");
        assert_eq!(episode_videos(&shows.series[0]), [[0, 1, 2]]);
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
