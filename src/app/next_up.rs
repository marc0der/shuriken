//! Which episode of a series the browse screen puts you on (`specs/007-watch-progress.md`, FR-9).

use crate::progress::Entry;
use crate::shows::Series;

const UP_NEXT: &str = "Up next";
const WATCHED: &str = "Watched";
const SEASON_WORD: &str = "Season";

/// An episode of a series: indexes into `Series::seasons` and `Season::episodes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextUp {
    pub season: usize,
    pub episode: usize,
}

/// The series' next-up episode. `entry_of` gives the store's entry for an episode's `video`.
/// Only episodes the scan found count, so a last played that is missing gives way to the newest
/// one that is found, or, when no found episode has a last-played time, to the last one with
/// progress in series order. Movies has none (FR-14).
#[must_use]
pub fn next_up<'a>(
    series: &Series,
    entry_of: impl Fn(usize) -> Option<&'a Entry>,
) -> Option<NextUp> {
    if series.movies {
        return None;
    }
    let places = places(series);
    let (last_played, entry) = newest_played(&places, &entry_of)
        .map(|(index, entry, _)| (index, entry))
        .or_else(|| last_with_progress(&places, &entry_of))?;
    let follows_last_played = entry.watched && entry.position.is_none();
    let next = if follows_last_played {
        (last_played + 1) % places.len()
    } else {
        last_played
    };
    Some(places[next].0)
}

/// Whether marking `marked` watched by hand makes it the series' last played
/// (`specs/007-watch-progress.md`, FR-16): when the series has no next up, or when `marked` is
/// next up or comes after it in series order.
#[must_use]
pub fn mark_moves_last_played<'a>(
    series: &Series,
    marked: NextUp,
    entry_of: impl Fn(usize) -> Option<&'a Entry>,
) -> bool {
    let Some(next_up) = next_up(series, &entry_of) else {
        return true;
    };
    let places = places(series);
    let index_of = |wanted: NextUp| places.iter().position(|&(place, _)| place == wanted);
    index_of(marked)
        .zip(index_of(next_up))
        .is_some_and(|(marked, next_up)| marked >= next_up)
}

/// The newest `last_played` among the series' episodes that the scan found.
#[must_use]
pub fn newest_stamp<'a>(
    series: &Series,
    entry_of: impl Fn(usize) -> Option<&'a Entry>,
) -> Option<u64> {
    newest_played(&places(series), &entry_of).map(|(_, _, stamp)| stamp)
}

/// The tile label of a series' next up (`specs/007-watch-progress.md`, FR-13): `S1, E<e>` in a
/// series with one season; in a series with several, `S<n>, E<e>` in a season named `Season <n>`
/// and `E<e>` alone in any other; `Up next` when the episode has no number.
#[must_use]
pub fn next_up_label(series: &Series, next_up: NextUp) -> String {
    let season = series.seasons.get(next_up.season);
    let number = season
        .and_then(|season| season.episodes.get(next_up.episode))
        .and_then(|episode| episode.number);
    let (Some(season), Some(number)) = (season, number) else {
        return UP_NEXT.to_owned();
    };
    if series.seasons.len() == 1 {
        return format!("S1, E{number}");
    }
    match named_season_number(&season.name) {
        Some(season_number) => format!("S{season_number}, E{number}"),
        None => format!("E{number}"),
    }
}

/// What a series tile shows in place of its short meta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileLabel {
    pub text: String,
    /// Whether a check icon goes before `text`: for `Watched`, and for a watched film's runtime.
    pub check: bool,
}

impl TileLabel {
    fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            check: false,
        }
    }

    fn checked(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            check: true,
        }
    }

    fn watched() -> Self {
        Self::checked(WATCHED)
    }
}

