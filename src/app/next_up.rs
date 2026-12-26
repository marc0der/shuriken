//! Which episode of a series the browse screen puts you on (`specs/007-watch-progress.md`, FR-9).

use crate::progress::Entry;
use crate::shows::Series;

const UP_NEXT: &str = "Up next";
const WATCHED: &str = "Watched";
const SEASON_WORD: &str = "Season";

/// An episode of a series: indexes into `Series::seasons` and `Season::episodes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct NextUp {
    pub season: usize,
    pub episode: usize,
}

/// The series' next-up episode. `entry_of` gives the store's entry for an episode's `video`.
/// Only episodes the scan found count, so a last played that is missing gives way to the newest
/// one that is found, or, when no found episode has a last-played time, to the last one with
/// progress in series order. A film series has none (`specs/025-library-shelves.md, FR-15`).
#[must_use]
pub(super) fn next_up<'a>(
    series: &Series,
    entry_of: impl Fn(usize) -> Option<&'a Entry>,
) -> Option<NextUp> {
    if series.film {
        return None;
    }
    let places = places(series);
    let (last_played, entry) = last_played(&places, &entry_of)?;
    let next = if next_up_follows(entry) {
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
pub(super) fn mark_moves_last_played<'a>(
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

/// Whether the series' next up wrapped to its first episode after its last
/// (`specs/007-watch-progress.md`, FR-9).
///
/// It did when the last played is the series' last episode, watched and not unfinished. A film
/// series has no next up, so it never wraps.
#[must_use]
pub(super) fn wrapped<'a>(series: &Series, entry_of: impl Fn(usize) -> Option<&'a Entry>) -> bool {
    if series.film {
        return false;
    }
    let places = places(series);
    last_played(&places, &entry_of)
        .is_some_and(|(index, entry)| index + 1 == places.len() && next_up_follows(entry))
}

/// The episode after `after` in series order, across seasons, with its video. `None` for the
/// series' last episode, for a place outside the series and in a film series, where its film has no next
/// episode (`specs/019-skip-hints.md`, Terms, 'Next episode').
#[must_use]
pub(super) fn episode_after(series: &Series, after: NextUp) -> Option<(NextUp, usize)> {
    if series.film {
        return None;
    }
    let places = places(series);
    let index = places.iter().position(|&(place, _)| place == after)?;
    places.get(index + 1).copied()
}

/// The newest `last_played` among the series' episodes that the scan found.
#[must_use]
pub(super) fn newest_stamp<'a>(
    series: &Series,
    entry_of: impl Fn(usize) -> Option<&'a Entry>,
) -> Option<u64> {
    newest_played(&places(series), &entry_of).map(|(_, _, stamp)| stamp)
}

/// The tile label of a series' next up (`specs/007-watch-progress.md`, FR-13): `S1, E<e>` in a
/// series with one season; in a series with several, `S<n>, E<e>` in a season named `Season <n>`
/// and `E<e>` alone in any other; `Up next` when the episode has no number.
#[must_use]
pub(super) fn next_up_label(series: &Series, next_up: NextUp) -> String {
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
pub(super) struct TileLabel {
    pub text: String,
    /// Whether a check icon goes before `text`: for `Watched` only.
    pub check: bool,
}

impl TileLabel {
    fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            check: false,
        }
    }

    fn watched() -> Self {
        Self {
            text: WATCHED.to_owned(),
            check: true,
        }
    }
}

/// The label of a series tile on a shelf row or in the shelf grid.
///
/// `specs/026-home-screen.md, FR-25`: a film series shows its short meta
/// (`specs/025-library-shelves.md, FR-15`). Any other, also one with a single video, shows
/// `Watched` when every episode is watched and next up is not unfinished, else its short meta,
/// never a next-up label.
#[must_use]
pub(super) fn shelf_label<'a>(
    series: &Series,
    entry_of: impl Fn(usize) -> Option<&'a Entry>,
) -> TileLabel {
    if series.film {
        return TileLabel::text(&series.short_meta);
    }
    let places = places(series);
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
    TileLabel::text(&series.short_meta)
}

