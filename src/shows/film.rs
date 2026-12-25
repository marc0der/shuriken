//! A film's title and year, read from the name of its video or of its folder.

use std::ops::Range;

use super::number::{YEAR_DIGITS, YEARS};
use super::{remove_brackets, tint_index};

const TRAILING_SEPARATORS: [char; 6] = [' ', '-', '.', ',', '(', '['];

/// One film of a films shelf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Film {
    pub title: String,
    pub year: Option<u16>,
    /// Below `TINT_COUNT`, and fixed by the title alone.
    pub tint: usize,
    /// The index of the film's video in the list of scanned videos.
    pub video: usize,
}

#[derive(Debug)]
struct Year {
    value: u16,
    start: usize,
}

impl Film {
    /// The film whose source name is `source_name` and whose video is `video`.
    ///
    /// The source name is the file name of a loose video without its extension, or the name of
    /// its folder (`specs/025-library-shelves.md, FR-7`).
    #[must_use]
    pub(super) fn named(source_name: &str, video: usize) -> Self {
        let words = separate_words(source_name);
        let year = year_in(&words);
        let before_year = year
            .as_ref()
            .map_or(words.as_str(), |year| &words[..year.start]);
        let tidied = tidy(before_year);
        let title = if tidied.is_empty() {
            source_name.to_owned()
        } else {
            tidied
        };
        Self {
            tint: tint_index(&title),
            title,
            year: year.map(|year| year.value),
            video,
        }
    }
}

/// `.` and `_` become spaces when the name holds no space, and only `_` does otherwise.
fn separate_words(name: &str) -> String {
    if name.contains(' ') {
        name.replace('_', " ")
    } else {
        name.replace(['.', '_'], " ")
    }
}

/// The last run of exactly four digits that reads as a year, has no letter or digit next to it
/// and has a letter or digit somewhere before it (`specs/025-library-shelves.md, FR-8`).
fn year_in(words: &str) -> Option<Year> {
    digit_runs(words)
        .filter(|run| run.len() == YEAR_DIGITS)
        .filter(|run| stands_alone(words, run))
        .filter_map(|run| {
            let value = words[run.clone()].parse().ok()?;
            YEARS.contains(&value).then_some(Year {
                value: u16::try_from(value).ok()?,
                start: run.start,
            })
        })
        .last()
}

fn stands_alone(words: &str, run: &Range<usize>) -> bool {
    let before = &words[..run.start];
    before.chars().any(char::is_alphanumeric)
        && !before.ends_with(char::is_alphanumeric)
        && !words[run.end..].starts_with(char::is_alphanumeric)
}

fn digit_runs(text: &str) -> impl Iterator<Item = Range<usize>> {
    let bytes = text.as_bytes();
    let mut end = 0;
    std::iter::from_fn(move || {
        let start = end + bytes[end..].iter().position(|byte| byte.is_ascii_digit())?;
        end = start
            + bytes[start..]
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count();
        Some(start..end)
    })
}

