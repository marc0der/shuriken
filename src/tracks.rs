//! Choosing the audio and subtitle tracks a file plays (`specs/002-track-selection.md`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
    Audio,
    Sub,
}

/// An audio or subtitle track as mpv lists it, with `id` being mpv's `aid` or `sid`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub id: i64,
    pub kind: TrackKind,
    pub lang: Option<String>,
    pub title: Option<String>,
    pub codec: Option<String>,
    pub channels: Option<i64>,
    pub default: bool,
    pub forced: bool,
    pub external: bool,
    pub hearing_impaired: bool,
}

#[cfg_attr(not(test), expect(dead_code, reason = "`choose` does not use it yet"))]
fn is_japanese_tag(tag: &str) -> bool {
    let tag = tag.to_ascii_lowercase();
    matches!(tag.as_str(), "jpn" | "ja" | "jp") || tag.starts_with("ja-")
}

fn is_english_tag(tag: &str) -> bool {
    let tag = tag.to_ascii_lowercase();
    matches!(tag.as_str(), "eng" | "en") || tag.starts_with("en-")
}

#[cfg_attr(not(test), expect(dead_code, reason = "`choose` does not use it yet"))]
fn is_english_sub(track: &Track) -> bool {
    track.kind == TrackKind::Sub
        && match &track.lang {
            Some(tag) => is_english_tag(tag),
            None => track.external,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(lang: Option<&str>, external: bool) -> Track {
        Track {
            id: 1,
            kind: TrackKind::Sub,
            lang: lang.map(str::to_owned),
            title: None,
            codec: None,
            channels: None,
            default: false,
            forced: false,
            external,
            hearing_impaired: false,
        }
    }

    #[test]
    fn jpn_tag_is_japanese() {
        assert!(is_japanese_tag("jpn"));
    }

    #[test]
    fn ja_tag_is_japanese() {
        assert!(is_japanese_tag("ja"));
    }

    #[test]
    fn jp_tag_is_japanese() {
        assert!(is_japanese_tag("jp"));
    }

    #[test]
    fn ja_region_tag_is_japanese() {
        assert!(is_japanese_tag("ja-JP"));
    }

    #[test]
    fn eng_tag_is_english() {
        assert!(is_english_tag("eng"));
    }

    #[test]
    fn en_tag_is_english() {
        assert!(is_english_tag("en"));
    }

    #[test]
    fn en_region_tag_is_english() {
        assert!(is_english_tag("en-US"));
    }

    #[test]
    fn upper_case_jpn_tag_is_japanese() {
        assert!(is_japanese_tag("JPN"));
    }

    #[test]
    fn upper_case_en_tag_is_english() {
        assert!(is_english_tag("EN"));
    }

    #[test]
    fn tag_starting_with_ja_but_no_hyphen_is_not_japanese() {
        assert!(!is_japanese_tag("jav"));
    }

    #[test]
    fn tags_of_one_language_are_not_the_other() {
        assert!(!is_japanese_tag("eng"));
        assert!(!is_english_tag("jpn"));
    }

    #[test]
    fn und_tag_is_neither_japanese_nor_english() {
        assert!(!is_japanese_tag("und"));
        assert!(!is_english_tag("und"));
        assert!(!is_english_sub(&sub(Some("und"), false)));
    }

    #[test]
    fn untagged_embedded_sub_is_not_english() {
        assert!(!is_english_sub(&sub(None, false)));
    }

    #[test]
    fn untagged_external_sub_is_english() {
        assert!(is_english_sub(&sub(None, true)));
    }

    #[test]
    fn external_sub_tagged_und_is_not_english() {
        assert!(!is_english_sub(&sub(Some("und"), true)));
    }

    #[test]
    fn external_sub_tagged_in_another_language_is_not_english() {
        assert!(!is_english_sub(&sub(Some("fre"), true)));
    }

    #[test]
    fn english_tagged_sub_is_english() {
        assert!(is_english_sub(&sub(Some("eng"), false)));
    }

    #[test]
    fn english_audio_is_not_an_english_sub() {
        let audio = Track {
            kind: TrackKind::Audio,
            ..sub(Some("eng"), false)
        };
        assert!(!is_english_sub(&audio));
    }
}
