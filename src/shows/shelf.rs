//! The shelves of a library: named groups of series or films, read from its folders.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::iter;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use super::{Episode, Film, LOOSE_SEASON, Season, Series, Shows, group, number, stem};
use crate::library::{Video, compare_paths, format_size, natural_cmp_ignoring_case};

/// A named group of items, read from one folder of the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shelf {
    pub name: String,
    /// The indexes in `Shows::series` of the series the shelf's items show as, one after another.
    pub items: Range<usize>,
    pub kind: ShelfKind,
}

/// What a shelf holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShelfKind {
    Series,
    /// The shelf's films, in the order of its items.
    Films(Vec<Film>),
}

impl ShelfKind {
    /// The kind as the session report writes it: `series` or `films`.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Series => "series",
            Self::Films(_) => "films",
        }
    }
}

/// One line of the session report: its label and its fields, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportLine {
    pub label: &'static str,
    pub fields: Vec<(&'static str, String)>,
}

/// Groups `videos` into shelves, and the shelves' items into the series row.
///
/// A video belongs to the longest root its folder lies in, or else to the first root
/// (`specs/025-library-shelves.md, FR-3`). Each root is one shelf, in the order of `roots`. A lone
/// root gives instead one shelf for each of its folders when they are shelves, and one for its
/// loose videos (`specs/025-library-shelves.md, FR-4`). Every episode's `video` indexes `videos`.
/// Without a root there is nothing to shelve, so the result is empty.
#[must_use]
pub fn shelve(roots: &[PathBuf], videos: &[Video]) -> Shows {
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); roots.len()];
    for (index, video) in videos.iter().enumerate() {
        if let Some(root) = root_of(roots, &video.path) {
            members[root].push(index);
        }
    }
    let mut shows = Shows::default();
    for (root, members) in roots.iter().zip(members) {
        let sources = if roots.len() == 1 {
            sources_of_one_root(videos, root, members)
        } else {
            vec![Source::of_root(root, members)]
        };
        for source in sources {
            push_shelf(&mut shows, videos, source);
        }
    }
    shows
}

impl Shows {
    /// The counts the header shows after the media folder, such as ` · 30 series · 1 film`.
    ///
    /// A film series counts as a film, and any other series as a series. The films part is left out
    /// without films, and the series part with films and no series
    /// (`specs/025-library-shelves.md, FR-16`).
    #[must_use]
    pub fn count_label(&self) -> String {
        let (series, films) = self.series_and_film_counts();
        let series_part = format!(" · {series} series");
        let films_part = format!(" · {films} {}", if films == 1 { "film" } else { "films" });
        match (series, films) {
            (_, 0) => series_part,
            (0, _) => films_part,
            _ => series_part + &films_part,
        }
    }

    /// The `library` line, then one `shelf` line per shelf in shelf order, for a library read from
    /// `roots` roots (`specs/025-library-shelves.md, FR-17`).
    #[must_use]
    pub fn report_lines(&self, roots: usize) -> Vec<ReportLine> {
        let (series, films) = self.series_and_film_counts();
        let library = ReportLine {
            label: "library",
            fields: vec![
                ("roots", roots.to_string()),
                ("shelves", self.shelves.len().to_string()),
                ("series", series.to_string()),
                ("films", films.to_string()),
            ],
        };
        let shelves = self.shelves.iter().map(|shelf| ReportLine {
            label: "shelf",
            fields: vec![
                ("name", shelf.name.clone()),
                ("kind", shelf.kind.name().to_owned()),
                ("items", shelf.items.len().to_string()),
            ],
        });
        iter::once(library).chain(shelves).collect()
    }

    /// How many series are not film series, and how many are.
    fn series_and_film_counts(&self) -> (usize, usize) {
        let films = self.series.iter().filter(|series| series.film).count();
        (self.series.len() - films, films)
    }
}

/// The folder a shelf is read from, with the videos it holds.
struct Source {
    name: String,
    folder: PathBuf,
    videos: Vec<usize>,
}

impl Source {
    fn of_root(root: &Path, videos: Vec<usize>) -> Self {
        Self {
            name: root_name(root),
            folder: root.to_path_buf(),
            videos,
        }
    }
}

/// The shelves of a lone `root`: its folders and its loose videos when the folders are shelves, and
/// else the root alone (`specs/025-library-shelves.md, FR-4`).
fn sources_of_one_root(videos: &[Video], root: &Path, members: Vec<usize>) -> Vec<Source> {
    let (folders, loose): (Vec<Item>, Vec<Item>) = items_of(videos, &members, root)
        .into_iter()
        .partition(|item| item.folder);
    if !are_shelves(videos, &folders) {
        return vec![Source::of_root(root, members)];
    }
    let mut sources: Vec<Source> = folders
        .into_iter()
        .map(|folder| Source {
            name: folder.name,
            folder: folder.path,
            videos: folder.videos,
        })
        .collect();
    sources.sort_by(|a, b| natural_cmp_ignoring_case(&a.name, &b.name));
    if !loose.is_empty() {
        let loose_videos = loose.into_iter().flat_map(|item| item.videos).collect();
        sources.push(Source::of_root(root, loose_videos));
    }
    sources
}

