//! Reading an episode number from a file name.

const MAX_DIGITS: usize = 4;

/// Reads the episode number from a file name without its extension, by the first form that
/// matches: `S<n>E<n>`.
pub(super) fn episode_number(stem: &str) -> Option<u32> {
    season_episode(searchable(stem).as_bytes())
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
}
