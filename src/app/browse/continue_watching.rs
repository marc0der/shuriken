//! The Continue watching row: which series and films it holds, and in what order
//! (`specs/026-home-screen.md`, FR-22).

use std::cmp::Reverse;

use crate::app::App;
use crate::app::next_up::{self, NextUp};
use crate::shows::Series;

impl App {
    /// The items of the Continue watching row, as indexes into `Shows::series`, newest played
    /// first.
    ///
    /// A series with a next up belongs, unless its next up wrapped to its first episode and is not
    /// unfinished; so does every unfinished film. An item takes its last-played time from its
    /// newest played episode, or from its film; the items without one come last, in series order.
    #[must_use]
    pub(in crate::app) fn continue_watching(&self) -> Vec<usize> {
        let Some(shows) = &self.shows else {
            return Vec::new();
        };
        let mut items: Vec<(usize, Option<u64>)> = shows
            .series
            .iter()
            .enumerate()
            .filter(|&(_, series)| self.belongs_in_the_row(series))
            .map(|(index, series)| (index, self.last_played_at(series)))
            .collect();
        // `None` is less than any time, so reversed it comes last; ties keep series order.
        items.sort_by_key(|&(_, stamp)| Reverse(stamp));
        items.into_iter().map(|(index, _)| index).collect()
    }

    fn belongs_in_the_row(&self, series: &Series) -> bool {
        if series.film {
            return self
                .film_entry(series)
                .is_some_and(|entry| entry.position.is_some());
        }
        let entry_of = |video| self.progress_of(video);
        let Some(next_up) = next_up::next_up(series, entry_of) else {
            return false;
        };
        !next_up::wrapped(series, entry_of) || self.is_unfinished(series, next_up)
    }

    fn is_unfinished(&self, series: &Series, episode: NextUp) -> bool {
        series
            .seasons
            .get(episode.season)
            .and_then(|season| season.episodes.get(episode.episode))
            .and_then(|found| self.progress_of(found.video))
            .is_some_and(|entry| entry.position.is_some())
    }