/// The label of a series tile (`specs/007-watch-progress.md`, FR-13, FR-14). Movies shows its
/// short meta. A series of one episode, a film, shows its runtime and progress, or nothing. Any
/// other shows `Watched` when every episode is watched and next up is not unfinished, else its
/// next up's label, else its short meta.
#[must_use]
pub fn tile_label<'a>(series: &Series, entry_of: impl Fn(usize) -> Option<&'a Entry>) -> TileLabel {
    if series.movies {
        return TileLabel::text(&series.short_meta);
    }
    let places = places(series);
    if let [(_, video)] = places[..] {
        return film_label(entry_of(video));
    }
    let next_up = next_up(series, &entry_of);
    let every_episode_watched = !places.is_empty()
        && places
            .iter()
            .all(|&(_, video)| entry_of(video).is_some_and(|entry| entry.watched));
    let next_up_unfinished = next_up
        .and_then(|next_up| places.iter().find(|&&(place, _)| place == next_up))
        .and_then(|&(_, video)| entry_of(video))
        .is_some_and(|entry| entry.position.is_some());
    if every_episode_watched && !next_up_unfinished {
        return TileLabel::watched();
    }
    match next_up {
        Some(next_up) => TileLabel::text(next_up_label(series, next_up)),
        None => TileLabel::text(&series.short_meta),
    }
}

/// A film's label by its progress (FR-14): `<runtime> · <m>m left` when it is unfinished, a
/// check and `<runtime>` when it is watched, `<runtime>` when it has played, and nothing when it
/// never played. Without a runtime, a watched film shows a check and `Watched`, any other nothing.
fn film_label(entry: Option<&Entry>) -> TileLabel {
    let Some(entry) = entry else {
        return TileLabel::text("");
    };
    let Some(runtime) = entry.duration.map(runtime_label) else {
        return if entry.watched {
            TileLabel::watched()
        } else {
            TileLabel::text("")
        };
    };
    if let Some(minutes) = minutes_left(entry) {
        TileLabel::text(format!("{runtime} · {minutes}m left"))
    } else if entry.watched {
        TileLabel::checked(runtime)
    } else {
        TileLabel::text(runtime)
    }
}

/// A runtime of `seconds`, rounded down to whole minutes: `<h>:<mm>` from one hour up, else
/// `<m> min` (FR-14).
fn runtime_label(seconds: u32) -> String {
    let minutes = seconds / 60;
    if seconds >= 3600 {
        format!("{}:{:02}", minutes / 60, minutes % 60)
    } else {
        format!("{minutes} min")
    }
}

