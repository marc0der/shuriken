//! Which episode of a series the browse screen puts you on (`specs/007-watch-progress.md`, FR-9).

use crate::progress::Entry;
use crate::shows::{LOOSE_SEASON, Series};

const UP_NEXT: &str = "Up next";
const SEASON_WORD: &str = "Season";

/// An episode of a series: indexes into `Series::seasons` and `Season::episodes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextUp {
    pub season: usize,
    pub episode: usize,
}

/// The series' next-up episode. `entry_of` gives the store's entry for an episode's `video`.
/// Only episodes the scan found count, so a last played that is missing gives way to the newest
/// one that is found.
#[must_use]
pub fn next_up<'a>(
    series: &Series,
    entry_of: impl Fn(usize) -> Option<&'a Entry>,
) -> Option<NextUp> {
    let places = places(series);
    let (last_played, entry, _) = newest_played(&places, &entry_of)?;
    let follows_last_played = entry.watched && entry.position.is_none();
    let next = if follows_last_played {
        (last_played + 1) % places.len()
    } else {
        last_played
    };
    Some(places[next].0)
}

/// The newest `last_played` among the series' episodes that the scan found.
#[must_use]
pub fn newest_stamp<'a>(
    series: &Series,
    entry_of: impl Fn(usize) -> Option<&'a Entry>,
) -> Option<u64> {
    newest_played(&places(series), &entry_of).map(|(_, _, stamp)| stamp)
}

/// The tile label of a series' next up (`specs/007-watch-progress.md`, FR-13): `S<s>, E<e>`,
/// `E<e>` alone in the `Episodes` season of a series with other seasons, or `Up next` when the
/// episode has no number.
#[must_use]
pub fn next_up_label(series: &Series, next_up: NextUp) -> String {
    let season = series.seasons.get(next_up.season);
    let number = season
        .and_then(|season| season.episodes.get(next_up.episode))
        .and_then(|episode| episode.number);
    let (Some(season), Some(number)) = (season, number) else {
        return UP_NEXT.to_owned();
    };
    if season.name == LOOSE_SEASON && series.seasons.len() > 1 {
        return format!("E{number}");
    }
    let season_number = named_season_number(&season.name).unwrap_or(next_up.season + 1);
    format!("S{season_number}, E{number}")
}

