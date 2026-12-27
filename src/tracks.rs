//! Choosing the audio and subtitle tracks a file plays (`specs/002-track-selection.md`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
    Audio,
    Sub,
}

/// An audio or subtitle track as mpv lists it, with `id` being mpv's `aid` or `sid`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags of a track, read from mpv's track list"
)]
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

impl From<Choice> for Rule {
    fn from(choice: Choice) -> Self {
        match choice {
            Choice::Japanese { .. } => Rule::Japanese,
            Choice::Defaults => Rule::Defaults,
        }
    }
}

/// Reads mpv properties by name, such as `track-list/0/lang`, giving `None` for a missing one.
pub trait TrackProps {
    fn text(&self, name: &str) -> Option<String>;
    fn int(&self, name: &str) -> Option<i64>;
    fn float(&self, name: &str) -> Option<f64>;
    fn flag(&self, name: &str) -> Option<bool>;
}

/// Reads the audio and subtitle tracks of `track-list`, in the file's order.
#[must_use]
pub fn read_track_list(props: &impl TrackProps) -> Vec<Track> {
    let count = props.int("track-list/count").unwrap_or(0);
    (0..count)
        .filter_map(|index| read_track(props, &format!("track-list/{index}")))
        .collect()
}

/// The rule a file plays by and the tracks mpv actually plays, `None` for a kind that does not
/// play.
///
/// `subs` holds every subtitle track of the file, in the file's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracksPlaying {
    pub rule: Rule,
    pub audio: Option<Track>,
    pub sub: Option<Track>,
    pub subs: Vec<Track>,
}

impl TracksPlaying {
    /// Whether the playing subtitle track is full subtitles (`specs/027-chapter-seeks.md`, Terms).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Left starts a replay by it from a later change on"
        )
    )]
    pub(crate) fn shows_full_subtitles(&self) -> bool {
        self.sub.as_ref().is_some_and(is_full_dialogue)
    }

    /// The track a replay shows (`specs/027-chapter-seeks.md`, FR-11), `None` when the file has no
    /// English full subtitles.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "Left starts a replay with it from a later change on"
        )
    )]
    pub(crate) fn replay_track(&self) -> Option<&Track> {
        let english_full_subs = self
            .subs
            .iter()
            .filter(|track| is_english_sub(track) && is_full_dialogue(track));
        narrow(english_full_subs.collect(), &REPLAY_SUB_STEPS)
    }
}

/// Reads the playing tracks from `current-tracks`, and the file's subtitle tracks from
/// `track-list`.
#[must_use]
pub fn read_playing(props: &impl TrackProps, rule: Rule) -> TracksPlaying {
    TracksPlaying {
        rule,
        audio: read_track(props, "current-tracks/audio"),
        sub: read_track(props, "current-tracks/sub"),
        subs: read_track_list(props)
            .into_iter()
            .filter(|track| track.kind == TrackKind::Sub)
            .collect(),
    }
}

/// The codec of a video track that mpv does not play, `unknown` when mpv names none, or `None`
/// when a video track plays or the file has no video track that is not cover art.
#[must_use]
pub fn lost_video(props: &impl TrackProps) -> Option<String> {
    if props.int("current-tracks/video/id").is_some() {
        return None;
    }
    let count = props.int("track-list/count").unwrap_or(0);
    let lost = (0..count)
        .map(|index| format!("track-list/{index}"))
        .find(|prefix| {
            props.text(&format!("{prefix}/type")).as_deref() == Some("video")
                && props.flag(&format!("{prefix}/albumart")) != Some(true)
        })?;
    Some(
        props
            .text(&format!("{lost}/codec"))
            .unwrap_or_else(|| "unknown".to_owned()),
    )
}

