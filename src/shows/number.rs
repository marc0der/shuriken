//! Reading an episode number from a file name.

const MAX_DIGITS: usize = 4;
const JOINED_WORDS: [&str; 3] = ["episode", "ep", "e"];
const SPACED_WORDS: [&str; 2] = ["episode", "ep"];
const SPACES: [&str; 2] = [" ", ". "];

/// Reads the episode number from a file name without its extension, by the first form that
/// matches: `S<n>E<n>`, then `E`, `EP` or `Episode` before a number as a whole word.
pub(super) fn episode_number(stem: &str) -> Option<u32> {
    let name = searchable(stem);
    season_episode(name.as_bytes()).or_else(|| word_episode(&name))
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
}
