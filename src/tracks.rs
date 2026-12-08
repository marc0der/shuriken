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

type Step = fn(&Track) -> bool;

/// The FR-4 steps, in order.
const AUDIO_STEPS: [Step; 5] = [
    is_not_commentary,
    is_stereo,
    is_flac,
    is_aac,
    is_marked_default,
];

/// The FR-5 steps, in order.
const SUB_STEPS: [Step; 3] = [is_external, is_full_dialogue, is_plain];

#[must_use]
pub fn choose(tracks: &[Track]) -> Choice {
    let japanese_audio = tracks.iter().filter(|track| is_japanese_audio(track));
    let audio = narrow(japanese_audio.collect(), &AUDIO_STEPS);
    let english_subs = tracks.iter().filter(|track| is_english_sub(track));
    let sub = narrow(english_subs.collect(), &SUB_STEPS);
    match (audio, sub) {
        (Some(audio), Some(sub)) => Choice::Japanese {
            audio: audio.id,
            sub: sub.id,
        },
        _ => Choice::Defaults,
    }
}

/// Keeps the candidates that pass each step in turn, skipping a step none pass, and returns the
/// first one left in the file's order.
fn narrow<'a>(candidates: Vec<&'a Track>, steps: &[Step]) -> Option<&'a Track> {
    let mut remaining = candidates;
    for step in steps {
        let passing: Vec<&Track> = remaining
            .iter()
            .copied()
            .filter(|track| step(track))
            .collect();
        if !passing.is_empty() {
            remaining = passing;
        }
    }
    remaining.first().copied()
}

fn title_has_word(track: &Track, word: &str) -> bool {
    track.title.as_deref().is_some_and(|title| {
        title
            .split(|c: char| !c.is_alphanumeric())
            .any(|title_word| title_word.eq_ignore_ascii_case(word))
    })
}

fn codec_is(track: &Track, codec: &str) -> bool {
    track
        .codec
        .as_deref()
        .is_some_and(|track_codec| track_codec.eq_ignore_ascii_case(codec))
}

fn is_not_commentary(track: &Track) -> bool {
    !title_has_word(track, "commentary")
}

fn is_stereo(track: &Track) -> bool {
    track.channels.is_some_and(|channels| channels <= 2)
}

fn is_flac(track: &Track) -> bool {
    codec_is(track, "flac")
}

fn is_aac(track: &Track) -> bool {
    codec_is(track, "aac")
}

fn is_marked_default(track: &Track) -> bool {
    track.default
}

fn is_external(track: &Track) -> bool {
    track.external
}

fn is_full_dialogue(track: &Track) -> bool {
    !track.forced && !title_has_word(track, "signs") && !title_has_word(track, "songs")
}