/// Whether a root's `folders` are shelves: there is one, none looks like a series, and one would
/// be a series shelf.
fn are_shelves(videos: &[Video], folders: &[Item]) -> bool {
    !folders.is_empty()
        && !folders
            .iter()
            .any(|folder| looks_like_a_series(folder, videos))
        && folders
            .iter()
            .any(|folder| films_of(&items_of(videos, &folder.videos, &folder.path)).is_none())
}

/// Adds the shelf read from `source`, and its items to the series row.
///
/// A shelf whose every item is film-shaped is a films shelf, and any other is a series shelf
/// (`specs/025-library-shelves.md, FR-6`).
fn push_shelf(shows: &mut Shows, videos: &[Video], source: Source) {
    let (kind, mut row) = match films_of(&items_of(videos, &source.videos, &source.folder)) {
        Some(mut films) => {
            sort_films(&mut films, videos);
            let row = films
                .iter()
                .map(|film| film_series(film, &videos[film.video]))
                .collect();
            (ShelfKind::Films(films), row)
        }
        None => (
            ShelfKind::Series,
            series_of(&source.folder, videos, &source.videos),
        ),
    };
    let first_series = shows.series.len();
    shows.series.append(&mut row);
    shows.shelves.push(Shelf {
        name: source.name,
        items: first_series..shows.series.len(),
        kind,
    });
}

/// The series `group` makes of the `members` of `videos` below `folder`, each episode's `video`
/// indexing `videos`.
fn series_of(folder: &Path, videos: &[Video], members: &[usize]) -> Vec<Series> {
    let own_videos: Vec<Video> = members.iter().map(|&index| videos[index].clone()).collect();
    let mut series = group(folder, &own_videos).series;
    for episode in series
        .iter_mut()
        .flat_map(|series| &mut series.seasons)
        .flat_map(|season| &mut season.episodes)
    {
        episode.video = members[episode.video];
    }
    series
}

fn root_of(roots: &[PathBuf], path: &Path) -> Option<usize> {
    roots
        .iter()
        .enumerate()
        .filter(|(_, root)| path.parent().is_some_and(|folder| folder.starts_with(root)))
        .max_by_key(|(_, root)| root.components().count())
        .map(|(index, _)| index)
        .or_else(|| (!roots.is_empty()).then_some(0))
}

/// What lies directly inside a shelf's folder: a loose video, or a folder that holds videos.
struct Item {
    /// A film's source name: the folder's name, or a loose video's name without its extension.
    name: String,
    /// The folder, or the loose video.
    path: PathBuf,
    folder: bool,
    /// The videos directly inside the folder, or the loose video itself.
    direct: Vec<usize>,
    /// Every video below the folder, or the loose video itself.
    videos: Vec<usize>,
    /// A season-named folder directly inside the folder holds a video.
    has_season: bool,
}

/// The items of `folder`, one for each first path component below it that leads to one of the
/// `members` of `videos`, in the order their first video comes.
fn items_of(videos: &[Video], members: &[usize], folder: &Path) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut item_at: HashMap<&OsStr, usize> = HashMap::new();
    for &video in members {
        let path = &videos[video].path;
        let relative = path.strip_prefix(folder).unwrap_or(path);
        let names: Vec<&OsStr> = relative
            .components()
            .filter_map(|component| match component {
                Component::Normal(name) => Some(name),
                _ => None,
            })
            .collect();
        let Some((&first, below)) = names.split_first() else {
            continue;
        };
        let at = *item_at.entry(first).or_insert_with(|| {
            let name = if below.is_empty() {
                Path::new(first).file_stem().unwrap_or(first)
            } else {
                first
            };
            items.push(Item {
                name: name.to_string_lossy().into_owned(),
                path: folder.join(first),
                folder: !below.is_empty(),
                direct: Vec::new(),
                videos: Vec::new(),
                has_season: false,
            });
            items.len() - 1
        });
        items[at].videos.push(video);
        match below {
            [] | [_] => items[at].direct.push(video),
            [child, ..] => items[at].has_season |= is_season_named(&child.to_string_lossy()),
        }
    }
    items
}