/// The label of a series tile in Continue watching (`specs/026-home-screen.md, FR-26`): its next
/// up's label, never `Watched`, also when every episode is watched; its short meta without a next
/// up, as for a film series.
#[must_use]
pub(super) fn continue_label<'a>(
    series: &Series,
    entry_of: impl Fn(usize) -> Option<&'a Entry>,
) -> TileLabel {
    match next_up(series, entry_of) {
        Some(next_up) => TileLabel::text(next_up_label(series, next_up)),
        None => TileLabel::text(&series.short_meta),
    }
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

/// The series' last-played episode: its index in `places` and its entry
/// (`specs/007-watch-progress.md`, FR-9).
fn last_played<'a>(
    places: &[(NextUp, usize)],
    entry_of: &impl Fn(usize) -> Option<&'a Entry>,
) -> Option<(usize, &'a Entry)> {
    newest_played(places, entry_of)
        .map(|(index, entry, _)| (index, entry))
        .or_else(|| last_with_progress(places, entry_of))
}

/// Whether next up is the episode after the last played, which `entry` holds: it is watched and
/// not unfinished.
fn next_up_follows(entry: &Entry) -> bool {
    entry.watched && entry.position.is_none()
}

/// The episode with the newest `last_played`: its index in `places`, its entry and its stamp.
fn newest_played<'a>(
    places: &[(NextUp, usize)],
    entry_of: &impl Fn(usize) -> Option<&'a Entry>,
) -> Option<(usize, &'a Entry, u64)> {
    let indexed_videos = places.iter().map(|&(_, video)| video).enumerate();
    newest_last_played(indexed_videos, entry_of)
}

