//! The shelves of a library: named groups of series or films, read from its folders.

use std::ops::Range;
use std::path::{Path, PathBuf};

use super::{Film, Shows, group};
use crate::library::Video;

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

/// Groups `videos` into one series shelf for each of `roots`, in the order of `roots`.
///
/// A video belongs to the longest root its path starts with, or else to the first root
/// (`specs/025-library-shelves.md, FR-3`). Every episode's `video` indexes `videos`. Without a
/// root there is nothing to shelve, so the result is empty.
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
        let own_videos: Vec<Video> = members.iter().map(|&index| videos[index].clone()).collect();
        let mut grouped = group(root, &own_videos);
        for episode in grouped
            .series
            .iter_mut()
            .flat_map(|series| &mut series.seasons)
            .flat_map(|season| &mut season.episodes)
        {
            episode.video = members[episode.video];
        }
        let first_series = shows.series.len();
        shows.series.append(&mut grouped.series);
        shows.shelves.push(Shelf {
            name: root_name(root),
            items: first_series..shows.series.len(),
            kind: ShelfKind::Series,
        });
    }
    shows
}

fn root_of(roots: &[PathBuf], path: &Path) -> Option<usize> {
    roots
        .iter()
        .enumerate()
        .filter(|(_, root)| path.starts_with(root))
        .max_by_key(|(_, root)| root.components().count())
        .map(|(index, _)| index)
        .or_else(|| (!roots.is_empty()).then_some(0))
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
            video("/b", "/b/Bleach/Bleach - 01.mkv"),
            video("/a", "/a/Gantz/Gantz - 01.mkv"),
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
}
