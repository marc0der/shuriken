//! Reading an episode number from a file name.

const MAX_DIGITS: usize = 4;
const JOINED_WORDS: [&str; 3] = ["episode", "ep", "e"];
const SPACED_WORDS: [&str; 2] = ["episode", "ep"];
const SPACES: [&str; 2] = [" ", ". "];
const DASH: &str = " - ";
pub(super) const YEARS: std::ops::RangeInclusive<u32> = 1900..=2099;
pub(super) const YEAR_DIGITS: usize = 4;

/// Reads the episode number from a file name without its extension, by the first form that
/// matches: `S<n>E<n>`, then `E`, `EP` or `Episode` before a number as a whole word, then
/// ` - ` before a number that is not a year.
pub(super) fn episode_number(stem: &str) -> Option<u32> {
    let name = searchable(stem);
    season_episode(name.as_bytes())
        .or_else(|| word_episode(&name))
        .or_else(|| dash_episode(&name))
}

/// The file name in lower case, without bracketed groups, with `_` as a space.
fn searchable(stem: &str) -> String {
    super::remove_brackets(&stem.to_lowercase()).replace('_', " ")
}

/// The leftmost `s<n>e<n>`, giving the second number.
fn season_episode(name: &[u8]) -> Option<u32> {
    name.iter()
        .enumerate()
        .filter(|&(_, &byte)| byte == b's')
        .find_map(|(at, _)| {
            let (_, season_length) = number_at(&name[at + 1..])?;
            let rest = name[at + 1 + season_length..].strip_prefix(b"e")?;
            number_at(rest).map(|(episode, _)| episode)
        })
}

/// The leftmost whole word `e<n>`, `ep<n>` or `episode<n>`, or `ep` or `episode` then a space
/// or `. ` then a number.
fn word_episode(name: &str) -> Option<u32> {
    name.char_indices()
        .filter(|&(at, letter)| letter == 'e' && starts_word(name, at))
        .find_map(|(at, _)| word_episode_at(&name[at..]))
}

fn word_episode_at(text: &str) -> Option<u32> {
    let joined = JOINED_WORDS
        .iter()
        .filter_map(|word| text.strip_prefix(word));
    let spaced = SPACED_WORDS
        .iter()
        .filter_map(|word| text.strip_prefix(word))
        .flat_map(|rest| {
            SPACES
                .iter()
                .filter_map(move |space| rest.strip_prefix(space))
        });
    joined.chain(spaced).find_map(whole_word_number)
}

/// The leftmost ` - ` then a number, an optional `v` and one digit, and a word end, skipping
/// years.
fn dash_episode(name: &str) -> Option<u32> {
    name.char_indices()
        .filter_map(|(at, _)| name[at..].strip_prefix(DASH))
        .find_map(dash_episode_at)
}

fn dash_episode_at(text: &str) -> Option<u32> {
    let (value, length) = number_at(text.as_bytes())?;
    if length == YEAR_DIGITS && YEARS.contains(&value) {
        return None;
    }
    let rest = &text[length..];
    let rest = strip_version(rest).unwrap_or(rest);
    ends_word(rest).then_some(value)
}

fn strip_version(text: &str) -> Option<&str> {
    let rest = text.strip_prefix('v')?;
    rest.starts_with(|digit: char| digit.is_ascii_digit())
        .then(|| &rest[1..])
}

/// The number at the start of `text` when a word end follows it.
fn whole_word_number(text: &str) -> Option<u32> {
    let (value, length) = number_at(text.as_bytes())?;
    ends_word(&text[length..]).then_some(value)
}

fn starts_word(name: &str, at: usize) -> bool {
    !name[..at]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
}

fn ends_word(rest: &str) -> bool {
    !rest.chars().next().is_some_and(char::is_alphanumeric)
}

