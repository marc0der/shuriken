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

/// Which rule of `specs/002-track-selection.md` plays a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Japanese,
    Defaults,
}

impl Rule {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Rule::Japanese => "japanese",
            Rule::Defaults => "defaults",
        }
    }
}

/// The tracks to play: mpv track ids under the Japanese rule, or the file's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Japanese { audio: i64, sub: i64 },
    Defaults,
}

#[must_use]
pub fn choose(tracks: &[Track]) -> Choice {
    let audio = tracks.iter().find(|track| is_japanese_audio(track));
    let sub = tracks.iter().find(|track| is_english_sub(track));
    match (audio, sub) {
        (Some(audio), Some(sub)) => Choice::Japanese {
            audio: audio.id,
            sub: sub.id,
        },
        _ => Choice::Defaults,
    }
}

fn is_japanese_audio(track: &Track) -> bool {
    track.kind == TrackKind::Audio && track.lang.as_deref().is_some_and(is_japanese_tag)
}

fn is_japanese_tag(tag: &str) -> bool {
    let tag = tag.to_ascii_lowercase();
    matches!(tag.as_str(), "jpn" | "ja" | "jp") || tag.starts_with("ja-")
}

fn is_english_tag(tag: &str) -> bool {
    let tag = tag.to_ascii_lowercase();
    matches!(tag.as_str(), "eng" | "en") || tag.starts_with("en-")
}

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

    fn track(id: i64, kind: TrackKind, lang: Option<&str>) -> Track {
        Track {
            id,
            kind,
            lang: lang.map(str::to_owned),
            title: None,
            codec: None,
            channels: None,
            default: false,
            forced: false,
            external: false,
            hearing_impaired: false,
        }
    }

    fn sub(lang: Option<&str>, external: bool) -> Track {
        Track {
            external,
            ..track(1, TrackKind::Sub, lang)
        }
    }

    #[test]
    fn rule_as_str_gives_japanese_and_defaults() {
        assert_eq!(Rule::Japanese.as_str(), "japanese");
        assert_eq!(Rule::Defaults.as_str(), "defaults");
    }

    #[test]
    fn choose_gives_japanese_with_the_first_japanese_audio_and_english_sub() {
        let tracks = [
            track(1, TrackKind::Audio, Some("eng")),
            track(2, TrackKind::Audio, Some("jpn")),
            track(3, TrackKind::Audio, Some("ja")),
            track(1, TrackKind::Sub, Some("jpn")),
            track(2, TrackKind::Sub, Some("eng")),
            track(3, TrackKind::Sub, Some("en")),
        ];
        assert_eq!(choose(&tracks), Choice::Japanese { audio: 2, sub: 2 });
    }

    #[test]
    fn choose_gives_defaults_without_subtitles() {
        let tracks = [track(1, TrackKind::Audio, Some("jpn"))];
        assert_eq!(choose(&tracks), Choice::Defaults);
    }

    #[test]
    fn choose_gives_defaults_without_japanese_audio() {
        let tracks = [
            track(1, TrackKind::Audio, Some("eng")),
            track(2, TrackKind::Audio, None),
            track(1, TrackKind::Sub, Some("eng")),
            track(2, TrackKind::Sub, Some("jpn")),
        ];
        assert_eq!(choose(&tracks), Choice::Defaults);
    }

    #[test]
    fn choose_gives_defaults_without_english_subtitles() {
        let tracks = [
            track(1, TrackKind::Audio, Some("jpn")),
            track(1, TrackKind::Sub, Some("fre")),
        ];
        assert_eq!(choose(&tracks), Choice::Defaults);
    }

    #[test]
    fn choose_counts_an_untagged_external_sub_as_english() {
        let tracks = [
            track(1, TrackKind::Audio, Some("jpn")),
            Track {
                id: 4,
                ..sub(None, true)
            },
        ];
        assert_eq!(choose(&tracks), Choice::Japanese { audio: 1, sub: 4 });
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