/// The minutes from the saved position to the end, rounded up. `None` without a position, without
/// a duration, or when the position is not before the duration.
fn minutes_left(entry: &Entry) -> Option<u32> {
    let seconds_left = entry.duration?.checked_sub(entry.position?)?;
    (seconds_left > 0).then(|| seconds_left.div_ceil(60))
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

/// The last episode in `places` whose entry has progress: its index in `places` and its entry.
fn last_with_progress<'a>(
    places: &[(NextUp, usize)],
    entry_of: &impl Fn(usize) -> Option<&'a Entry>,
) -> Option<(usize, &'a Entry)> {
    places
        .iter()
        .enumerate()
        .rev()
        .find_map(|(index, &(_, video))| {
            entry_of(video)
                .filter(|entry| entry.has_progress())
                .map(|entry| (index, entry))
        })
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
            movies: false,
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

    fn marked() -> Entry {
        Entry {
            watched: true,
            ..Entry::default()
        }
    }

    #[test]
    fn a_movies_series_has_no_next_up() {
        let movies = Series {
            movies: true,
            ..two_seasons()
        };
        let entries = [(10, watched(1)), (11, unfinished(300, played(2)))];

        assert_eq!(next_of(&movies, &entries), None);
    }

    #[test]
    fn marks_without_a_last_played_time_give_the_episode_after_the_last_mark() {
        let entries = [(10, marked()), (11, marked()), (12, marked())];

        assert_eq!(next_of(&two_seasons(), &entries), at(1, 0));
    }

    #[test]
    fn the_last_mark_in_series_order_leads_whatever_the_order_of_the_entries() {
        let entries = [(20, marked()), (10, marked())];

        assert_eq!(next_of(&two_seasons(), &entries), at(1, 1));
    }

    #[test]
    fn an_unfinished_last_episode_with_progress_and_no_time_is_next_up() {
        let entries = [(10, marked()), (12, unfinished(300, Entry::default()))];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 2));
    }

    #[test]
    fn a_last_mark_without_a_time_at_the_series_end_wraps_to_the_first_episode() {
        assert_eq!(next_of(&two_seasons(), &[(21, marked())]), at(0, 0));
    }

    #[test]
    fn a_duration_alone_gives_no_next_up() {
        let duration_only = Entry {
            duration: Some(1440),
            ..Entry::default()
        };

        assert_eq!(next_of(&two_seasons(), &[(11, duration_only)]), None);
    }

    #[test]
    fn an_episode_after_the_last_mark_with_a_duration_alone_does_not_lead() {
        let duration_only = Entry {
            duration: Some(1440),
            ..Entry::default()
        };
        let entries = [(10, marked()), (20, duration_only)];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 1));
    }

    #[test]
    fn a_last_played_time_leads_over_a_later_mark_without_one() {
        let entries = [(10, watched(1)), (20, marked())];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 1));
    }

    #[test]
    fn marks_without_a_time_on_missing_episodes_give_the_series_no_next_up() {
        assert_eq!(next_of(&two_seasons(), &[(99, marked())]), None);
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

    fn mark_moves(series: &Series, marked: Option<NextUp>, entries: &[(usize, Entry)]) -> bool {
        let entries: HashMap<usize, Entry> = entries.iter().cloned().collect();
        mark_moves_last_played(series, marked.unwrap(), |video| entries.get(&video))
    }

    #[test]
    fn a_mark_in_a_series_with_no_next_up_moves_last_played() {
        let duration_only = Entry {
            duration: Some(1440),
            ..Entry::default()
        };
        let movies = Series {
            movies: true,
            ..two_seasons()
        };

        assert!(mark_moves(&two_seasons(), at(0, 1), &[]));
        assert!(mark_moves(&two_seasons(), at(0, 0), &[(11, duration_only)]));
        assert!(mark_moves(&movies, at(0, 0), &[(11, watched(1))]));
    }

    #[test]
    fn a_mark_before_next_up_does_not_move_last_played() {
        let entries = [(10, watched(1)), (20, unfinished(300, played(2)))];

        assert!(!mark_moves(&two_seasons(), at(0, 0), &entries));
        assert!(!mark_moves(&two_seasons(), at(0, 2), &entries));
    }

    #[test]
    fn a_mark_on_the_watched_last_played_before_next_up_does_not_move_it() {
        let entries = [(10, watched(3)), (20, unfinished(300, played(2)))];

        assert!(!mark_moves(&two_seasons(), at(0, 0), &entries));
    }

    #[test]
    fn a_mark_on_next_up_moves_last_played() {
        let entries = [(10, watched(3)), (20, unfinished(300, played(2)))];

        assert!(mark_moves(&two_seasons(), at(0, 1), &entries));
    }

    #[test]
    fn a_mark_after_next_up_moves_last_played() {
        let entries = [(11, unfinished(300, played(2))), (21, watched(1))];

        assert!(mark_moves(&two_seasons(), at(0, 2), &entries));
        assert!(mark_moves(&two_seasons(), at(1, 1), &entries));
    }

    #[test]
    fn a_mark_on_the_first_episode_after_a_wrap_moves_last_played() {
        let entries = [(21, watched(1))];

        assert!(mark_moves(&two_seasons(), at(0, 0), &entries));
        assert!(mark_moves(&two_seasons(), at(0, 1), &entries));
    }

    #[test]
    fn a_mark_before_a_next_up_found_without_a_last_played_time_does_not_move_it() {
        let entries = [(11, marked())];

        assert!(!mark_moves(&two_seasons(), at(0, 0), &entries));
        assert!(mark_moves(&two_seasons(), at(0, 2), &entries));
    }

    #[test]
    fn a_mark_while_the_last_played_is_missing_compares_with_next_up_of_the_found() {
        let entries = [(11, watched(1)), (99, watched(5))];

        assert!(!mark_moves(&two_seasons(), at(0, 0), &entries));
        assert!(mark_moves(&two_seasons(), at(0, 2), &entries));
        assert!(mark_moves(&two_seasons(), at(0, 0), &[(99, watched(5))]));
    }

    #[test]
    fn a_mark_of_an_episode_outside_the_series_does_not_move_last_played() {
        assert!(!mark_moves(&two_seasons(), at(2, 0), &[(10, watched(1))]));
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
    fn a_season_with_another_name_in_a_series_of_several_gives_the_episode_alone() {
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

        assert_eq!(labels, ["E4", "E8", "E3", "E2", "E7", "E6", "E5", "E9"]);
    }

    #[test]
    fn a_season_name_with_a_multibyte_letter_across_its_sixth_byte_gives_the_episode_alone() {
        let series = named_series(&[("Season 1", &[Some(1)]), ("Seasoö 2", &[Some(3)])]);

        assert_eq!(label_of(&series, 1, 0), "E3");
    }

    #[test]
    fn a_specials_season_after_three_seasons_gives_the_episode_alone() {
        let series = named_series(&[
            ("Season 1", &[Some(1)]),
            ("Season 2", &[Some(1)]),
            ("Season 3", &[Some(1)]),
            ("Specials", &[Some(2)]),
        ]);

        assert_eq!(label_of(&series, 3, 0), "E2");
        assert_eq!(label_of(&series, 2, 0), "S3, E1");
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
    fn a_one_season_series_gives_season_one_whatever_its_name() {
        let season_three = named_series(&[("Season 3", &[Some(7)])]);
        let specials = named_series(&[("Specials", &[Some(2)])]);

        assert_eq!(label_of(&season_three, 0, 0), "S1, E7");
        assert_eq!(label_of(&specials, 0, 0), "S1, E2");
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

    fn with_short_meta(series: Series, short_meta: &str) -> Series {
        Series {
            short_meta: short_meta.to_owned(),
            ..series
        }
    }

    fn tile_of(series: &Series, entries: &[(usize, Entry)]) -> (String, bool) {
        let entries: HashMap<usize, Entry> = entries.iter().cloned().collect();
        let label = tile_label(series, |video| entries.get(&video));
        (label.text, label.check)
    }

    fn label(text: &str) -> (String, bool) {
        (text.to_owned(), false)
    }

    fn watched_label() -> (String, bool) {
        ("Watched".to_owned(), true)
    }

    /// A series of one episode, video 7, with the short meta `1 episode`.
    fn film() -> Series {
        with_short_meta(series(&[&[7]]), "1 episode")
    }

    fn timed(position: Option<u32>, duration: Option<u32>, entry: Entry) -> Entry {
        Entry {
            position,
            duration,
            ..entry
        }
    }

    #[test]
    fn a_series_with_no_progress_shows_its_short_meta() {
        let series = with_short_meta(two_seasons(), "2 seasons");

        assert_eq!(tile_of(&series, &[]), label("2 seasons"));
    }

    #[test]
    fn a_series_with_a_next_up_shows_the_next_up_label() {
        let named = named_series(&[("Season 1", &[Some(1), Some(2), Some(3)])]);
        let series = with_short_meta(named, "3 episodes");
        let entries = [(0, watched(1)), (1, watched(2))];

        assert_eq!(tile_of(&series, &entries), label("S1, E3"));
    }

    #[test]
    fn an_unfinished_last_played_shows_its_own_label() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2)])]);
        let entries = [(0, watched(1)), (1, unfinished(300, played(2)))];

        assert_eq!(tile_of(&series, &entries), label("S1, E2"));
    }

    #[test]
    fn a_next_up_without_an_episode_number_shows_up_next() {
        let series = named_series(&[("Season 1", &[None, None])]);

        assert_eq!(tile_of(&series, &[(0, watched(1))]), label("Up next"));
    }

    #[test]
    fn a_fully_watched_series_shows_watched_with_a_check() {
        let entries = [
            (10, watched(1)),
            (11, watched(2)),
            (12, watched(3)),
            (20, watched(4)),
            (21, watched(5)),
        ];

        assert_eq!(tile_of(&two_seasons(), &entries), watched_label());
    }

    #[test]
    fn a_fully_watched_series_with_a_rewatch_stopped_partway_shows_its_next_up_label() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2), Some(3)])]);
        let entries = [
            (0, watched(1)),
            (2, watched(2)),
            (1, unfinished(300, watched(3))),
        ];

        assert_eq!(tile_of(&series, &entries), label("S1, E2"));
    }

    #[test]
    fn a_rewatch_stopped_partway_before_a_next_up_not_unfinished_leaves_watched() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2), Some(3)])]);
        let entries = [
            (1, unfinished(300, watched(1))),
            (0, watched(2)),
            (2, watched(3)),
        ];

        assert_eq!(tile_of(&series, &entries), watched_label());
    }

    #[test]
    fn a_tile_in_a_season_not_named_season_n_of_several_shows_the_episode_alone() {
        let season = |name: &str, videos: [usize; 2]| Season {
            name: name.to_owned(),
            episodes: vec![episode(videos[0], Some(1)), episode(videos[1], Some(2))],
        };
        let series = series_of(vec![
            season("Season 1", [10, 11]),
            season("Specials", [20, 21]),
        ]);
        let entries = [(10, watched(1)), (11, watched(2)), (20, watched(3))];

        assert_eq!(tile_of(&series, &entries), label("E2"));
    }

    #[test]
    fn a_tile_of_a_one_season_series_shows_season_one() {
        let series = named_series(&[("Season 4", &[Some(1), Some(2)])]);

        assert_eq!(tile_of(&series, &[(0, watched(1))]), label("S1, E2"));
    }

    #[test]
    fn a_movies_tile_keeps_its_short_meta() {
        let movies = |series: Series, short_meta| Series {
            movies: true,
            ..with_short_meta(series, short_meta)
        };
        let three_films = movies(
            named_series(&[("Episodes", &[None, Some(2), None])]),
            "3 films",
        );
        let one_film = movies(series(&[&[7]]), "1 film");
        let progress_cases = [
            vec![],
            vec![(1, timed(None, Some(5400), played(1)))],
            vec![(0, timed(None, Some(5400), watched(1)))],
            vec![(2, timed(Some(1200), Some(5400), played(1)))],
            vec![
                (0, watched(1)),
                (1, watched(2)),
                (2, unfinished(1200, watched(3))),
            ],
            vec![(0, watched(1)), (1, watched(2)), (2, watched(3))],
        ];

        for entries in progress_cases {
            assert_eq!(tile_of(&three_films, &entries), label("3 films"));
        }
        assert_eq!(
            tile_of(&one_film, &[(7, timed(None, Some(4890), watched(1)))]),
            label("1 film")
        );
    }

    #[test]
    fn a_series_whose_last_episode_is_watched_wraps_to_the_first_episode_not_watched() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2), Some(3)])]);

        assert_eq!(tile_of(&series, &[(2, watched(1))]), label("S1, E1"));
    }

    #[test]
    fn a_series_with_an_unwatched_episode_does_not_show_watched() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2)])]);
        let entries = [(0, watched(1)), (1, played(2))];

        assert_eq!(tile_of(&series, &entries), label("S1, E2"));
    }

    #[test]
    fn a_series_with_an_episode_missing_from_the_store_does_not_show_watched() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2)])]);

        assert_eq!(tile_of(&series, &[(0, watched(1))]), label("S1, E2"));
    }

    #[test]
    fn a_series_with_no_episodes_shows_its_short_meta_and_no_check() {
        let series = with_short_meta(series_of(Vec::new()), "0 episodes");

        assert_eq!(tile_of(&series, &[]), label("0 episodes"));
    }

    fn checked_label(text: &str) -> (String, bool) {
        (text.to_owned(), true)
    }

    #[test]
    fn a_film_never_played_shows_its_title_alone_not_its_short_meta() {
        assert_eq!(tile_of(&film(), &[]), label(""));
        assert_eq!(tile_of(&film(), &[(7, Entry::default())]), label(""));
    }

    #[test]
    fn an_unfinished_film_shows_its_runtime_and_the_minutes_left() {
        let entry = |position, duration| timed(Some(position), Some(duration), played(1));

        assert_eq!(
            tile_of(&film(), &[(7, entry(4200, 5540))]),
            label("1:32 \u{b7} 23m left")
        );
        assert_eq!(
            tile_of(&film(), &[(7, entry(600, 2700))]),
            label("45 min \u{b7} 35m left")
        );
    }

    #[test]
    fn an_unfinished_film_rounds_the_minutes_left_up() {
        let left = |position| {
            let entry = timed(Some(position), Some(5400), played(1));
            tile_of(&film(), &[(7, entry)])
        };

        assert_eq!(left(600), label("1:30 \u{b7} 80m left"));
        assert_eq!(left(601), label("1:30 \u{b7} 80m left"));
        assert_eq!(left(659), label("1:30 \u{b7} 80m left"));
        assert_eq!(left(660), label("1:30 \u{b7} 79m left"));
        assert_eq!(left(5399), label("1:30 \u{b7} 1m left"));
    }

    #[test]
    fn a_watched_film_shows_its_runtime_after_a_check() {
        let entry = timed(None, Some(4890), watched(1));

        assert_eq!(tile_of(&film(), &[(7, entry)]), checked_label("1:21"));
    }

    #[test]
    fn a_watched_and_unfinished_film_shows_the_minutes_left_without_a_check() {
        let entry = timed(Some(1200), Some(5400), watched(1));

        assert_eq!(
            tile_of(&film(), &[(7, entry)]),
            label("1:30 \u{b7} 70m left")
        );
    }

    #[test]
    fn a_played_film_neither_watched_nor_unfinished_shows_its_runtime_alone() {
        let entry = timed(None, Some(2700), played(1));

        assert_eq!(tile_of(&film(), &[(7, entry)]), label("45 min"));
    }

    #[test]
    fn a_watched_film_without_a_runtime_shows_watched_after_a_check() {
        assert_eq!(tile_of(&film(), &[(7, watched(1))]), watched_label());
    }

    #[test]
    fn a_film_without_a_runtime_that_is_not_watched_shows_its_title_alone() {
        let unfinished = timed(Some(600), None, played(1));

        assert_eq!(tile_of(&film(), &[(7, played(1))]), label(""));
        assert_eq!(tile_of(&film(), &[(7, unfinished)]), label(""));
    }

    #[test]
    fn a_film_with_its_position_at_or_past_its_runtime_shows_no_minutes_left() {
        let at_the_end = timed(Some(5400), Some(5400), played(1));
        let past_the_end = timed(Some(6000), Some(5400), watched(1));

        assert_eq!(tile_of(&film(), &[(7, at_the_end)]), label("1:30"));
        assert_eq!(
            tile_of(&film(), &[(7, past_the_end)]),
            checked_label("1:30")
        );
    }

    #[test]
    fn a_film_in_a_loose_season_never_shows_a_season_and_episode() {
        let series = with_short_meta(named_series(&[("Episodes", &[Some(1)])]), "1 episode");
        let entry = timed(None, Some(5400), played(1));

        assert_eq!(tile_of(&series, &[(0, played(1))]), label(""));
        assert_eq!(tile_of(&series, &[(0, entry)]), label("1:30"));
    }

    #[test]
    fn a_runtime_under_an_hour_shows_its_minutes_rounded_down() {
        assert_eq!(runtime_label(0), "0 min");
        assert_eq!(runtime_label(2759), "45 min");
        assert_eq!(runtime_label(3599), "59 min");
    }

    #[test]
    fn a_runtime_of_exactly_an_hour_shows_hours_and_minutes() {
        assert_eq!(runtime_label(3600), "1:00");
    }

    #[test]
    fn a_runtime_over_an_hour_shows_hours_and_two_digit_minutes_rounded_down() {
        assert_eq!(runtime_label(3659), "1:00");
        assert_eq!(runtime_label(3660), "1:01");
        assert_eq!(runtime_label(5540), "1:32");
        assert_eq!(runtime_label(10_790), "2:59");
        assert_eq!(runtime_label(36_000), "10:00");
    }
}