/// `<n>` of a season named `Season <n>`, ignoring case.
fn named_season_number(name: &str) -> Option<usize> {
    let (word, rest) = name.split_at_checked(SEASON_WORD.len())?;
    if !word.eq_ignore_ascii_case(SEASON_WORD) || !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let digits = rest.trim_start();
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Every episode in the grid's order, season by season, with its video.
fn places(series: &Series) -> Vec<(NextUp, usize)> {
    series
        .seasons
        .iter()
        .enumerate()
        .flat_map(|(season, season_episodes)| {
            season_episodes
                .episodes
                .iter()
                .enumerate()
                .map(move |(episode, found)| (NextUp { season, episode }, found.video))
        })
        .collect()
}

/// The episode with the newest `last_played`: its index in `places`, its entry and its stamp.
fn newest_played<'a>(
    places: &[(NextUp, usize)],
    entry_of: &impl Fn(usize) -> Option<&'a Entry>,
) -> Option<(usize, &'a Entry, u64)> {
    places
        .iter()
        .enumerate()
        .filter_map(|(index, &(_, video))| {
            let entry = entry_of(video)?;
            Some((index, entry, entry.last_played?))
        })
        .max_by_key(|&(_, _, stamp)| stamp)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::shows::{Episode, Season};

    /// A series whose seasons hold the given videos. The video numbers are not the episodes'
    /// places, so a lookup by place instead of by video finds nothing.
    fn series(seasons: &[&[usize]]) -> Series {
        series_of(
            seasons
                .iter()
                .enumerate()
                .map(|(index, videos)| Season {
                    name: format!("Season {}", index + 1),
                    episodes: videos.iter().map(|&video| episode(video, None)).collect(),
                })
                .collect(),
        )
    }

    /// A series of seasons with the given names, each holding episodes with the given numbers.
    fn named_series(seasons: &[(&str, &[Option<u32>])]) -> Series {
        series_of(
            seasons
                .iter()
                .map(|&(name, numbers)| Season {
                    name: name.to_owned(),
                    episodes: numbers
                        .iter()
                        .enumerate()
                        .map(|(video, &number)| episode(video, number))
                        .collect(),
                })
                .collect(),
        )
    }

    fn series_of(seasons: Vec<Season>) -> Series {
        Series {
            name: "Show".to_owned(),
            meta: String::new(),
            short_meta: String::new(),
            tint: 0,
            seasons,
        }
    }

    fn episode(video: usize, number: Option<u32>) -> Episode {
        Episode {
            title: format!("Episode {video}"),
            overline: None,
            number,
            meta: String::new(),
            video,
        }
    }

    fn two_seasons() -> Series {
        series(&[&[10, 11, 12], &[20, 21]])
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

    fn unfinished(position: u32, entry: Entry) -> Entry {
        Entry {
            position: Some(position),
            ..entry
        }
    }

    fn next_of(series: &Series, entries: &[(usize, Entry)]) -> Option<NextUp> {
        let entries: HashMap<usize, Entry> = entries.iter().cloned().collect();
        next_up(series, |video| entries.get(&video))
    }

    fn newest_of(series: &Series, entries: &[(usize, Entry)]) -> Option<u64> {
        let entries: HashMap<usize, Entry> = entries.iter().cloned().collect();
        newest_stamp(series, |video| entries.get(&video))
    }

    fn at(season: usize, episode: usize) -> Option<NextUp> {
        Some(NextUp { season, episode })
    }

    #[test]
    fn a_series_with_no_entries_has_no_next_up() {
        assert_eq!(next_of(&two_seasons(), &[]), None);
    }

    #[test]
    fn entries_without_a_stamp_leave_the_series_with_no_next_up() {
        let entries = [
            (11, Entry::default()),
            (12, unfinished(300, Entry::default())),
            (
                20,
                Entry {
                    watched: true,
                    ..Entry::default()
                },
            ),
        ];

        assert_eq!(next_of(&two_seasons(), &entries), None);
    }

    #[test]
    fn an_unfinished_last_played_is_next_up() {
        let entries = [(10, watched(1)), (11, unfinished(300, played(2)))];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 1));
    }

    #[test]
    fn a_last_played_that_is_not_watched_is_next_up_without_a_position() {
        let entries = [(10, watched(1)), (11, played(2))];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 1));
    }

    #[test]
    fn a_watched_and_unfinished_last_played_is_next_up() {
        let entries = [(11, unfinished(300, watched(2)))];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 1));
    }

    #[test]
    fn a_watched_last_played_mid_season_gives_the_episode_after_it() {
        let entries = [(10, watched(1)), (11, watched(2))];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 2));
    }

    #[test]
    fn a_watched_last_played_at_a_seasons_end_gives_the_next_seasons_first_episode() {
        let entries = [(11, watched(1)), (12, watched(2))];

        assert_eq!(next_of(&two_seasons(), &entries), at(1, 0));
    }

    #[test]
    fn a_watched_last_played_at_the_series_end_wraps_to_the_first_episode() {
        let entries = [(10, watched(1)), (20, watched(2)), (21, watched(3))];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 0));
    }

    #[test]
    fn a_watched_one_episode_series_gives_its_only_episode() {
        assert_eq!(next_of(&series(&[&[7]]), &[(7, watched(1))]), at(0, 0));
    }

    #[test]
    fn the_newest_stamp_is_last_played_wherever_it_lies() {
        let entries = [(21, watched(1)), (11, watched(3)), (12, watched(2))];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 2));
    }

    #[test]
    fn a_last_played_that_the_scan_did_not_find_gives_way_to_the_newest_found() {
        let entries = [(10, watched(1)), (99, watched(5))];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 1));
    }

    #[test]
    fn progress_only_for_missing_episodes_leaves_the_series_with_no_next_up() {
        let entries = [(98, watched(4)), (99, unfinished(300, played(5)))];

        assert_eq!(next_of(&two_seasons(), &entries), None);
    }

    #[test]
    fn no_stamps_give_no_newest_stamp() {
        let entries = [
            (11, Entry::default()),
            (12, unfinished(300, Entry::default())),
        ];

        assert_eq!(newest_of(&two_seasons(), &entries), None);
    }

    #[test]
    fn the_newest_stamp_is_the_largest_among_the_series_episodes() {
        let entries = [(21, played(7)), (10, watched(9)), (12, played(3))];

        assert_eq!(newest_of(&two_seasons(), &entries), Some(9));
    }

    #[test]
    fn the_newest_stamp_ignores_episodes_the_scan_did_not_find() {
        let entries = [(10, played(2)), (99, played(50))];

        assert_eq!(newest_of(&two_seasons(), &entries), Some(2));
    }

    fn label_of(series: &Series, season: usize, episode: usize) -> String {
        next_up_label(series, NextUp { season, episode })
    }

    #[test]
    fn the_label_of_a_season_n_season_gives_n_without_leading_zeros() {
        let series = named_series(&[
            ("Season 01", &[Some(1)]),
            ("Season 02", &[Some(5), Some(6)]),
        ]);

        assert_eq!(label_of(&series, 1, 1), "S2, E6");
        assert_eq!(label_of(&series, 0, 0), "S1, E1");
    }

    #[test]
    fn the_season_word_is_read_ignoring_case_and_the_number_not_the_place() {
        let series = named_series(&[("SEASON 3", &[Some(2)]), ("season 12", &[Some(9)])]);

        assert_eq!(label_of(&series, 0, 0), "S3, E2");
        assert_eq!(label_of(&series, 1, 0), "S12, E9");
    }

    #[test]
    fn a_season_with_another_name_gives_its_place_in_the_series_from_one() {
        let series = named_series(&[
            ("Season 1", &[Some(1)]),
            ("Final Season", &[Some(4)]),
            ("Season 2 Extras", &[Some(8)]),
            ("Season", &[Some(3)]),
            ("Season X", &[Some(2)]),
            ("Season +4", &[Some(7)]),
            ("Season 99999999999999999999999", &[Some(6)]),
            ("Seasons 5", &[Some(5)]),
            ("Season5", &[Some(9)]),
        ]);

        let labels: Vec<String> = (1..9).map(|season| label_of(&series, season, 0)).collect();

        assert_eq!(
            labels,
            [
                "S2, E4", "S3, E8", "S4, E3", "S5, E2", "S6, E7", "S7, E6", "S8, E5", "S9, E9"
            ]
        );
    }

    #[test]
    fn a_season_name_with_a_multibyte_letter_across_its_sixth_byte_gives_its_place() {
        let series = named_series(&[("Seasoö 1", &[Some(3)])]);

        assert_eq!(label_of(&series, 0, 0), "S1, E3");
    }

    #[test]
    fn the_episodes_season_of_a_series_with_other_seasons_gives_the_episode_alone() {
        let series = named_series(&[("Episodes", &[Some(1), Some(12)]), ("Season 1", &[Some(1)])]);

        assert_eq!(label_of(&series, 0, 1), "E12");
        assert_eq!(label_of(&series, 1, 0), "S1, E1");
    }

    #[test]
    fn the_episodes_season_of_a_one_season_series_still_gives_season_one() {
        let series = named_series(&[("Episodes", &[Some(4), Some(5)])]);

        assert_eq!(label_of(&series, 0, 1), "S1, E5");
    }

    #[test]
    fn a_one_season_series_gives_its_season_and_episode() {
        let series = named_series(&[("Season 3", &[Some(7)])]);

        assert_eq!(label_of(&series, 0, 0), "S3, E7");
    }

    #[test]
    fn an_episode_without_a_number_gives_up_next_in_every_kind_of_season() {
        let series = named_series(&[
            ("Episodes", &[None]),
            ("Season 2", &[None]),
            ("Bonus", &[Some(1), None]),
        ]);

        assert_eq!(label_of(&series, 0, 0), "Up next");
        assert_eq!(label_of(&series, 1, 0), "Up next");
        assert_eq!(label_of(&series, 2, 1), "Up next");
    }

    #[test]
    fn a_next_up_outside_the_series_gives_up_next() {
        let series = named_series(&[("Season 1", &[Some(1)])]);

        assert_eq!(label_of(&series, 0, 1), "Up next");
        assert_eq!(label_of(&series, 1, 0), "Up next");
    }
}