/// The number at the start of `text` and its length: one to four ASCII digits that no further
/// digit follows.
fn number_at(text: &[u8]) -> Option<(u32, usize)> {
    let length = text.iter().take_while(|byte| byte.is_ascii_digit()).count();
    if length == 0 || length > MAX_DIGITS {
        return None;
    }
    let value = text[..length]
        .iter()
        .fold(0, |value, digit| value * 10 + u32::from(digit - b'0'));
    Some((value, length))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Any text, often with an episode form before a run of up to six digits.
    const ANY_STEM: &str = "(?s:.*)( S[0-9]{1,6}E| E| EP| Episode | - )?[0-9]{0,6}(?s:.*)";
    /// Any text without `]`, often holding an `S<n>E<n>` that only the brackets hide.
    const BRACKET_GROUP: &str = "[^\\]]*(S[0-9]{1,4}E[0-9]{1,4})?[^\\]]*";

    proptest! {
        #[test]
        fn any_stem_gives_no_number_or_four_digits(stem in ANY_STEM) {
            let number = episode_number(&stem);
            prop_assert!(number.is_none_or(|n| n < 10_000), "{stem:?} gave {number:?}");
        }

        #[test]
        fn brackets_never_change_the_number(group in BRACKET_GROUP, n in 0..=9999u32) {
            let stem = format!("[{group}] Show S01E{n}");
            prop_assert_eq!(episode_number(&stem), Some(n), "{:?}", stem);
        }
    }

    #[test]
    fn season_episode_form_gives_the_episode() {
        assert_eq!(episode_number("Show S01E05"), Some(5));
        assert_eq!(episode_number("Show s2e13"), Some(13));
        assert_eq!(episode_number("Show S0001E0012"), Some(12));
    }

    #[test]
    fn season_episode_form_ignores_case() {
        assert_eq!(episode_number("SHOW S01E05"), Some(5));
        assert_eq!(episode_number("show s01e05"), Some(5));
    }

    #[test]
    fn season_episode_form_takes_the_leftmost_match() {
        assert_eq!(episode_number("Show S01E02 S01E03"), Some(2));
        assert_eq!(episode_number("Mass S01E07"), Some(7));
    }

    #[test]
    fn bracketed_groups_are_skipped() {
        assert_eq!(episode_number("[S01E02] Show (S01E03) S01E05"), Some(5));
        assert_eq!(episode_number("Show (S01E03)"), None);
    }

    #[test]
    fn underscores_count_as_spaces() {
        assert_eq!(searchable("[Sub]_Show_S01E05"), " show s01e05");
        assert_eq!(episode_number("Show_S01E05"), Some(5));
    }

    #[test]
    fn a_five_digit_run_never_matches() {
        assert_eq!(episode_number("Show S01E12345"), None);
        assert_eq!(episode_number("Show S12345E05"), None);
    }

    #[test]
    fn a_name_without_a_form_has_no_number() {
        assert_eq!(episode_number("Show"), None);
        assert_eq!(episode_number("Show S01"), None);
        assert_eq!(episode_number("Show SE05"), None);
    }

    #[test]
    fn word_form_reads_each_spelling() {
        for stem in [
            "Show E05",
            "Show EP05",
            "Show Episode05",
            "Show EP 05",
            "Show EP. 05",
            "Show Episode 05",
            "Show Episode. 05",
        ] {
            assert_eq!(episode_number(stem), Some(5), "{stem}");
        }
    }

    #[test]
    fn word_form_needs_whole_words() {
        for stem in ["Show E 05", "Show XE05", "Show E05x"] {
            assert_eq!(episode_number(stem), None, "{stem}");
        }
    }

    #[test]
    fn word_form_takes_the_leftmost_match() {
        assert_eq!(episode_number("Show Ep 02 Episode 03"), Some(2));
        assert_eq!(episode_number("Show Episode 03 E02"), Some(3));
    }

    #[test]
    fn season_episode_form_wins_over_word_form() {
        assert_eq!(episode_number("Show E07 S01E03"), Some(3));
    }

    #[test]
    fn word_form_skips_bracketed_groups_and_underscores() {
        assert_eq!(episode_number("[E01] Show_EP_04 (Episode 02)"), Some(4));
    }

    #[test]
    fn word_form_ends_a_word_at_any_non_alphanumeric_character() {
        assert_eq!(episode_number("Show-E05-final"), Some(5));
        assert_eq!(episode_number("Show E05é"), None);
        assert_eq!(episode_number("ÉE05"), None);
    }

    #[test]
    fn dash_form_reads_the_examples() {
        assert_eq!(
            episode_number("[SubsPlease] Frieren - 05 (1080p) [ABCD1234]"),
            Some(5)
        );
        assert_eq!(episode_number("Show (2019) - 03"), Some(3));
        assert_eq!(episode_number("Episode 05"), Some(5));
        assert_eq!(episode_number("Show S02E03 - 07"), Some(3));
    }

    #[test]
    fn word_form_wins_over_dash_form() {
        assert_eq!(episode_number("Show - 07 E03"), Some(3));
    }

    #[test]
    fn dash_form_skips_years() {
        assert_eq!(episode_number("Show - 2019 - 04"), Some(4));
        assert_eq!(episode_number("Show - 1900"), None);
        assert_eq!(episode_number("Show - 2099"), None);
        assert_eq!(episode_number("Show - 1899"), Some(1899));
        assert_eq!(episode_number("Show - 2100"), Some(2100));
    }

    #[test]
    fn year_or_resolution_gives_no_number() {
        for stem in ["Show (2019) [1080p]", "Show 1080p", "Show - 12345"] {
            assert_eq!(episode_number(stem), None, "{stem}");
        }
    }

    #[test]
    fn dash_form_reads_a_version_suffix() {
        assert_eq!(episode_number("Show - 05v2"), Some(5));
        assert_eq!(episode_number("Show - 05v2 (1080p)"), Some(5));
    }

    #[test]
    fn dash_form_needs_a_word_end() {
        for stem in [
            "Show - 05v",
            "Show - 05v23",
            "Show - 05x",
            "Show -05",
            "Show - v05",
        ] {
            assert_eq!(episode_number(stem), None, "{stem}");
        }
    }

    #[test]
    fn dash_form_takes_the_leftmost_match() {
        assert_eq!(episode_number("Show - 02 - 03"), Some(2));
        assert_eq!(episode_number("Show - Part - 06"), Some(6));
        assert_eq!(episode_number("Show - 05x - 06"), Some(6));
        assert_eq!(episode_number("Show - - 07"), Some(7));
    }

    #[test]
    fn every_number_reads_back_in_every_form() {
        for n in 0..=9999 {
            let mut stems = vec![
                format!("Show S01E{n}"),
                format!("Show E{n}"),
                format!("Show EP{n}"),
                format!("Show Episode{n}"),
                format!("Show EP {n}"),
                format!("Show EP. {n}"),
                format!("Show Episode {n}"),
                format!("Show Episode. {n}"),
            ];
            if !YEARS.contains(&n) {
                stems.push(format!("Show - {n}"));
                stems.push(format!("Show - {n}v2"));
            }
            for stem in stems {
                assert_eq!(episode_number(&stem), Some(n), "{stem}");
            }
        }
    }
}