/// The `(index, video)` pair whose entry has the newest `last_played`: its index, its entry and
/// its stamp.
fn newest_last_played<'a>(
    indexed_videos: impl Iterator<Item = (usize, usize)>,
    entry_of: &impl Fn(usize) -> Option<&'a Entry>,
) -> Option<(usize, &'a Entry, u64)> {
    indexed_videos
        .filter_map(|(index, video)| {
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
    use crate::test_support::played_at;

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
            film: false,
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

    fn watched(stamp: u64) -> Entry {
        Entry {
            watched: true,
            ..played_at(stamp)
        }
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "debt: take `entry` as `&Entry`"
    )]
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

    #[expect(
        clippy::unnecessary_wraps,
        reason = "debt: return the `NextUp` unwrapped"
    )]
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
    fn the_episode_after_one_in_a_season_is_the_next_in_that_season() {
        assert_eq!(
            episode_after(
                &two_seasons(),
                NextUp {
                    season: 0,
                    episode: 0
                }
            ),
            Some((
                NextUp {
                    season: 0,
                    episode: 1
                },
                11
            ))
        );
    }

    #[test]
    fn the_episode_after_a_seasons_last_is_the_next_seasons_first() {
        assert_eq!(
            episode_after(
                &two_seasons(),
                NextUp {
                    season: 0,
                    episode: 2
                }
            ),
            Some((
                NextUp {
                    season: 1,
                    episode: 0
                },
                20
            ))
        );
    }

    #[test]
    fn the_last_episode_of_a_series_has_no_episode_after_it_and_does_not_wrap() {
        assert_eq!(
            episode_after(
                &two_seasons(),
                NextUp {
                    season: 1,
                    episode: 1
                }
            ),
            None
        );
    }

    #[test]
    fn a_place_outside_the_series_has_no_episode_after_it() {
        assert_eq!(
            episode_after(
                &two_seasons(),
                NextUp {
                    season: 1,
                    episode: 2
                }
            ),
            None
        );
        assert_eq!(
            episode_after(
                &two_seasons(),
                NextUp {
                    season: 2,
                    episode: 0
                }
            ),
            None
        );
    }

    #[test]
    fn no_film_in_movies_has_an_episode_after_it() {
        let films = Series {
            film: true,
            ..series(&[&[10, 11]])
        };

        assert_eq!(
            episode_after(
                &films,
                NextUp {
                    season: 0,
                    episode: 0
                }
            ),
            None
        );
    }

    #[test]
    fn a_movies_series_has_no_next_up() {
        let movies = Series {
            film: true,
            ..two_seasons()
        };
        let entries = [(10, watched(1)), (11, unfinished(300, played_at(2)))];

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
        let entries = [(10, watched(1)), (11, unfinished(300, played_at(2)))];

        assert_eq!(next_of(&two_seasons(), &entries), at(0, 1));
    }

    #[test]
    fn a_last_played_that_is_not_watched_is_next_up_without_a_position() {
        let entries = [(10, watched(1)), (11, played_at(2))];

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
        let entries = [(98, watched(4)), (99, unfinished(300, played_at(5)))];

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
            film: true,
            ..two_seasons()
        };

        assert!(mark_moves(&two_seasons(), at(0, 1), &[]));
        assert!(mark_moves(&two_seasons(), at(0, 0), &[(11, duration_only)]));
        assert!(mark_moves(&movies, at(0, 0), &[(11, watched(1))]));
    }

    #[test]
    fn a_mark_before_next_up_does_not_move_last_played() {
        let entries = [(10, watched(1)), (20, unfinished(300, played_at(2)))];

        assert!(!mark_moves(&two_seasons(), at(0, 0), &entries));
        assert!(!mark_moves(&two_seasons(), at(0, 2), &entries));
    }

    #[test]
    fn a_mark_on_the_watched_last_played_before_next_up_does_not_move_it() {
        let entries = [(10, watched(3)), (20, unfinished(300, played_at(2)))];

        assert!(!mark_moves(&two_seasons(), at(0, 0), &entries));
    }

    #[test]
    fn a_mark_on_next_up_moves_last_played() {
        let entries = [(10, watched(3)), (20, unfinished(300, played_at(2)))];

        assert!(mark_moves(&two_seasons(), at(0, 1), &entries));
    }

    #[test]
    fn a_mark_after_next_up_moves_last_played() {
        let entries = [(11, unfinished(300, played_at(2))), (21, watched(1))];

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

    fn wrapped_of(series: &Series, entries: &[(usize, Entry)]) -> bool {
        let entries: HashMap<usize, Entry> = entries.iter().cloned().collect();
        wrapped(series, |video| entries.get(&video))
    }

    #[test]
    fn a_watched_last_played_at_the_series_end_has_wrapped() {
        let entries = [(10, watched(1)), (20, watched(2)), (21, watched(3))];

        assert!(wrapped_of(&two_seasons(), &entries));
    }

    #[test]
    fn a_watched_one_episode_series_has_wrapped_onto_itself() {
        assert!(wrapped_of(&series(&[&[7]]), &[(7, watched(1))]));
    }

    #[test]
    fn marks_without_a_time_that_end_at_the_last_episode_have_wrapped() {
        assert!(wrapped_of(&two_seasons(), &[(21, marked())]));
    }

    #[test]
    fn a_series_whose_last_episode_is_the_only_one_watched_has_wrapped() {
        assert!(wrapped_of(&two_seasons(), &[(21, watched(1))]));
    }

    #[test]
    fn a_last_played_that_is_unfinished_at_the_series_end_has_not_wrapped() {
        let entries = [(21, unfinished(300, watched(3)))];

        assert!(!wrapped_of(&two_seasons(), &entries));
    }

    #[test]
    fn a_last_played_at_the_series_end_that_is_not_watched_has_not_wrapped() {
        assert!(!wrapped_of(&two_seasons(), &[(21, played_at(3))]));
    }

    #[test]
    fn a_watched_last_played_before_the_series_end_has_not_wrapped() {
        let entries = [(21, watched(1)), (11, watched(2))];

        assert!(!wrapped_of(&two_seasons(), &entries));
    }

    #[test]
    fn a_series_with_no_progress_has_not_wrapped() {
        assert!(!wrapped_of(&two_seasons(), &[]));
        assert!(!wrapped_of(&two_seasons(), &[(99, watched(1))]));
    }

    #[test]
    fn a_movies_series_has_not_wrapped() {
        let movies = Series {
            film: true,
            ..two_seasons()
        };

        assert!(!wrapped_of(&movies, &[(21, watched(1))]));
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
        let entries = [(21, played_at(7)), (10, watched(9)), (12, played_at(3))];

        assert_eq!(newest_of(&two_seasons(), &entries), Some(9));
    }

    #[test]
    fn the_newest_stamp_ignores_episodes_the_scan_did_not_find() {
        let entries = [(10, played_at(2)), (99, played_at(50))];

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

    fn shelf_of(series: &Series, entries: &[(usize, Entry)]) -> (String, bool) {
        let entries: HashMap<usize, Entry> = entries.iter().cloned().collect();
        let label = shelf_label(series, |video| entries.get(&video));
        (label.text, label.check)
    }

    fn continue_of(series: &Series, entries: &[(usize, Entry)]) -> (String, bool) {
        let entries: HashMap<usize, Entry> = entries.iter().cloned().collect();
        let label = continue_label(series, |video| entries.get(&video));
        (label.text, label.check)
    }

    fn label(text: &str) -> (String, bool) {
        (text.to_owned(), false)
    }

    fn watched_label() -> (String, bool) {
        ("Watched".to_owned(), true)
    }

    #[expect(
        clippy::needless_pass_by_value,
        reason = "debt: take `entry` as `&Entry`"
    )]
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

        assert_eq!(shelf_of(&series, &[]), label("2 seasons"));
        assert_eq!(continue_of(&series, &[]), label("2 seasons"));
    }

    #[test]
    fn a_series_with_a_next_up_shows_the_next_up_label() {
        let named = named_series(&[("Season 1", &[Some(1), Some(2), Some(3)])]);
        let series = with_short_meta(named, "3 episodes");
        let entries = [(0, watched(1)), (1, watched(2))];

        assert_eq!(continue_of(&series, &entries), label("S1, E3"));
    }

    #[test]
    fn an_unfinished_last_played_shows_its_own_label() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2)])]);
        let entries = [(0, watched(1)), (1, unfinished(300, played_at(2)))];

        assert_eq!(continue_of(&series, &entries), label("S1, E2"));
    }

    #[test]
    fn a_next_up_without_an_episode_number_shows_up_next() {
        let series = named_series(&[("Season 1", &[None, None])]);

        assert_eq!(continue_of(&series, &[(0, watched(1))]), label("Up next"));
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

        assert_eq!(shelf_of(&two_seasons(), &entries), watched_label());
    }

    #[test]
    fn a_fully_watched_series_with_a_rewatch_stopped_partway_shows_its_next_up_label() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2), Some(3)])]);
        let entries = [
            (0, watched(1)),
            (2, watched(2)),
            (1, unfinished(300, watched(3))),
        ];

        assert_eq!(continue_of(&series, &entries), label("S1, E2"));
    }

    #[test]
    fn a_rewatch_stopped_partway_before_a_next_up_not_unfinished_leaves_watched() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2), Some(3)])]);
        let entries = [
            (1, unfinished(300, watched(1))),
            (0, watched(2)),
            (2, watched(3)),
        ];

        assert_eq!(shelf_of(&series, &entries), watched_label());
    }

    #[test]
    fn a_fully_watched_series_with_a_next_up_never_shows_watched_in_continue_watching() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2), Some(3)])]);
        let entries = [(0, watched(3)), (1, watched(1)), (2, watched(2))];

        assert_eq!(continue_of(&series, &entries), label("S1, E2"));
        assert_eq!(shelf_of(&series, &entries), watched_label());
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

        assert_eq!(continue_of(&series, &entries), label("E2"));
    }

    #[test]
    fn a_tile_of_a_one_season_series_shows_season_one() {
        let series = named_series(&[("Season 4", &[Some(1), Some(2)])]);

        assert_eq!(continue_of(&series, &[(0, watched(1))]), label("S1, E2"));
    }

    #[test]
    fn a_movies_tile_keeps_its_short_meta() {
        let movies = |series: Series, short_meta| Series {
            film: true,
            ..with_short_meta(series, short_meta)
        };
        let three_films = movies(
            named_series(&[("Episodes", &[None, Some(2), None])]),
            "3 films",
        );
        let one_film = movies(series(&[&[7]]), "1 film");
        let progress_cases = [
            vec![],
            vec![(1, timed(None, Some(5400), played_at(1)))],
            vec![(0, timed(None, Some(5400), watched(1)))],
            vec![(2, timed(Some(1200), Some(5400), played_at(1)))],
            vec![
                (0, watched(1)),
                (1, watched(2)),
                (2, unfinished(1200, watched(3))),
            ],
            vec![(0, watched(1)), (1, watched(2)), (2, watched(3))],
        ];

        for entries in progress_cases {
            assert_eq!(shelf_of(&three_films, &entries), label("3 films"));
            assert_eq!(continue_of(&three_films, &entries), label("3 films"));
        }
        let watched_film = [(7, timed(None, Some(4890), watched(1)))];
        assert_eq!(shelf_of(&one_film, &watched_film), label("1 film"));
        assert_eq!(continue_of(&one_film, &watched_film), label("1 film"));
    }

    #[test]
    fn a_series_whose_last_episode_is_watched_wraps_to_the_first_episode_not_watched() {
        let series = named_series(&[("Season 1", &[Some(1), Some(2), Some(3)])]);

        assert_eq!(continue_of(&series, &[(2, watched(1))]), label("S1, E1"));
    }

    #[test]
    fn a_series_with_an_unwatched_episode_does_not_show_watched() {
        let named = named_series(&[("Season 1", &[Some(1), Some(2)])]);
        let series = with_short_meta(named, "2 episodes");
        let entries = [(0, watched(1)), (1, played_at(2))];

        assert_eq!(shelf_of(&series, &entries), label("2 episodes"));
    }

    #[test]
    fn a_series_with_an_episode_missing_from_the_store_does_not_show_watched() {
        let named = named_series(&[("Season 1", &[Some(1), Some(2)])]);
        let series = with_short_meta(named, "2 episodes");

        assert_eq!(shelf_of(&series, &[(0, watched(1))]), label("2 episodes"));
    }

    #[test]
    fn a_one_video_series_shows_the_next_up_rules_and_never_a_runtime() {
        let numbered = with_short_meta(named_series(&[("Season 1", &[Some(1)])]), "1 episode");
        let unnumbered = with_short_meta(named_series(&[("Episodes", &[None])]), "1 episode");
        let unfinished_played = unfinished(4200, timed(None, Some(5540), played_at(1)));

        assert_eq!(shelf_of(&numbered, &[]), label("1 episode"));
        assert_eq!(
            shelf_of(&numbered, &[(0, timed(None, Some(5540), Entry::default()))]),
            label("1 episode")
        );
        assert_eq!(
            continue_of(&numbered, &[(0, unfinished_played.clone())]),
            label("S1, E1")
        );
        assert_eq!(
            continue_of(&unnumbered, &[(0, unfinished_played)]),
            label("Up next")
        );
        assert_eq!(
            shelf_of(&numbered, &[(0, timed(None, Some(4890), watched(1)))]),
            watched_label()
        );
        assert_eq!(
            continue_of(&unnumbered, &[(0, unfinished(1200, watched(1)))]),
            label("Up next")
        );
    }

    #[test]
    fn a_series_with_no_episodes_shows_its_short_meta_and_no_check() {
        let series = with_short_meta(series_of(Vec::new()), "0 episodes");

        assert_eq!(shelf_of(&series, &[]), label("0 episodes"));
    }
}
