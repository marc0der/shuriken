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
    fn name(&self) -> &'static str {
        match self {
            Self::Series => "series",
            Self::Films(_) => "films",
        }
    }
}

/// One line of the session report: its label, its fields in order, and the keys whose values it
/// always writes in double quotes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportLine {
    pub label: &'static str,
    pub fields: Vec<(&'static str, String)>,
    pub quoted: &'static [&'static str],
}

/// Groups `videos` into shelves, and the shelves' items into the list of series.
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
    /// The shelf that holds the series at index `series`, if any.
    #[must_use]
    pub fn shelf_of(&self, series: usize) -> Option<&Shelf> {
        self.shelves
            .iter()
            .find(|shelf| shelf.items.contains(&series))
    }

    /// The counts the header shows after the media folder, such as ` · 30 series · 1 film`.
    ///
    /// A film series counts as a film, and any other series as a series. The films part is left out
    /// without films, and the series part with films and no series
    /// (`specs/025-library-shelves.md, FR-16`).
    #[must_use]
    pub(crate) fn count_label(&self) -> String {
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
    pub(crate) fn report_lines(&self, roots: usize) -> Vec<ReportLine> {
        let (series, films) = self.series_and_film_counts();
        let library = ReportLine {
            label: "library",
            fields: vec![
                ("roots", roots.to_string()),
                ("shelves", self.shelves.len().to_string()),
                ("series", series.to_string()),
                ("films", films.to_string()),
            ],
            quoted: &[],
        };
        let shelves = self.shelves.iter().map(|shelf| ReportLine {
            label: "shelf",
            fields: vec![
                ("name", shelf.name.clone()),
                ("kind", shelf.kind.name().to_owned()),
                ("items", shelf.items.len().to_string()),
            ],
            quoted: &[],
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
#[derive(Debug)]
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
    let items = items_of(videos, &members, root);
    if !are_shelves(videos, &items) {
        return vec![Source::of_root(root, members)];
    }
    let mut sources = Vec::new();
    let mut loose_videos = Vec::new();
    for item in items {
        match item {
            Item::Loose { video, .. } => loose_videos.push(video),
            Item::Folder {
                name, path, videos, ..
            } => sources.push(Source {
                name,
                folder: path,
                videos,
            }),
        }
    }
    sources.sort_by(|a, b| natural_cmp_ignoring_case(&a.name, &b.name));
    if !loose_videos.is_empty() {
        sources.push(Source::of_root(root, loose_videos));
    }
    sources
}

/// Whether the folders among a root's `items` are shelves: there is one, none looks like a
/// series, and one would be a series shelf.
fn are_shelves(videos: &[Video], items: &[Item]) -> bool {
    let folders = || {
        items.iter().filter_map(|item| match item {
            Item::Folder {
                path,
                videos: below,
                ..
            } => Some((item, path, below)),
            Item::Loose { .. } => None,
        })
    };
    folders().next().is_some()
        && !folders().any(|(folder, _, _)| looks_like_a_series(folder, videos))
        && folders().any(|(_, path, below)| films_of(&items_of(videos, below, path)).is_none())
}

/// Adds the shelf read from `source`, and its items to the list of series.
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
///
/// The `name` is a film's source name: a loose video's name without its extension, or the
/// folder's name.
#[derive(Debug)]
enum Item {
    Loose {
        name: String,
        video: usize,
    },
    Folder {
        name: String,
        path: PathBuf,
        /// The videos directly inside the folder.
        direct: Vec<usize>,
        /// Every video below the folder.
        videos: Vec<usize>,
        /// A season-named folder directly inside the folder holds a video.
        has_season: bool,
    },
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
            items.push(if below.is_empty() {
                let name = Path::new(first).file_stem().unwrap_or(first);
                Item::Loose {
                    name: name.to_string_lossy().into_owned(),
                    video,
                }
            } else {
                Item::Folder {
                    name: first.to_string_lossy().into_owned(),
                    path: folder.join(first),
                    direct: Vec::new(),
                    videos: Vec::new(),
                    has_season: false,
                }
            });
            items.len() - 1
        });
        if let Item::Folder {
            direct,
            videos: below_videos,
            has_season,
            ..
        } = &mut items[at]
        {
            below_videos.push(video);
            match below {
                [] | [_] => direct.push(video),
                [child, ..] => *has_season |= is_season_named(&child.to_string_lossy()),
            }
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
    match item {
        Item::Loose { .. } => false,
        Item::Folder {
            direct, has_season, ..
        } => {
            *has_season
                || direct
                    .iter()
                    .filter(|&&video| number::episode_number(&stem(&videos[video].path)).is_some())
                    .count()
                    >= 2
        }
    }
}

/// A loose video, or a folder that directly holds exactly one video and has no season folder.
fn is_film_shaped(item: &Item) -> bool {
    match item {
        Item::Loose { .. } => true,
        Item::Folder {
            direct, has_season, ..
        } => direct.len() == 1 && !has_season,
    }
}

/// The films of `items`, when there is an item and every one is film-shaped.
fn films_of(items: &[Item]) -> Option<Vec<Film>> {
    if items.is_empty() || !items.iter().all(is_film_shaped) {
        return None;
    }
    items
        .iter()
        .map(|item| match item {
            Item::Loose { name, video } => Some(Film::named(name, *video)),
            Item::Folder { name, direct, .. } => Some(Film::named(name, *direct.first()?)),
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
mod tests;