    fn last_played_at(&self, series: &Series) -> Option<u64> {
        if series.film {
            return self.film_entry(series)?.last_played;
        }
        next_up::newest_stamp(series, |video| self.progress_of(video))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::app::tests::video;
    use crate::progress::{Entry, Store};

    const A_1: &str = "Anime/A/A - 01.mkv";
    const A_2: &str = "Anime/A/A - 02.mkv";
    const A_3: &str = "Anime/A/A - 03.mkv";
    const B_1: &str = "Anime/B/B - 01.mkv";
    const AKIRA: &str = "Films/Akira (1988).mkv";
    const TOTORO: &str = "Films/Totoro (1988).mkv";
    const D_1: &str = "TV Shows/D/D - 01.mkv";

    /// The series `A` (index 0, three episodes), `B` (1), the films Akira (2) and Totoro (3), and
    /// the series `D` (4), each in a shelf of its own, scanned over the progress `entries`.
    fn library(entries: &[(&str, Entry)]) -> App {
        let mut store = Store::default();
        for (key, entry) in entries {
            *store.entry_mut(key) = entry.clone();
        }
        let mut app = App::new(Path::new("/media"), None);
        app.set_progress(store);
        app.finish_scan(
            [
                A_1,
                A_2,
                A_3,
                B_1,
                "Anime/B/B - 02.mkv",
                AKIRA,
                TOTORO,
                D_1,
                "TV Shows/D/D - 02.mkv",
            ]
            .map(video)
            .to_vec(),
        );
        let names: Vec<&str> = app
            .shows()
            .unwrap()
            .series
            .iter()
            .map(|series| series.name.as_str())
            .collect();
        assert_eq!(names, ["A", "B", "Akira", "Totoro", "D"]);
        app
    }

    fn played(stamp: u64) -> Entry {
        Entry {
            last_played: Some(stamp),
            ..Entry::default()
        }
    }

    fn watched(stamp: u64) -> Entry {
        Entry {
            watched: true,
            ..played(stamp)
        }
    }

    fn unfinished(stamp: u64) -> Entry {
        Entry {
            position: Some(300),
            duration: Some(1200),
            ..played(stamp)
        }
    }

    #[test]
    fn a_library_without_progress_has_nothing_to_continue() {
        assert_eq!(library(&[]).continue_watching(), Vec::<usize>::new());
    }

    #[test]
    fn an_app_that_has_not_scanned_has_nothing_to_continue() {
        let app = App::new(Path::new("/media"), None);

        assert_eq!(app.continue_watching(), Vec::<usize>::new());
    }

    #[test]
    fn the_series_under_way_come_newest_played_first() {
        let app = library(&[(A_1, played(5)), (B_1, played(9)), (D_1, played(7))]);

        assert_eq!(app.continue_watching(), [1, 4, 0]);
    }

    #[test]
    fn a_series_is_as_new_as_its_newest_played_episode() {
        let app = library(&[(A_1, played(3)), (A_3, played(10)), (B_1, played(8))]);

        assert_eq!(app.continue_watching(), [0, 1]);
    }

    #[test]
    fn a_series_stays_while_its_last_played_is_not_its_last_episode() {
        let app = library(&[(A_1, watched(1)), (A_2, watched(2))]);

        assert_eq!(app.continue_watching(), [0]);
    }

    #[test]
    fn a_series_whose_last_episode_is_watched_leaves_the_row() {
        let app = library(&[(A_1, watched(1)), (A_2, watched(2)), (A_3, watched(3))]);

        assert_eq!(app.continue_watching(), Vec::<usize>::new());
    }

    #[test]
    fn a_series_whose_last_episode_is_watched_leaves_the_row_with_an_episode_unwatched() {
        let app = library(&[(A_1, played(1)), (A_3, watched(3))]);

        assert_eq!(app.continue_watching(), Vec::<usize>::new());
    }

    #[test]
    fn a_series_whose_next_up_wrapped_to_an_unfinished_first_episode_stays() {
        let first = Entry {
            position: Some(300),
            ..Entry::default()
        };
        let app = library(&[(A_1, first), (A_2, watched(2)), (A_3, watched(3))]);

        assert_eq!(app.continue_watching(), [0]);
    }

    #[test]
    fn a_series_whose_last_episode_is_unfinished_stays() {
        let app = library(&[(A_3, unfinished(3))]);

        assert_eq!(app.continue_watching(), [0]);
    }

    #[test]
    fn a_rewatch_stopped_partway_brings_a_finished_series_back() {
        let app = library(&[(A_1, unfinished(9)), (A_2, watched(2)), (A_3, watched(3))]);

        assert_eq!(app.continue_watching(), [0]);
    }

    #[test]
    fn progress_for_episodes_the_scan_did_not_find_gives_no_item() {
        let app = library(&[("Anime/A/A - 99.mkv", played(9))]);

        assert_eq!(app.continue_watching(), Vec::<usize>::new());
    }

    #[test]
    fn an_unfinished_film_belongs_and_a_watched_or_merely_played_one_does_not() {
        let app = library(&[(AKIRA, unfinished(4)), (TOTORO, watched(6))]);
        let merely_played = library(&[(AKIRA, played(4))]);

        assert_eq!(app.continue_watching(), [2]);
        assert_eq!(merely_played.continue_watching(), Vec::<usize>::new());
    }

    #[test]
    fn a_film_that_is_watched_and_unfinished_belongs() {
        let rewatch = Entry {
            watched: true,
            ..unfinished(4)
        };

        assert_eq!(library(&[(TOTORO, rewatch)]).continue_watching(), [3]);
    }

    #[test]
    fn a_film_takes_its_own_time_among_the_series() {
        let app = library(&[
            (A_1, played(5)),
            (AKIRA, unfinished(8)),
            (TOTORO, unfinished(2)),
            (B_1, played(6)),
        ]);

        assert_eq!(app.continue_watching(), [2, 1, 0, 3]);
    }

    #[test]
    fn items_without_a_time_come_last_in_series_order() {
        let marked = Entry {
            watched: true,
            ..Entry::default()
        };
        let no_time = Entry {
            position: Some(300),
            ..Entry::default()
        };
        let app = library(&[
            (D_1, played(2)),
            (TOTORO, no_time),
            (A_1, marked),
            (B_1, played(4)),
        ]);

        assert_eq!(app.continue_watching(), [1, 4, 0, 3]);
    }
}