/// Removes the bracketed groups and the extra spaces, then the separators that end the text
/// (`specs/025-library-shelves.md, FR-7`).
fn tidy(text: &str) -> String {
    let unbracketed = remove_brackets(text);
    let words: Vec<&str> = unbracketed
        .split(' ')
        .filter(|word| !word.is_empty())
        .collect();
    words
        .join(" ")
        .trim_end_matches(TRAILING_SEPARATORS)
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_named(source_name: &str, title: &str, year: Option<u16>) {
        let film = Film::named(source_name, 0);
        assert_eq!(
            (film.title.as_str(), film.year),
            (title, year),
            "{source_name}"
        );
    }

    #[test]
    fn a_scene_name_with_dots_gives_its_title_and_year() {
        assert_named(
            "Kiki's.Delivery.Service.2014.1080p.BluRay.x264-WiKi",
            "Kiki's Delivery Service",
            Some(2014),
        );
    }

    #[test]
    fn a_year_in_brackets_ends_the_title_and_the_groups_after_it_go() {
        assert_named(
            "Castle in the Sky (1986) RM (1080p BluRay x265 Garshasp)",
            "Castle in the Sky",
            Some(1986),
        );
    }

    #[test]
    fn a_scene_name_with_a_release_group_gives_its_title_and_year() {
        assert_named(
            "My.Neighbor.Totoro.1988.1080p.BluRay.X264-AMIABLE",
            "My Neighbor Totoro",
            Some(1988),
        );
    }

    #[test]
    fn the_last_year_wins_over_a_number_in_the_title() {
        assert_named("Blade Runner 2049 (2017)", "Blade Runner 2049", Some(2017));
    }

    #[test]
    fn a_number_at_the_start_that_reads_as_a_year_stays_in_the_title() {
        assert_named(
            "2001 A Space Odyssey (1968)",
            "2001 A Space Odyssey",
            Some(1968),
        );
    }

    #[test]
    fn dots_stay_when_the_name_holds_a_space() {
        assert_named("Evangelion 3.33", "Evangelion 3.33", None);
    }

    #[test]
    fn a_name_without_a_year_is_the_whole_title() {
        assert_named(
            "Koe no Katachi - A Silent Voice",
            "Koe no Katachi - A Silent Voice",
            None,
        );
    }

    #[test]
    fn bracketed_groups_leave_a_title_without_a_year() {
        assert_named("[Group] Perfect Blue [1080p]", "Perfect Blue", None);
    }

    #[test]
    fn a_name_that_is_only_a_year_has_no_year() {
        assert_named("2001", "2001", None);
    }

    #[test]
    fn a_title_ending_in_a_year_number_gives_it_as_the_year() {
        assert_named(
            "Blade Runner - Black Out 2022",
            "Blade Runner - Black Out",
            Some(2022),
        );
    }

    #[test]
    fn a_name_that_tidies_to_nothing_is_the_title_unchanged() {
        assert_named("(2019)", "(2019)", None);
    }

    #[test]
    fn underscores_become_spaces_in_a_name_with_a_space() {
        assert_named("Ponyo_on_the_Cliff 2008", "Ponyo on the Cliff", Some(2008));
    }

    #[test]
    fn dots_and_underscores_become_spaces_in_a_name_without_a_space() {
        assert_named("Princess_Mononoke.1997", "Princess Mononoke", Some(1997));
    }

    #[test]
    fn a_year_reads_from_1900_to_2099() {
        assert_named("Film 1899", "Film 1899", None);
        assert_named("Film 1900", "Film", Some(1900));
        assert_named("Film 2099", "Film", Some(2099));
        assert_named("Film 2100", "Film 2100", None);
    }

    #[test]
    fn a_run_of_digits_that_is_not_four_long_is_no_year() {
        assert_named("Film 20145", "Film 20145", None);
        assert_named("Film 201", "Film 201", None);
        assert_named("Film 02014", "Film 02014", None);
    }

    #[test]
    fn a_letter_next_to_the_digits_makes_them_no_year() {
        assert_named("Film x2014", "Film x2014", None);
        assert_named("Film 2014p", "Film 2014p", None);
    }

    #[test]
    fn separators_before_the_year_are_removed_from_the_title() {
        for name in ["Film - 2010", "Film, 2010", "Film. 2010", "Film [2010]"] {
            assert_named(name, "Film", Some(2010));
        }
    }

    #[test]
    fn extra_spaces_and_bracketed_groups_leave_single_spaces() {
        assert_named("Spirited   Away [x] Film", "Spirited Away Film", None);
    }

    #[test]
    fn a_film_keeps_the_index_of_its_video() {
        assert_eq!(Film::named("Akira (1988)", 7).video, 7);
    }

    #[test]
    fn a_film_tint_comes_from_its_title_not_its_source_name() {
        let film = Film::named("A (1999)", 0);
        assert_eq!(film.tint, tint_index("A"));
        assert_ne!(tint_index("A (1999)"), tint_index("A"));
    }

    #[test]
    fn a_film_tint_of_an_untidy_name_comes_from_the_name_itself() {
        assert_eq!(Film::named("(2019)", 0).tint, tint_index("(2019)"));
    }
}