fn is_plain(track: &Track) -> bool {
    !track.hearing_impaired
        && !["sdh", "cc", "honorific", "honorifics"]
            .iter()
            .any(|word| title_has_word(track, word))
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

    fn japanese_audio(id: i64) -> Track {
        track(id, TrackKind::Audio, Some("jpn"))
    }

    fn titled(title: &str, track: Track) -> Track {
        Track {
            title: Some(title.to_owned()),
            ..track
        }
    }

    fn with_channels(channels: i64, track: Track) -> Track {
        Track {
            channels: Some(channels),
            ..track
        }
    }

    fn with_codec(codec: &str, track: Track) -> Track {
        Track {
            codec: Some(codec.to_owned()),
            ..track
        }
    }

    fn marked_default(track: Track) -> Track {
        Track {
            default: true,
            ..track
        }
    }

    fn english_sub(id: i64) -> Track {
        track(id, TrackKind::Sub, Some("eng"))
    }

    fn external(track: Track) -> Track {
        Track {
            external: true,
            ..track
        }
    }

    fn forced(track: Track) -> Track {
        Track {
            forced: true,
            ..track
        }
    }

    fn hearing_impaired(track: Track) -> Track {
        Track {
            hearing_impaired: true,
            ..track
        }
    }

    fn chosen_sub(subs: &[Track]) -> i64 {
        let mut tracks = vec![japanese_audio(1)];
        tracks.extend_from_slice(subs);
        match choose(&tracks) {
            Choice::Japanese { sub, .. } => sub,
            Choice::Defaults => panic!("expected the Japanese rule"),
        }
    }

    fn chosen_audio(audio: &[Track]) -> i64 {
        let mut tracks = audio.to_vec();
        tracks.push(track(1, TrackKind::Sub, Some("eng")));
        match choose(&tracks) {
            Choice::Japanese { audio, .. } => audio,
            Choice::Defaults => panic!("expected the Japanese rule"),
        }
    }

    #[test]
    fn audio_not_commentary_step_drops_a_commentary_track() {
        let audio = [
            titled("Japanese (Commentary)", japanese_audio(1)),
            japanese_audio(2),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_not_commentary_step_is_skipped_when_every_track_is_commentary() {
        let audio = [
            titled("Commentary", with_channels(6, japanese_audio(1))),
            titled("Staff Commentary", with_channels(2, japanese_audio(2))),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_title_commentary_in_upper_case_is_commentary() {
        let audio = [titled("COMMENTARY", japanese_audio(1)), japanese_audio(2)];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_with_no_title_passes_the_commentary_step() {
        let audio = [
            with_channels(6, japanese_audio(1)),
            titled("Commentary", with_channels(2, japanese_audio(2))),
        ];
        assert_eq!(chosen_audio(&audio), 1);
    }

    #[test]
    fn audio_title_containing_commentary_inside_a_word_is_not_commentary() {
        let audio = [
            titled("Noncommentary", with_channels(2, japanese_audio(1))),
            with_channels(6, japanese_audio(2)),
        ];
        assert_eq!(chosen_audio(&audio), 1);
    }

    #[test]
    fn audio_stereo_step_prefers_two_channels_or_fewer() {
        let audio = [
            with_channels(6, japanese_audio(1)),
            with_channels(2, japanese_audio(2)),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_stereo_step_keeps_mono() {
        let audio = [
            with_channels(6, japanese_audio(1)),
            with_channels(1, japanese_audio(2)),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_stereo_step_is_skipped_when_no_track_is_stereo() {
        let audio = [
            with_channels(6, japanese_audio(1)),
            with_codec("flac", with_channels(8, japanese_audio(2))),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_stereo_step_fails_an_unknown_channel_count() {
        let audio = [japanese_audio(1), with_channels(2, japanese_audio(2))];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_stereo_step_comes_before_the_codec_steps() {
        let audio = [
            with_codec("flac", with_channels(6, japanese_audio(1))),
            with_codec("aac", with_channels(2, japanese_audio(2))),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_flac_step_prefers_flac_over_aac() {
        let audio = [
            with_codec("aac", japanese_audio(1)),
            with_codec("flac", japanese_audio(2)),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_flac_step_is_skipped_when_no_track_is_flac() {
        let audio = [
            with_codec("ac3", japanese_audio(1)),
            with_codec("aac", japanese_audio(2)),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_flac_step_fails_an_unknown_codec() {
        let audio = [japanese_audio(1), with_codec("flac", japanese_audio(2))];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_aac_step_prefers_aac_over_the_default_track() {
        let audio = [
            marked_default(with_codec("opus", japanese_audio(1))),
            with_codec("aac", japanese_audio(2)),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_aac_step_is_skipped_when_no_track_is_aac() {
        let audio = [
            with_codec("opus", japanese_audio(1)),
            marked_default(with_codec("opus", japanese_audio(2))),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_aac_step_fails_an_unknown_codec() {
        let audio = [japanese_audio(1), with_codec("aac", japanese_audio(2))];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_default_step_prefers_the_default_track() {
        let audio = [
            with_codec("aac", japanese_audio(1)),
            marked_default(with_codec("aac", japanese_audio(2))),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn audio_default_step_is_skipped_when_no_track_is_default() {
        let audio = [
            with_codec("aac", japanese_audio(1)),
            with_codec("aac", japanese_audio(2)),
        ];
        assert_eq!(chosen_audio(&audio), 1);
    }

    #[test]
    fn audio_is_chosen_from_japanese_tracks_only() {
        let audio = [
            with_codec("flac", track(1, TrackKind::Audio, Some("eng"))),
            japanese_audio(2),
        ];
        assert_eq!(chosen_audio(&audio), 2);
    }

    #[test]
    fn sub_external_step_prefers_an_external_file() {
        let subs = [english_sub(1), external(english_sub(2))];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_external_step_is_skipped_when_no_track_is_external() {
        let subs = [titled("Signs", english_sub(1)), english_sub(2)];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_external_step_comes_before_the_full_dialogue_step() {
        let subs = [english_sub(1), forced(external(english_sub(2)))];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_full_dialogue_step_drops_a_forced_track() {
        let subs = [forced(english_sub(1)), english_sub(2)];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_full_dialogue_step_drops_a_signs_title() {
        let subs = [titled("Signs", english_sub(1)), english_sub(2)];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_full_dialogue_step_drops_a_songs_title() {
        let subs = [titled("Songs", english_sub(1)), english_sub(2)];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_full_dialogue_step_is_skipped_when_no_track_is_full_dialogue() {
        let subs = [
            hearing_impaired(forced(english_sub(1))),
            titled("Songs", english_sub(2)),
        ];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_full_dialogue_step_comes_before_the_plain_step() {
        let subs = [forced(english_sub(1)), hearing_impaired(english_sub(2))];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_plain_step_drops_a_hearing_impaired_track() {
        let subs = [hearing_impaired(english_sub(1)), english_sub(2)];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_plain_step_drops_an_sdh_title() {
        let subs = [titled("English SDH", english_sub(1)), english_sub(2)];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_plain_step_drops_a_cc_title() {
        let subs = [titled("English (CC)", english_sub(1)), english_sub(2)];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_plain_step_drops_a_honorific_title() {
        let subs = [titled("Honorific", english_sub(1)), english_sub(2)];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_plain_step_drops_a_honorifics_title() {
        let subs = [titled("Full (Honorifics)", english_sub(1)), english_sub(2)];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_plain_step_is_skipped_when_no_track_is_plain() {
        let subs = [
            titled("SDH", english_sub(1)),
            hearing_impaired(english_sub(2)),
        ];
        assert_eq!(chosen_sub(&subs), 1);
    }

    #[test]
    fn sub_title_signs_and_songs_fails_the_full_dialogue_step() {
        let subs = [
            titled("Signs & Songs", english_sub(1)),
            titled("Full Subtitles", english_sub(2)),
        ];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_title_accurate_does_not_contain_cc() {
        let subs = [
            titled("CC", english_sub(1)),
            titled("Accurate", english_sub(2)),
        ];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn sub_is_chosen_from_english_tracks_only() {
        let subs = [
            external(track(1, TrackKind::Sub, Some("jpn"))),
            english_sub(2),
        ];
        assert_eq!(chosen_sub(&subs), 2);
    }

    #[test]
    fn worked_example_english_default_audio_and_signs_default_sub() {
        let tracks = [
            marked_default(with_codec(
                "aac",
                with_channels(2, track(1, TrackKind::Audio, Some("eng"))),
            )),
            with_codec("aac", with_channels(2, japanese_audio(2))),
            marked_default(titled("Signs & Songs", english_sub(1))),
            titled("Full Subtitles", english_sub(2)),
        ];
        assert_eq!(choose(&tracks), Choice::Japanese { audio: 2, sub: 2 });
    }

    #[test]
    fn worked_example_flac_stereo_over_truehd_default_and_commentary() {
        let tracks = [
            marked_default(with_codec("truehd", with_channels(6, japanese_audio(1)))),
            with_codec("flac", with_channels(2, japanese_audio(2))),
            titled(
                "Commentary",
                with_codec("aac", with_channels(2, japanese_audio(3))),
            ),
            english_sub(1),
        ];
        assert_eq!(choose(&tracks), Choice::Japanese { audio: 2, sub: 1 });
    }

    #[test]
    fn worked_example_every_step_skipped() {
        let tracks = [
            with_codec("ac3", with_channels(6, japanese_audio(1))),
            titled("Signs & Songs", english_sub(1)),
        ];
        assert_eq!(choose(&tracks), Choice::Japanese { audio: 1, sub: 1 });
    }

    #[test]
    fn worked_example_untagged_external_file_over_embedded_english() {
        let tracks = [
            with_codec("flac", with_channels(2, japanese_audio(1))),
            english_sub(1),
            titled("Episode 05.srt", external(track(2, TrackKind::Sub, None))),
        ];
        assert_eq!(choose(&tracks), Choice::Japanese { audio: 1, sub: 2 });
    }

    #[test]
    fn worked_example_no_subtitles_plays_the_defaults() {
        let tracks = [marked_default(with_codec(
            "flac",
            with_channels(2, japanese_audio(1)),
        ))];
        assert_eq!(choose(&tracks), Choice::Defaults);
    }

    #[test]
    fn worked_example_japanese_dub_with_english_sdh() {
        let tracks = [
            marked_default(with_codec(
                "eac3",
                with_channels(6, track(1, TrackKind::Audio, Some("eng"))),
            )),
            japanese_audio(2),
            track(3, TrackKind::Audio, Some("fre")),
            track(4, TrackKind::Audio, Some("ger")),
            titled("SDH", english_sub(1)),
        ];
        assert_eq!(choose(&tracks), Choice::Japanese { audio: 2, sub: 1 });
    }

    #[test]
    fn worked_example_untagged_japanese_audio_plays_the_defaults() {
        let tracks = [track(1, TrackKind::Audio, None), english_sub(1)];
        assert_eq!(choose(&tracks), Choice::Defaults);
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