/// Whether the whole name, ignoring case, is `Specials`, or `Season`, `Series` or `S` and one to
/// four digits, with or without one space between (`specs/025-library-shelves.md`, Terms).
fn is_season_named(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name == "specials"
        || ["season", "series", "s"].iter().any(|word| {
            name.strip_prefix(word).is_some_and(|number| {
                let digits = number.strip_prefix(' ').unwrap_or(number);
                (1..=4).contains(&digits.len()) && digits.bytes().all(|byte| byte.is_ascii_digit())
            })
        })
}

/// A folder with a season folder, or one that directly holds two videos whose names give an
/// episode number (`specs/025-library-shelves.md`, Terms).
fn looks_like_a_series(item: &Item, videos: &[Video]) -> bool {
    item.has_season
        || item
            .direct
            .iter()
            .filter(|&&video| number::episode_number(&stem(&videos[video].path)).is_some())
            .count()
            >= 2
}

/// A loose video, or a folder that directly holds exactly one video and has no season folder.
fn is_film_shaped(item: &Item) -> bool {
    !item.folder || (item.direct.len() == 1 && !item.has_season)
}

/// The films of `items`, when there is an item and every one is film-shaped.
fn films_of(items: &[Item]) -> Option<Vec<Film>> {
    if items.is_empty() || !items.iter().all(is_film_shaped) {
        return None;
    }
    items
        .iter()
        .map(|item| {
            let &video = item.direct.first()?;
            Some(Film::named(&item.name, video))
        })
        .collect()
}

/// Sorts by title in natural order, then by year, a film without one first, then by path
/// (`specs/025-library-shelves.md, FR-9`).
fn sort_films(films: &mut [Film], videos: &[Video]) {
    films.sort_by(|a, b| {
        natural_cmp_ignoring_case(&a.title, &b.title)
            .then(a.year.cmp(&b.year))
            .then_with(|| compare_paths(&videos[a.video].path, &videos[b.video].path))
    });
}

/// The series of one episode that stands for `film` in the row
/// (`specs/025-library-shelves.md, FR-14`).
fn film_series(film: &Film, video: &Video) -> Series {
    let size = format_size(video.size);
    let meta = film
        .year
        .map_or_else(|| size.clone(), |year| year.to_string());
    Series {
        name: film.title.clone(),
        meta: meta.clone(),
        short_meta: meta,
        tint: film.tint,
        film: true,
        seasons: vec![Season {
            name: LOOSE_SEASON.to_owned(),
            episodes: vec![Episode {
                title: film.title.clone(),
                overline: None,
                number: None,
                meta: size,
                video: film.video,
            }],
        }],
    }
}

/// The folder's own name, or the path as given when it ends in no name, as `/` and `.` do.
fn root_name(root: &Path) -> String {
    root.file_name().map_or_else(
        || root.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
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
    fn each_roots_series_are_grouped_apart_from_the_others() {
        let videos = [
            video("/a", "/a/Zeta/Zeta - 01.mkv"),
            video("/b", "/b/Alpha/Alpha - 01.mkv"),
            video("/a", "/a/Beta/Beta - 01.mkv"),
        ];
        let shows = shelve(&roots(&["/a", "/b"]), &videos);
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
        assert_eq!(item.name, "Akira (1988)");
        assert!(!item.folder);
        assert_eq!(item.direct, [0]);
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
        assert_eq!(item.name, "Akira");
        assert!(item.folder);
        assert_eq!(item.direct, [0, 2]);
        assert!(!item.has_season);
    }

    #[test]
    fn a_season_named_folder_that_holds_a_video_gives_the_item_a_season() {
        let item = only_item("/r", &["/r/Show/Season 1/Show - 01.mkv"]);
        assert!(item.has_season);
        assert!(item.direct.is_empty());
    }

    #[test]
    fn a_season_named_folder_below_another_folder_gives_no_season() {
        let item = only_item("/r", &["/r/Film/Extras/Season 1/Making of.mkv"]);
        assert!(!item.has_season);
    }

    #[test]
    fn items_come_in_the_order_of_their_first_video_one_for_each_name() {
        let found = items("/r", &["/r/B/b.mkv", "/r/a.mkv", "/r/B/c.mkv"]);
        let names: Vec<&str> = found.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, ["B", "a"]);
        assert_eq!(found[0].direct, [0, 2]);
        assert_eq!(found[1].direct, [1]);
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
    fn an_item_holds_every_video_below_it_and_has_its_own_path() {
        let folder = only_item(
            "/r",
            &[
                "/r/Show/a.mkv",
                "/r/Show/Season 1/b.mkv",
                "/r/Show/Extras/c.mkv",
            ],
        );
        assert_eq!(folder.videos, [0, 1, 2]);
        assert_eq!(folder.direct, [0]);
        assert_eq!(folder.path, Path::new("/r/Show"));
        let loose = only_item("/r", &["/r/Akira.mkv"]);
        assert_eq!(loose.videos, [0]);
        assert_eq!(loose.path, Path::new("/r/Akira.mkv"));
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
}
