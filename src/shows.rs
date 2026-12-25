//! Grouping the scanned videos into series, seasons and episodes, with the labels they show.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use crate::library::{Video, compare_paths, format_size, natural_cmp_ignoring_case};

mod film;
mod number;
mod shelf;

pub use film::Film;
pub use shelf::{Shelf, ShelfKind, shelve};

/// The name of the season that holds a series' videos outside any season folder.
pub const LOOSE_SEASON: &str = "Episodes";

/// The name, ignoring case, of the series folder that holds unrelated films.
const MOVIES_FOLDER: &str = "Movies";

/// The number of colours in `Theme.series-tints`, which a series' `tint` indexes.
pub const TINT_COUNT: usize = 8;

/// The library's videos grouped into series, and into the shelves that hold them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shows {
    pub series: Vec<Series>,
    /// In shelf order, and left empty by `group`.
    pub shelves: Vec<Shelf>,
}

/// Where an episode sits: indexes into `Shows::series`, `Series::seasons` and `Season::episodes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpisodeAt {
    pub series: usize,
    pub season: usize,
    pub episode: usize,
}

impl Shows {
    /// The episode whose `video` is `video`, if any.
    #[must_use]
    pub fn locate(&self, video: usize) -> Option<EpisodeAt> {
        self.series
            .iter()
            .enumerate()
            .find_map(|(series_index, series)| {
                series
                    .seasons
                    .iter()
                    .enumerate()
                    .find_map(|(season_index, season)| {
                        let episode = season
                            .episodes
                            .iter()
                            .position(|episode| episode.video == video)?;
                        Some(EpisodeAt {
                            series: series_index,
                            season: season_index,
                            episode,
                        })
                    })
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub name: String,
    /// `<s> seasons · <e> episodes`, or only the episode count with a single season.
    pub meta: String,
    /// `<s> seasons`, or only the episode count with a single season.
    pub short_meta: String,
    /// Below `TINT_COUNT`, and fixed by the name alone.
    pub tint: usize,
    /// The series stands for one film of a films shelf, or its folder is named `MOVIES_FOLDER`,
    /// ignoring case.
    pub film: bool,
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
    pub overline: Option<String>,
    /// The episode number the file name gives, which `title` and `overline` show.
    pub number: Option<u32>,
    pub meta: String,
    /// The index of the episode's video in the list `group` was given.
    pub video: usize,
}

/// Groups `videos` into series by the folder directly inside `root` that holds them, or by
/// themselves when they lie directly inside `root`, and each series into seasons by the folder
/// directly inside the series folder. Series, seasons and episodes come in natural order.
/// Reads only each video's path and size.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[must_use]
pub fn group(root: &Path, videos: &[Video]) -> Shows {
    let mut shows = Shows::default();
    let mut series_at: HashMap<PathBuf, usize> = HashMap::new();
    let mut season_at: HashMap<(usize, Option<PathBuf>), usize> = HashMap::new();
    let mut episode_keys: Vec<Vec<String>> = Vec::with_capacity(videos.len());
    for (index, video) in videos.iter().enumerate() {
        let place = place_of(root, &video.path);
        episode_keys.push(place.episode_key);
        let series = *series_at.entry(place.series_key).or_insert_with(|| {
            shows.series.push(Series {
                tint: tint_index(&place.series_name),
                name: place.series_name,
                meta: String::new(),
                short_meta: String::new(),
                film: place.movies,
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
        let file_title = stem(&video.path);
        let number = number::episode_number(&file_title);
        seasons[season].episodes.push(Episode {
            title: number.map_or(file_title, |number| format!("Episode {number}")),
            overline: number.map(|number| format!("EP {number:02}")),
            number,
            meta: format_size(video.size),
            video: index,
        });
    }
    sort(&mut shows, videos, &episode_keys);
    for series in &mut shows.series {
        label(series);
    }
    shows
}

fn label(series: &mut Series) {
    let episode_count: usize = series
        .seasons
        .iter()
        .map(|season| season.episodes.len())
        .sum();
    let episodes = match episode_count {
        1 => "1 episode".to_owned(),
        count => format!("{count} episodes"),
    };
    let season_count = series.seasons.len();
    (series.meta, series.short_meta) = if season_count > 1 {
        (
            format!("{season_count} seasons · {episodes}"),
            format!("{season_count} seasons"),
        )
    } else {
        (episodes.clone(), episodes)
    };
}

/// The 32-bit FNV-1a hash of the name's UTF-8 bytes, modulo `TINT_COUNT`.
fn tint_index(name: &str) -> usize {
    let hash = name.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    hash as usize % TINT_COUNT
}

/// Sorts series and seasons by name, the `Episodes` season first, and each season's episodes by
/// their key, then by path. Stable, so groups whose names compare equal keep the list order.
fn sort(shows: &mut Shows, videos: &[Video], episode_keys: &[Vec<String>]) {
    shows
        .series
        .sort_by(|a, b| natural_cmp_ignoring_case(&a.name, &b.name));
    for series in &mut shows.series {
        series.seasons.sort_by(|a, b| {
            (a.name != LOOSE_SEASON)
                .cmp(&(b.name != LOOSE_SEASON))
                .then_with(|| natural_cmp_ignoring_case(&a.name, &b.name))
        });
        for season in &mut series.seasons {
            season.episodes.sort_by(|a, b| {
                compare_episode_keys(&episode_keys[a.video], &episode_keys[b.video])
                    .then_with(|| compare_paths(&videos[a.video].path, &videos[b.video].path))
            });
        }
    }
}

fn compare_episode_keys(a: &[String], b: &[String]) -> Ordering {
    a.iter()
        .zip(b)
        .map(|(a, b)| natural_cmp_ignoring_case(a, b))
        .find(|order| order.is_ne())
        .unwrap_or_else(|| a.len().cmp(&b.len()))
}

/// Where a video belongs. Keys tell series and seasons apart by path, never by name; the
/// `Episodes` season has no key of its own. The episode key orders the video in its season.
#[derive(Debug)]
struct Place {
    series_key: PathBuf,
    series_name: String,
    movies: bool,
    season_key: Option<PathBuf>,
    season_name: String,
    episode_key: Vec<String>,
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
    let folders_above_episode = folders.len().min(2);
    let episode_key = folders[folders_above_episode..]
        .iter()
        .map(|folder| remove_brackets(&folder.to_string_lossy()))
        .chain([remove_brackets(&stem(path))])
        .collect();
    let loose = |series_key, series_name, movies, episode_key| Place {
        series_key,
        series_name,
        movies,
        season_key: None,
        season_name: LOOSE_SEASON.to_owned(),
        episode_key,
    };
    match folders.as_slice() {
        [] => loose(path.to_path_buf(), stem(path), false, episode_key),
        [series, rest @ ..] => {
            let series_key = root.join(series);
            let series_name = series.to_string_lossy().into_owned();
            let movies = series_name.eq_ignore_ascii_case(MOVIES_FOLDER);
            match rest.first() {
                Some(season) if !is_loose_season(season) => Place {
                    season_key: Some(series_key.join(season)),
                    season_name: season.to_string_lossy().into_owned(),
                    series_key,
                    series_name,
                    movies,
                    episode_key,
                },
                _ => loose(series_key, series_name, movies, episode_key),
            }
        }
    }
}

/// Deletes each `[` up to the next `]` and each `(` up to the next `)`. An opening bracket
/// without a closing one stays.
fn remove_brackets(name: &str) -> String {
    let mut kept = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(open) = rest.find(['[', '(']) {
        let close = if rest[open..].starts_with('[') {
            ']'
        } else {
            ')'
        };
        match rest[open..].find(close) {
            Some(length) => {
                kept.push_str(&rest[..open]);
                rest = &rest[open + length + 1..];
            }
            None => {
                kept.push_str(&rest[..=open]);
                rest = &rest[open + 1..];
            }
        }
    }
    kept.push_str(rest);
    kept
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

        let mut videos = episode_videos(&shows.series[0]).concat();
        videos.sort_unstable();

        assert_eq!(series_names(&shows), ["Frieren"]);
        assert_eq!(videos, [0, 1, 2]);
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
            ["Episodes", "Season 1", "Season 2"]
        );
        assert_eq!(
            episode_videos(&shows.series[0]),
            [vec![1, 3], vec![0], vec![2]]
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
    fn series_sort_by_name_in_natural_order() {
        let shows = grouped(&[
            "/media/Show 10/a.mkv",
            "/media/alpha.mkv",
            "/media/Show 9/b.mkv",
            "/media/Show 10/c.mkv",
        ]);

        assert_eq!(series_names(&shows), ["alpha", "Show 9", "Show 10"]);
        assert_eq!(episode_videos(&shows.series[0]), [[1]]);
        assert_eq!(episode_videos(&shows.series[1]), [[2]]);
        assert_eq!(episode_videos(&shows.series[2]), [[0, 3]]);
    }

    #[test]
    fn seasons_sort_after_episodes() {
        let shows = grouped(&[
            "/media/Show/Season 10/a.mkv",
            "/media/Show/Season 9/b.mkv",
            "/media/Show/Bonus/c.mkv",
            "/media/Show/d.mkv",
        ]);

        assert_eq!(
            season_names(&shows.series[0]),
            ["Episodes", "Bonus", "Season 9", "Season 10"]
        );
        assert_eq!(episode_videos(&shows.series[0]), [[3], [2], [1], [0]]);
    }

    #[test]
    fn equal_names_keep_list_order() {
        let shows = grouped(&[
            "/media/show/Season 1/a.mkv",
            "/media/show/Season 01/b.mkv",
            "/media/Show/c.mkv",
        ]);

        assert_eq!(series_names(&shows), ["show", "Show"]);
        assert_eq!(season_names(&shows.series[0]), ["Season 1", "Season 01"]);
        assert_eq!(episode_videos(&shows.series[0]), [[0], [1]]);
        assert_eq!(episode_videos(&shows.series[1]), [[2]]);
    }

    #[test]
    fn episodes_sort_without_brackets() {
        let shows = grouped(&[
            "/media/Show/[A] X - 03.mkv",
            "/media/Show/[B] X - 02.mkv",
            "/media/Show/x b.mkv",
            "/media/Show/x.mkv",
            "/media/Show/Discs/Vol.2/a.mkv",
            "/media/Show/Discs/Vol.1/b.mkv",
        ]);

        assert_eq!(season_names(&shows.series[0]), ["Episodes", "Discs"]);
        assert_eq!(
            episode_videos(&shows.series[0]),
            [vec![1, 0, 3, 2], vec![5, 4]]
        );
    }

    #[test]
    fn episodes_with_equal_keys_fall_back_to_their_paths() {
        let shows = grouped(&["/media/Show/[B] Ep 1.mkv", "/media/Show/[A] Ep 1.mkv"]);

        assert_eq!(episode_videos(&shows.series[0]), [[1, 0]]);
    }

    #[test]
    fn episodes_sort_by_their_path_inside_the_season_folder() {
        let shows = grouped(&[
            "/media/Show/Season 1/Ep 10.mkv",
            "/media/Show/Season 1/Disc 2/Ep 1.mkv",
            "/media/Show/Season 1/Ep 9.mkv",
            "/media/Show/Episodes/Ep 3.mkv",
            "/media/Show/Ep 2.mkv",
        ]);

        assert_eq!(season_names(&shows.series[0]), ["Episodes", "Season 1"]);
        assert_eq!(
            episode_videos(&shows.series[0]),
            [vec![4, 3], vec![1, 2, 0]]
        );
    }

    #[test]
    fn shorter_episode_key_sorts_first() {
        let shows = grouped(&["/media/Show/Season 1/a/b.mkv", "/media/Show/Season 1/a.mkv"]);

        assert_eq!(episode_videos(&shows.series[0]), [[1, 0]]);
    }

    #[test]
    fn brackets_are_removed_up_to_their_closing_bracket() {
        assert_eq!(
            remove_brackets("[Sub] Frieren - 05 (1080p) [AB12]"),
            " Frieren - 05  "
        );
        assert_eq!(remove_brackets("a (b [c] d"), "a (b  d");
        assert_eq!(remove_brackets("a [b (c] d)"), "a  d)");
    }

    #[test]
    fn episode_without_number_has_stem_title_size_meta_and_list_index() {
        let videos = vec![
            Video::new(Path::new("/media"), PathBuf::from("/media/Show/a.mkv"), 0),
            Video::new(
                Path::new("/media"),
                PathBuf::from("/media/Show/Frieren Special.mkv"),
                1536,
            ),
        ];

        let shows = group(Path::new("/media"), &videos);

        assert_eq!(
            shows.series[0].seasons[0].episodes[1],
            Episode {
                title: "Frieren Special".to_owned(),
                overline: None,
                number: None,
                meta: "1.5 KB".to_owned(),
                video: 1,
            }
        );
    }

    #[test]
    fn numbered_episode_has_episode_title_and_overline() {
        let shows = grouped(&[
            "/media/Show/Show S01E05.mkv",
            "/media/Show/Show S01E123.mkv",
        ]);

        let labels: Vec<(&str, Option<&str>)> = shows.series[0].seasons[0]
            .episodes
            .iter()
            .map(|episode| (episode.title.as_str(), episode.overline.as_deref()))
            .collect();

        assert_eq!(
            labels,
            [
                ("Episode 5", Some("EP 05")),
                ("Episode 123", Some("EP 123"))
            ]
        );
    }

    #[test]
    fn episode_number_is_the_parsed_number_without_padding_or_none() {
        let shows = grouped(&[
            "/media/Show/Show S01E05.mkv",
            "/media/Show/Show S01E123.mkv",
            "/media/Show/Show Special.mkv",
        ]);

        let numbers: Vec<Option<u32>> = shows.series[0].seasons[0]
            .episodes
            .iter()
            .map(|episode| episode.number)
            .collect();

        assert_eq!(numbers, [Some(5), Some(123), None]);
    }

    #[test]
    fn one_episode_is_singular() {
        let shows = grouped(&["/media/Movie.mkv"]);

        assert_eq!(shows.series[0].meta, "1 episode");
        assert_eq!(shows.series[0].short_meta, "1 episode");
    }

    #[test]
    fn single_season_meta_counts_its_episodes() {
        let shows = grouped(&[
            "/media/Show/Season 1/a.mkv",
            "/media/Show/Season 1/b.mkv",
            "/media/Show/Season 1/c.mkv",
        ]);

        assert_eq!(shows.series[0].meta, "3 episodes");
        assert_eq!(shows.series[0].short_meta, "3 episodes");
    }

    #[test]
    fn seasons_lead_the_meta_line() {
        let shows = grouped(&[
            "/media/Show/Season 1/a.mkv",
            "/media/Show/Season 1/b.mkv",
            "/media/Show/Season 2/c.mkv",
            "/media/Show/Season 2/d.mkv",
            "/media/Show/Season 2/e.mkv",
        ]);

        assert_eq!(shows.series[0].meta, "2 seasons · 5 episodes");
        assert_eq!(shows.series[0].short_meta, "2 seasons");
    }

    #[test]
    fn locate_finds_the_episode_of_a_video() {
        let shows = grouped(&[
            "/media/Show/Season 2/a.mkv",
            "/media/Movie.mkv",
            "/media/Show/Season 1/b.mkv",
            "/media/Show/Season 1/c.mkv",
        ]);

        let located: Vec<Option<EpisodeAt>> = (0..5).map(|video| shows.locate(video)).collect();

        let at = |series, season, episode| {
            Some(EpisodeAt {
                series,
                season,
                episode,
            })
        };
        assert_eq!(
            located,
            [at(1, 1, 0), at(0, 0, 0), at(1, 0, 0), at(1, 0, 1), None]
        );
    }

    fn movies_flags(shows: &Shows) -> Vec<(&str, bool)> {
        shows
            .series
            .iter()
            .map(|series| (series.name.as_str(), series.film))
            .collect()
    }

    #[test]
    fn a_folder_named_movies_is_the_movies_series() {
        let shows = grouped(&[
            "/media/Movies/Akira.mkv",
            "/media/Movies/Classics/Metropolis.mkv",
            "/media/Naruto/Season 1/Naruto - 01.mkv",
        ]);

        assert_eq!(movies_flags(&shows), [("Movies", true), ("Naruto", false)]);
    }

    #[test]
    fn a_folder_named_movies_in_another_case_is_the_movies_series() {
        let shows = grouped(&["/media/movies/Akira.mkv", "/media/MOVIES/Paprika.mkv"]);

        assert_eq!(movies_flags(&shows), [("movies", true), ("MOVIES", true)]);
    }

    #[test]
    fn a_video_named_movies_in_the_media_folder_is_not_the_movies_series() {
        let shows = grouped(&["/media/Movies.mkv"]);

        assert_eq!(movies_flags(&shows), [("Movies", false)]);
    }

    #[test]
    fn a_one_video_series_is_not_the_movies_series() {
        let shows = grouped(&["/media/Akira/Akira.mkv"]);

        assert_eq!(movies_flags(&shows), [("Akira", false)]);
    }

    #[test]
    fn a_folder_with_movies_in_its_name_is_not_the_movies_series() {
        let shows = grouped(&["/media/Ghibli Movies/Totoro.mkv"]);

        assert_eq!(movies_flags(&shows), [("Ghibli Movies", false)]);
    }

    #[test]
    fn tint_index_of_a_is_4() {
        assert_eq!(tint_index("a"), 4);
    }

    #[test]
    fn tint_index_hashes_utf8_bytes() {
        assert_eq!(tint_index("Pokémon"), 1);
    }

    #[test]
    fn series_tint_comes_from_its_name() {
        let shows = grouped(&["/media/a.mkv", "/media/Gantz/b.mkv"]);

        assert_eq!(shows.series[0].tint, 4);
        assert_eq!(shows.series[1].tint, 7);
    }
}