/// The `aid` and `sid` values that play `choice`; `auto` lets mpv pick the file's defaults.
#[must_use]
pub fn selection(choice: &Choice) -> [(&'static str, String); 2] {
    match choice {
        Choice::Japanese { audio, sub } => [("aid", audio.to_string()), ("sid", sub.to_string())],
        Choice::Defaults => [("aid", "auto".to_owned()), ("sid", "auto".to_owned())],
    }
}

/// Reads the track whose properties sit under `prefix`, or `None` for a video track or a track
/// without an id.
fn read_track(props: &impl TrackProps, prefix: &str) -> Option<Track> {
    let text = |key: &str| props.text(&format!("{prefix}/{key}"));
    let int = |key: &str| props.int(&format!("{prefix}/{key}"));
    let flag = |key: &str| props.flag(&format!("{prefix}/{key}")).unwrap_or(false);
    let kind = match text("type")?.as_str() {
        "audio" => TrackKind::Audio,
        "sub" => TrackKind::Sub,
        _ => return None,
    };
    Some(Track {
        id: int("id")?,
        kind,
        lang: text("lang"),
        title: text("title"),
        codec: text("codec"),
        channels: int("demux-channel-count"),
        default: flag("default"),
        forced: flag("forced"),
        external: flag("external"),
        hearing_impaired: flag("hearing-impaired"),
    })
}

/// What joins the parts of one line in the info rows, the track chips and the heading, as in
/// `English · Full Subtitles`.
pub const PART_SEPARATOR: &str = " · ";

/// The language a tag names in the info panel and the track chips: `Japanese` or `English` for an
/// FR-1 tag, otherwise the tag as written.
#[must_use]
pub fn language_name(tag: &str) -> String {
    if is_japanese_tag(tag) {
        "Japanese".to_owned()
    } else if is_english_tag(tag) {
        "English".to_owned()
    } else {
        tag.to_owned()
    }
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

/// The steps of `specs/002-track-selection.md`, FR-5, that rank a replay's track among English
/// full subtitles (`specs/027-chapter-seeks.md`, FR-11).
const REPLAY_SUB_STEPS: [Step; 2] = [is_external, is_plain];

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
    use std::collections::HashMap;

    enum Prop {
        Text(&'static str),
        Int(i64),
        Flag(bool),
    }

    impl TrackProps for HashMap<String, Prop> {
        fn text(&self, name: &str) -> Option<String> {
            match self.get(name)? {
                Prop::Text(value) => Some((*value).to_owned()),
                _ => None,
            }
        }

        fn int(&self, name: &str) -> Option<i64> {
            match self.get(name)? {
                Prop::Int(value) => Some(*value),
                _ => None,
            }
        }

        fn float(&self, _name: &str) -> Option<f64> {
            None
        }

        fn flag(&self, name: &str) -> Option<bool> {
            match self.get(name)? {
                Prop::Flag(value) => Some(*value),
                _ => None,
            }
        }
    }

    fn props(entries: Vec<(&str, Prop)>) -> HashMap<String, Prop> {
        entries
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect()
    }

    #[test]
    fn read_track_reads_every_field_of_an_audio_track() {
        let props = props(vec![
            ("track-list/0/type", Prop::Text("audio")),
            ("track-list/0/id", Prop::Int(2)),
            ("track-list/0/lang", Prop::Text("jpn")),
            ("track-list/0/title", Prop::Text("Stereo")),
            ("track-list/0/codec", Prop::Text("flac")),
            ("track-list/0/demux-channel-count", Prop::Int(2)),
            ("track-list/0/default", Prop::Flag(true)),
            ("track-list/0/forced", Prop::Flag(false)),
            ("track-list/0/external", Prop::Flag(true)),
            ("track-list/0/hearing-impaired", Prop::Flag(false)),
        ]);
        let expected = Track {
            id: 2,
            kind: TrackKind::Audio,
            lang: Some("jpn".to_owned()),
            title: Some("Stereo".to_owned()),
            codec: Some("flac".to_owned()),
            channels: Some(2),
            default: true,
            forced: false,
            external: true,
            hearing_impaired: false,
        };
        assert_eq!(read_track(&props, "track-list/0"), Some(expected));
    }

    #[test]
    fn read_track_reads_a_sub_track() {
        let props = props(vec![
            ("current-tracks/sub/type", Prop::Text("sub")),
            ("current-tracks/sub/id", Prop::Int(3)),
            ("current-tracks/sub/external", Prop::Flag(true)),
        ]);
        let expected = external(track(3, TrackKind::Sub, None));
        assert_eq!(read_track(&props, "current-tracks/sub"), Some(expected));
    }

    #[test]
    fn read_track_reads_a_missing_flag_as_false() {
        let props = props(vec![
            ("track-list/0/type", Prop::Text("sub")),
            ("track-list/0/id", Prop::Int(1)),
            ("track-list/0/forced", Prop::Flag(true)),
        ]);
        let read = read_track(&props, "track-list/0").unwrap();
        assert!(read.forced);
        assert!(!read.default);
        assert!(!read.external);
        assert!(!read.hearing_impaired);
    }

    #[test]
    fn read_track_reads_the_hearing_impaired_flag() {
        let props = props(vec![
            ("track-list/0/type", Prop::Text("sub")),
            ("track-list/0/id", Prop::Int(1)),
            ("track-list/0/hearing-impaired", Prop::Flag(true)),
        ]);
        let read = read_track(&props, "track-list/0").unwrap();
        assert!(read.hearing_impaired);
        assert!(!read.default);
        assert!(!read.forced);
        assert!(!read.external);
    }

    #[test]
    fn read_track_reads_missing_details_as_unknown() {
        let props = props(vec![
            ("track-list/0/type", Prop::Text("audio")),
            ("track-list/0/id", Prop::Int(1)),
        ]);
        assert_eq!(
            read_track(&props, "track-list/0"),
            Some(track(1, TrackKind::Audio, None))
        );
    }

    #[test]
    fn read_track_gives_none_without_an_id() {
        let props = props(vec![("track-list/0/type", Prop::Text("audio"))]);
        assert_eq!(read_track(&props, "track-list/0"), None);
    }

    #[test]
    fn read_track_gives_none_without_a_type() {
        let props = props(vec![("track-list/0/id", Prop::Int(1))]);
        assert_eq!(read_track(&props, "track-list/0"), None);
    }

    #[test]
    fn read_track_list_skips_video_tracks() {
        let props = props(vec![
            ("track-list/count", Prop::Int(3)),
            ("track-list/0/type", Prop::Text("video")),
            ("track-list/0/id", Prop::Int(1)),
            ("track-list/1/type", Prop::Text("audio")),
            ("track-list/1/id", Prop::Int(1)),
            ("track-list/2/type", Prop::Text("sub")),
            ("track-list/2/id", Prop::Int(1)),
        ]);
        let kinds: Vec<TrackKind> = read_track_list(&props)
            .iter()
            .map(|track| track.kind)
            .collect();
        assert_eq!(kinds, vec![TrackKind::Audio, TrackKind::Sub]);
    }

    #[test]
    fn read_track_list_keeps_the_file_order() {
        let props = props(vec![
            ("track-list/count", Prop::Int(2)),
            ("track-list/0/type", Prop::Text("audio")),
            ("track-list/0/id", Prop::Int(2)),
            ("track-list/1/type", Prop::Text("audio")),
            ("track-list/1/id", Prop::Int(1)),
        ]);
        let ids: Vec<i64> = read_track_list(&props)
            .iter()
            .map(|track| track.id)
            .collect();
        assert_eq!(ids, vec![2, 1]);
    }

    #[test]
    fn read_track_list_reads_only_count_tracks() {
        let props = props(vec![
            ("track-list/count", Prop::Int(1)),
            ("track-list/0/type", Prop::Text("audio")),
            ("track-list/0/id", Prop::Int(1)),
            ("track-list/1/type", Prop::Text("audio")),
            ("track-list/1/id", Prop::Int(2)),
        ]);
        assert_eq!(read_track_list(&props).len(), 1);
    }

    #[test]
    fn read_track_list_is_empty_without_a_count() {
        let props = props(vec![
            ("track-list/0/type", Prop::Text("audio")),
            ("track-list/0/id", Prop::Int(1)),
        ]);
        assert!(read_track_list(&props).is_empty());
    }

    #[test]
    fn read_playing_gives_the_playing_audio_and_sub() {
        let props = props(vec![
            ("current-tracks/audio/type", Prop::Text("audio")),
            ("current-tracks/audio/id", Prop::Int(2)),
            ("current-tracks/audio/lang", Prop::Text("jpn")),
            ("current-tracks/sub/type", Prop::Text("sub")),
            ("current-tracks/sub/id", Prop::Int(3)),
            ("current-tracks/sub/lang", Prop::Text("eng")),
        ]);
        let expected = TracksPlaying {
            rule: Rule::Japanese,
            audio: Some(japanese_audio(2)),
            sub: Some(english_sub(3)),
            subs: Vec::new(),
        };
        assert_eq!(read_playing(&props, Rule::Japanese), expected);
    }

    #[test]
    fn read_playing_gives_every_subtitle_track_of_the_list_in_its_order() {
        let props = props(vec![
            ("track-list/count", Prop::Int(4)),
            ("track-list/0/type", Prop::Text("sub")),
            ("track-list/0/id", Prop::Int(2)),
            ("track-list/0/lang", Prop::Text("eng")),
            ("track-list/1/type", Prop::Text("audio")),
            ("track-list/1/id", Prop::Int(1)),
            ("track-list/2/type", Prop::Text("video")),
            ("track-list/2/id", Prop::Int(1)),
            ("track-list/3/type", Prop::Text("sub")),
            ("track-list/3/id", Prop::Int(1)),
            ("track-list/3/external", Prop::Flag(true)),
        ]);
        assert_eq!(
            read_playing(&props, Rule::Defaults).subs,
            vec![english_sub(2), external(track(1, TrackKind::Sub, None))]
        );
    }

    #[test]
    fn read_playing_gives_no_sub_when_none_plays() {
        let props = props(vec![
            ("current-tracks/audio/type", Prop::Text("audio")),
            ("current-tracks/audio/id", Prop::Int(1)),
        ]);
        let playing = read_playing(&props, Rule::Defaults);
        assert_eq!(playing.audio, Some(track(1, TrackKind::Audio, None)));
        assert_eq!(playing.sub, None);
    }

    #[test]
    fn read_playing_gives_no_audio_when_none_plays() {
        let props = props(vec![
            ("current-tracks/sub/type", Prop::Text("sub")),
            ("current-tracks/sub/id", Prop::Int(1)),
        ]);
        let playing = read_playing(&props, Rule::Defaults);
        assert_eq!(playing.audio, None);
        assert_eq!(playing.sub, Some(track(1, TrackKind::Sub, None)));
    }

    #[test]
    fn read_playing_keeps_the_given_rule() {
        let props = props(vec![]);
        assert_eq!(read_playing(&props, Rule::Japanese).rule, Rule::Japanese);
        assert_eq!(read_playing(&props, Rule::Defaults).rule, Rule::Defaults);
    }

    #[test]
    fn lost_video_gives_the_codec_of_a_video_track_mpv_does_not_play() {
        let props = props(vec![
            ("track-list/count", Prop::Int(2)),
            ("track-list/0/type", Prop::Text("video")),
            ("track-list/0/codec", Prop::Text("hevc")),
            ("track-list/1/type", Prop::Text("audio")),
            ("track-list/1/codec", Prop::Text("aac")),
            ("current-tracks/audio/id", Prop::Int(1)),
        ]);
        assert_eq!(lost_video(&props), Some("hevc".to_owned()));
    }

    #[test]
    fn a_dropped_video_track_without_a_codec_gives_unknown() {
        let props = props(vec![
            ("track-list/count", Prop::Int(1)),
            ("track-list/0/type", Prop::Text("video")),
        ]);
        assert_eq!(lost_video(&props), Some("unknown".to_owned()));
    }

    #[test]
    fn lost_video_gives_none_while_a_video_track_plays() {
        let props = props(vec![
            ("track-list/count", Prop::Int(1)),
            ("track-list/0/type", Prop::Text("video")),
            ("track-list/0/codec", Prop::Text("h264")),
            ("current-tracks/video/id", Prop::Int(1)),
        ]);
        assert_eq!(lost_video(&props), None);
    }

    #[test]
    fn lost_video_gives_none_for_cover_art_only() {
        let props = props(vec![
            ("track-list/count", Prop::Int(2)),
            ("track-list/0/type", Prop::Text("audio")),
            ("track-list/0/codec", Prop::Text("flac")),
            ("track-list/1/type", Prop::Text("video")),
            ("track-list/1/codec", Prop::Text("mjpeg")),
            ("track-list/1/albumart", Prop::Flag(true)),
        ]);
        assert_eq!(lost_video(&props), None);
    }

    #[test]
    fn lost_video_skips_cover_art_before_a_lost_video_track() {
        let props = props(vec![
            ("track-list/count", Prop::Int(2)),
            ("track-list/0/type", Prop::Text("video")),
            ("track-list/0/codec", Prop::Text("mjpeg")),
            ("track-list/0/albumart", Prop::Flag(true)),
            ("track-list/1/type", Prop::Text("video")),
            ("track-list/1/codec", Prop::Text("hevc")),
        ]);
        assert_eq!(lost_video(&props), Some("hevc".to_owned()));
    }

    #[test]
    fn lost_video_gives_none_for_audio_only() {
        let props = props(vec![
            ("track-list/count", Prop::Int(1)),
            ("track-list/0/type", Prop::Text("audio")),
            ("track-list/0/codec", Prop::Text("aac")),
            ("current-tracks/audio/id", Prop::Int(1)),
        ]);
        assert_eq!(lost_video(&props), None);
    }

    #[test]
    fn japanese_selection_sets_aid_and_sid_to_the_chosen_ids() {
        let choice = Choice::Japanese { audio: 2, sub: 5 };
        assert_eq!(
            selection(&choice),
            [("aid", "2".to_owned()), ("sid", "5".to_owned())]
        );
    }

    #[test]
    fn defaults_selection_sets_aid_and_sid_to_auto() {
        assert_eq!(
            selection(&Choice::Defaults),
            [("aid", "auto".to_owned()), ("sid", "auto".to_owned())]
        );
    }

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

    fn playing_sub(sub: Option<Track>, subs: Vec<Track>) -> TracksPlaying {
        TracksPlaying {
            rule: Rule::Defaults,
            audio: Some(track(1, TrackKind::Audio, Some("eng"))),
            sub,
            subs,
        }
    }

    fn replay_track_id(subs: Vec<Track>) -> Option<i64> {
        playing_sub(None, subs).replay_track().map(|track| track.id)
    }

    #[test]
    fn full_subtitles_show_when_the_playing_sub_is_full_dialogue() {
        let shows = |sub: Option<Track>| playing_sub(sub, Vec::new()).shows_full_subtitles();
        assert!(shows(Some(english_sub(1))));
        assert!(shows(Some(track(1, TrackKind::Sub, Some("fre")))));
        assert!(!shows(Some(forced(english_sub(1)))));
        assert!(!shows(Some(titled("Signs & Songs", english_sub(1)))));
        assert!(!shows(None));
    }

    #[test]
    fn replay_track_prefers_an_external_file_to_a_plain_track() {
        let subs = vec![
            english_sub(1),
            hearing_impaired(external(english_sub(2))),
            external(english_sub(3)),
        ];
        assert_eq!(replay_track_id(subs), Some(3));
    }

    #[test]
    fn replay_track_prefers_a_plain_track_to_sdh() {
        let subs = vec![titled("English SDH", english_sub(1)), english_sub(2)];
        assert_eq!(replay_track_id(subs), Some(2));
    }

    #[test]
    fn replay_track_skips_the_plain_step_when_no_track_is_plain() {
        let subs = vec![
            titled("SDH", english_sub(1)),
            hearing_impaired(english_sub(2)),
        ];
        assert_eq!(replay_track_id(subs), Some(1));
    }

    #[test]
    fn replay_track_never_picks_a_forced_or_signs_track() {
        let subs = vec![
            forced(external(english_sub(1))),
            titled("Signs", external(english_sub(2))),
            english_sub(3),
        ];
        assert_eq!(replay_track_id(subs), Some(3));
    }

    #[test]
    fn replay_track_is_none_when_the_english_tracks_are_forced_or_signs() {
        let subs = vec![
            forced(english_sub(1)),
            titled("Signs & Songs", english_sub(2)),
        ];
        assert_eq!(replay_track_id(subs), None);
    }

    #[test]
    fn replay_track_is_none_without_an_english_track() {
        let subs = vec![
            track(1, TrackKind::Sub, Some("fre")),
            external(track(2, TrackKind::Sub, Some("und"))),
            track(3, TrackKind::Sub, None),
        ];
        assert_eq!(replay_track_id(subs), None);
        assert_eq!(replay_track_id(Vec::new()), None);
    }

    #[test]
    fn replay_track_counts_an_untagged_external_file_as_english() {
        let subs = vec![
            track(1, TrackKind::Sub, Some("fre")),
            titled("Episode 05.srt", external(track(2, TrackKind::Sub, None))),
        ];
        assert_eq!(replay_track_id(subs), Some(2));
    }

    #[test]
    fn rule_from_choice_gives_its_rule() {
        assert_eq!(
            Rule::from(Choice::Japanese { audio: 1, sub: 2 }),
            Rule::Japanese
        );
        assert_eq!(Rule::from(Choice::Defaults), Rule::Defaults);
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
    fn tag_starting_with_en_but_no_hyphen_is_not_english() {
        assert!(!is_english_tag("enm"));
    }

    #[test]
    fn upper_case_ja_region_tag_is_japanese() {
        assert!(is_japanese_tag("JA-JP"));
    }

    #[test]
    fn upper_case_en_region_tag_is_english() {
        assert!(is_english_tag("EN-US"));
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

    #[test]
    fn language_name_of_a_japanese_tag_is_japanese() {
        assert_eq!(language_name("ja-JP"), "Japanese");
    }

    #[test]
    fn language_name_of_an_english_tag_is_english() {
        assert_eq!(language_name("EN"), "English");
    }

    #[test]
    fn language_name_of_another_tag_is_the_tag_as_written() {
        assert_eq!(language_name("Fre"), "Fre");
    }
}
