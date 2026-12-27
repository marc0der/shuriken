//! What the bottom panel and the info panel show: the heading, the scrubber's times, the track
//! chips and the hints (`specs/006-playback-overlays.md`).

use super::App;
use super::browse::Hint;
use super::whole_seconds;
use crate::shows::{Episode, LOOSE_SEASON, Season, Series};
use crate::tracks::{self, Track, TracksPlaying};

const SECONDS_PER_HOUR: u32 = 3600;
pub(super) const REMAINING_SIGN: char = '\u{2212}';
const UNDETERMINED_LANGUAGE: &str = "und";

// The bottom panel's four rows of hints are one steady row, so each changing hint keeps room for
// every label of its slot (`specs/018-steady-hints.md`, FR-4), and A's slot also the four labels
// of the skip hint (`specs/019-skip-hints.md`, FR-17), and ▲ ▼'s slot `Chapter`
// (`specs/027-chapter-seeks.md`, FR-16).
const A_LABELS: &[&str] = &[
    "Resume",
    "Pause",
    SKIP_RECAP,
    SKIP_INTRO,
    SKIP_CREDITS,
    NEXT_EPISODE,
];
const Y_LABELS: &[&str] = &["Info", "Hide"];
const B_LABELS: &[&str] = &["Hide", "Back"];
const UP_DOWN_LABELS: &[&str] = &["60 s", CHAPTER];

const RESUME: Hint = Hint {
    glyph: "A",
    label: "Resume",
    rooms: A_LABELS,
};
const PAUSE: Hint = Hint {
    glyph: "A",
    label: "Pause",
    rooms: A_LABELS,
};
const SEEK_SHORT: Hint = Hint {
    glyph: "◀ ▶",
    label: "10 s",
    rooms: &[],
};
const SEEK_LONG: Hint = Hint {
    glyph: "▲ ▼",
    label: "60 s",
    rooms: UP_DOWN_LABELS,
};
/// The `▲ ▼` hint's label in a file with chapters (`specs/027-chapter-seeks.md`, FR-16).
const CHAPTER: &str = "Chapter";
const SHOW_INFO: Hint = Hint {
    glyph: "Y",
    label: "Info",
    rooms: Y_LABELS,
};
const HIDE_INFO: Hint = Hint {
    glyph: "Y",
    label: "Hide",
    rooms: Y_LABELS,
};
const BACK: Hint = Hint {
    glyph: "B",
    label: "Back",
    rooms: B_LABELS,
};
const HIDE_OSD: Hint = Hint {
    glyph: "B",
    label: "Hide",
    rooms: B_LABELS,
};

/// The bottom panel's hints of FR-9 while the info panel is hidden.
pub const PAUSED_HINTS: &[Hint] = &[RESUME, SEEK_SHORT, SEEK_LONG, SHOW_INFO, BACK];
/// The bottom panel's hints of FR-9 while the info panel shows.
pub const PAUSED_HINTS_WITH_INFO: &[Hint] = &[RESUME, SEEK_SHORT, SEEK_LONG, HIDE_INFO, BACK];
/// The playing OSD's hints, `specs/012-natural-controls.md` FR-5, while the info panel is hidden.
pub const PLAYING_HINTS: &[Hint] = &[PAUSE, SEEK_SHORT, SEEK_LONG, SHOW_INFO, HIDE_OSD];
/// The playing OSD's hints, `specs/012-natural-controls.md` FR-5, while the info panel shows.
pub const PLAYING_HINTS_WITH_INFO: &[Hint] = &[PAUSE, SEEK_SHORT, SEEK_LONG, HIDE_INFO, HIDE_OSD];
/// The rows of the info panel, `specs/012-natural-controls.md` FR-9.
pub const INFO_ROW_COUNT: usize = 9;

/// A copy of `row` whose first hint, A, reads `label`: the playing OSD's row while a skip hint
/// shows (`specs/019-skip-hints.md`, FR-17).
#[must_use]
pub fn with_a_label(row: &[Hint], label: &'static str) -> Vec<Hint> {
    let mut hints = row.to_vec();
    if let Some(a_hint) = hints.first_mut() {
        a_hint.label = label;
    }
    hints
}

/// A copy of `row` whose `▲ ▼` hint reads `Chapter`: the bottom panel's row in a file with
/// chapters (`specs/027-chapter-seeks.md`, FR-16).
fn with_chapter_label(mut row: Vec<Hint>) -> Vec<Hint> {
    for hint in row.iter_mut().filter(|hint| **hint == SEEK_LONG) {
        hint.label = CHAPTER;
    }
    row
}

impl App {
    /// The bottom panel's hints: the paused rows with the paused OSD, the playing rows with the
    /// playing OSD, and none while the bottom panel is hidden. While a skip hint shows, the playing
    /// rows' A hint reads its label (`specs/019-skip-hints.md`, FR-17), and in a file with
    /// chapters the `▲ ▼` hint reads `Chapter` (`specs/027-chapter-seeks.md`, FR-16).
    #[must_use]
    pub fn osd_hints(&self) -> Vec<Hint> {
        let (hints, hints_with_info, skip_label) = if self.paused_osd_visible() {
            (PAUSED_HINTS, PAUSED_HINTS_WITH_INFO, None)
        } else if self.osd_visible() {
            (PLAYING_HINTS, PLAYING_HINTS_WITH_INFO, self.skip_hint())
        } else {
            return Vec::new();
        };
        let row = if self.info_visible() {
            hints_with_info
        } else {
            hints
        };
        let hints = skip_label.map_or_else(|| row.to_vec(), |label| with_a_label(row, label));
        if self.has_chapters() {
            with_chapter_label(hints)
        } else {
            hints
        }
    }
}

// The labels of the skip hint, `specs/019-skip-hints.md` FR-9.
pub const SKIP_RECAP: &str = "Skip Recap";
pub const SKIP_INTRO: &str = "Skip Intro";
pub const SKIP_CREDITS: &str = "Skip Credits";
pub const NEXT_EPISODE: &str = "Next Episode";

/// The heading of FR-5: a line naming the series and season over the episode's title.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Heading {
    /// `None` when the line is left out.
    pub series: Option<String>,
    /// `None` outside playback.
    pub title: Option<String>,
}

/// The heading of `episode`, which plays from `season` of `series`.
#[must_use]
pub fn heading(series: &Series, season: &Season, episode: &Episode) -> Heading {
    let series_line = if series.name == episode.title {
        None
    } else if series.seasons.len() == 1 && season.name == LOOSE_SEASON {
        Some(series.name.clone())
    } else {
        Some([series.name.as_str(), season.name.as_str()].join(tracks::PART_SEPARATOR))
    };
    Heading {
        series: series_line,
        title: Some(episode.title.clone()),
    }
}

/// The scrubber of FR-7: the position, the remaining time and how far the rail is filled.
#[derive(Debug, Clone, PartialEq)]
pub struct Scrubber {
    pub position: String,
    /// `None` while the duration is unknown, which hides the rail, the knob and this time.
    pub remaining: Option<String>,
    /// The filled part of the rail, from 0 to 1; `None` while the duration is unknown.
    pub progress: Option<f32>,
}

/// The scrubber for a position and a duration in seconds as mpv reports them, each `None` while
/// unknown.
#[must_use]
pub fn scrubber(position: Option<f64>, duration: Option<f64>) -> Scrubber {
    let position = position
        .filter(|seconds| seconds.is_finite())
        .map_or(0.0, |seconds| seconds.max(0.0));
    let Some((duration, whole_duration)) = duration.zip(duration.and_then(whole_seconds)) else {
        let whole_position = whole_seconds(position).unwrap_or_default();
        return Scrubber {
            position: clock(whole_position, whole_position >= SECONDS_PER_HOUR),
            remaining: None,
            progress: None,
        };
    };
    let position = position.min(duration);
    let whole_position = whole_seconds(position).unwrap_or_default();
    let with_hours = whole_duration >= SECONDS_PER_HOUR;
    let remaining = clock(whole_duration - whole_position, with_hours);
    let progress = if duration > 0.0 {
        narrowed_share(position / duration)
    } else {
        0.0
    };
    Scrubber {
        position: clock(whole_position, with_hours),
        remaining: Some(format!("{REMAINING_SIGN}{remaining}")),
        progress: Some(progress),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "rounds to the nearest f32; NaN stays NaN, beyond f32's range gives infinity"
)]
pub(super) fn narrowed_share(share: f64) -> f32 {
    share as f32
}

/// `h:mm:ss` with hours, otherwise `m:ss`.
fn clock(seconds: u32, with_hours: bool) -> String {
    let minutes = seconds / 60;
    let seconds = seconds % 60;
    if with_hours {
        let hours = minutes / 60;
        let minutes = minutes % 60;
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// The track chips of FR-6, `None` for a chip that does not show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chips {
    pub audio: Option<String>,
    pub subtitles: Option<String>,
}

/// The chips for the playing tracks; `tracks` is `None` before the file's tracks are known, and
/// then no chip shows.
#[must_use]
pub fn chips(tracks: Option<&TracksPlaying>) -> Chips {
    let Some(playing) = tracks else {
        return Chips::default();
    };
    Chips {
        audio: playing.audio.as_ref().and_then(language),
        subtitles: playing.sub.as_ref().and_then(subtitles_chip),
    }
}

/// The language name of a track's tag, `None` for a missing, empty or `und` tag.
fn language(track: &Track) -> Option<String> {
    track
        .lang
        .as_deref()
        .filter(|tag| !tag.is_empty() && !tag.eq_ignore_ascii_case(UNDETERMINED_LANGUAGE))
        .map(tracks::language_name)
}

fn subtitles_chip(track: &Track) -> Option<String> {
    let title = track.title.clone().filter(|title| !title.is_empty());
    let parts: Vec<String> = [language(track), title].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(tracks::PART_SEPARATOR))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::tracks::{Rule, TrackKind};

    fn times(position: Option<f64>, duration: Option<f64>) -> (String, Option<String>) {
        let scrubber = scrubber(position, duration);
        (scrubber.position, scrubber.remaining)
    }

    fn shown(position: &str, remaining: &str) -> (String, Option<String>) {
        (position.to_owned(), Some(remaining.to_owned()))
    }

    #[test]
    fn narrowed_share_pins_every_input() {
        assert_eq!(narrowed_share(0.5), 0.5);
        assert_eq!(narrowed_share(1.0 / 3.0), 0.333_333_34);
        assert!(narrowed_share(f64::NAN).is_nan());
        assert_eq!(narrowed_share(1.0e39), f32::INFINITY);
    }

    #[test]
    fn times_under_an_hour_are_minutes_and_seconds() {
        assert_eq!(times(Some(532.0), Some(1410.0)), shown("8:52", "−14:38"));
    }

    #[test]
    fn times_under_a_minute_keep_a_zero_minute() {
        assert_eq!(times(Some(7.0), Some(42.0)), shown("0:07", "−0:35"));
    }

    #[test]
    fn times_of_an_hour_or_more_of_duration_show_hours() {
        assert_eq!(
            times(Some(30.0), Some(5025.0)),
            shown("0:00:30", "−1:23:15")
        );
        assert_eq!(times(Some(0.0), Some(3600.0)), shown("0:00:00", "−1:00:00"));
    }

    #[test]
    fn times_under_an_hour_of_duration_show_no_hours() {
        assert_eq!(times(Some(3599.0), Some(3599.9)), shown("59:59", "−0:00"));
    }

    #[test]
    fn times_round_the_position_and_duration_down() {
        assert_eq!(times(Some(532.9), Some(1410.7)), shown("8:52", "−14:38"));
    }

    #[test]
    fn an_unknown_duration_shows_the_position_alone() {
        let scrubber = scrubber(Some(532.0), None);
        assert_eq!(
            scrubber,
            Scrubber {
                position: "8:52".to_owned(),
                remaining: None,
                progress: None,
            }
        );
    }

    #[test]
    fn an_unknown_duration_shows_hours_from_an_hour_of_position() {
        assert_eq!(times(Some(3599.0), None), ("59:59".to_owned(), None));
        assert_eq!(times(Some(3600.0), None), ("1:00:00".to_owned(), None));
    }

    #[test]
    fn an_unknown_position_counts_as_zero() {
        assert_eq!(times(None, Some(1440.0)), shown("0:00", "−24:00"));
        assert_eq!(times(None, Some(5025.0)), shown("0:00:00", "−1:23:45"));
        assert_eq!(times(Some(f64::NAN), Some(1440.0)), shown("0:00", "−24:00"));
        assert_eq!(times(None, None), ("0:00".to_owned(), None));
    }

    #[test]
    fn a_position_past_the_duration_counts_as_the_duration() {
        assert_eq!(times(Some(1450.0), Some(1440.0)), shown("24:00", "−0:00"));
        assert_eq!(scrubber(Some(1450.0), Some(1440.0)).progress, Some(1.0));
    }

    #[test]
    fn a_position_below_zero_counts_as_zero() {
        assert_eq!(times(Some(-2.0), Some(1440.0)), shown("0:00", "−24:00"));
        assert_eq!(scrubber(Some(-2.0), Some(1440.0)).progress, Some(0.0));
        assert_eq!(times(Some(-2.0), None), ("0:00".to_owned(), None));
    }

    #[test]
    fn progress_is_the_position_over_the_duration() {
        assert_eq!(scrubber(Some(360.0), Some(1440.0)).progress, Some(0.25));
    }

    #[test]
    fn a_zero_duration_shows_an_empty_rail() {
        let scrubber = scrubber(Some(3.0), Some(0.0));
        assert_eq!(
            (scrubber.position, scrubber.remaining, scrubber.progress),
            ("0:00".to_owned(), Some("−0:00".to_owned()), Some(0.0))
        );
    }

    #[test]
    fn a_nan_or_negative_duration_counts_as_unknown() {
        assert_eq!(scrubber(Some(30.0), Some(f64::NAN)).remaining, None);
        assert_eq!(scrubber(Some(30.0), Some(-1.0)).remaining, None);
    }

    fn track(kind: TrackKind, lang: Option<&str>, title: Option<&str>) -> Track {
        Track {
            id: 1,
            kind,
            lang: lang.map(str::to_owned),
            title: title.map(str::to_owned),
            codec: None,
            channels: None,
            default: false,
            forced: false,
            external: false,
            hearing_impaired: false,
        }
    }

    fn playing(audio: Option<Track>, sub: Option<Track>) -> TracksPlaying {
        TracksPlaying {
            rule: Rule::Defaults,
            audio,
            sub,
            subs: Vec::new(),
        }
    }

    fn chips_of(audio: Option<Track>, sub: Option<Track>) -> Chips {
        chips(Some(&playing(audio, sub)))
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "debt: return the `Track` unwrapped"
    )]
    fn audio(lang: Option<&str>) -> Option<Track> {
        Some(track(TrackKind::Audio, lang, None))
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "debt: return the `Track` unwrapped"
    )]
    fn sub(lang: Option<&str>, title: Option<&str>) -> Option<Track> {
        Some(track(TrackKind::Sub, lang, title))
    }

    /// 002's Japanese example: `jpn` FLAC 2.0 audio and `eng` subtitles titled `Full Subtitles`.
    pub(in crate::app) fn japanese_tracks() -> TracksPlaying {
        TracksPlaying {
            rule: Rule::Japanese,
            audio: Some(Track {
                codec: Some("flac".to_owned()),
                channels: Some(2),
                ..track(TrackKind::Audio, Some("jpn"), None)
            }),
            sub: sub(Some("eng"), Some("Full Subtitles")),
            subs: Vec::new(),
        }
    }

    #[test]
    fn chips_show_the_audio_language_and_the_subtitles_row() {
        assert_eq!(
            chips(Some(&japanese_tracks())),
            Chips {
                audio: Some("Japanese".to_owned()),
                subtitles: Some("English · Full Subtitles".to_owned()),
            }
        );
    }

    #[test]
    fn no_chips_show_before_the_tracks_are_known() {
        assert_eq!(chips(None), Chips::default());
    }

    #[test]
    fn no_subtitle_chip_shows_when_no_subtitles_play() {
        assert_eq!(
            chips_of(audio(Some("jpn")), None),
            Chips {
                audio: Some("Japanese".to_owned()),
                subtitles: None,
            }
        );
    }

    #[test]
    fn no_audio_chip_shows_when_no_audio_plays() {
        assert_eq!(chips_of(None, sub(Some("eng"), None)).audio, None);
    }

    #[test]
    fn no_audio_chip_shows_for_an_untagged_or_undetermined_language() {
        assert_eq!(chips_of(audio(None), None).audio, None);
        assert_eq!(chips_of(audio(Some("und")), None).audio, None);
        assert_eq!(chips_of(audio(Some("")), None).audio, None);
    }

    #[test]
    fn a_tag_outside_japanese_and_english_shows_as_written() {
        let chips = chips_of(audio(Some("fre")), sub(Some("ger"), None));
        assert_eq!(chips.audio.as_deref(), Some("fre"));
        assert_eq!(chips.subtitles.as_deref(), Some("ger"));
    }

    #[test]
    fn the_subtitle_chip_leaves_an_undetermined_language_out() {
        let chips = chips_of(None, sub(Some("und"), Some("Signs & Songs")));
        assert_eq!(chips.subtitles.as_deref(), Some("Signs & Songs"));
        let chips = chips_of(None, sub(None, Some("Signs & Songs")));
        assert_eq!(chips.subtitles.as_deref(), Some("Signs & Songs"));
    }

    #[test]
    fn the_subtitle_chip_shows_a_language_without_a_title() {
        let chips = chips_of(None, sub(Some("eng"), None));
        assert_eq!(chips.subtitles.as_deref(), Some("English"));
        let chips = chips_of(None, sub(Some("eng"), Some("")));
        assert_eq!(chips.subtitles.as_deref(), Some("English"));
    }

    #[test]
    fn no_subtitle_chip_shows_without_a_language_or_title() {
        assert_eq!(chips_of(None, sub(Some("und"), None)).subtitles, None);
        assert_eq!(chips_of(None, sub(None, None)).subtitles, None);
    }

    const SKIP_LABELS: [&str; 4] = [SKIP_RECAP, SKIP_INTRO, SKIP_CREDITS, NEXT_EPISODE];

    #[test]
    fn the_bottom_panels_four_rows_of_hints_form_a_steady_row() {
        let skipping: Vec<Vec<Hint>> = SKIP_LABELS
            .iter()
            .map(|&label| with_a_label(PLAYING_HINTS, label))
            .collect();
        let mut rows: Vec<&[Hint]> = vec![
            PAUSED_HINTS,
            PAUSED_HINTS_WITH_INFO,
            PLAYING_HINTS,
            PLAYING_HINTS_WITH_INFO,
        ];
        rows.extend(skipping.iter().map(Vec::as_slice));
        let with_chapters: Vec<Vec<Hint>> = rows
            .iter()
            .map(|row| with_chapter_label(row.to_vec()))
            .collect();
        assert!(
            with_chapters
                .iter()
                .all(|row| row.iter().any(|hint| hint.label == CHAPTER)),
            "{with_chapters:?}"
        );
        rows.extend(with_chapters.iter().map(Vec::as_slice));

        crate::app::browse::assert_steady(&rows);
    }

    #[test]
    fn a_row_with_another_a_label_changes_only_the_label_of_its_first_hint() {
        let skipping = with_a_label(PLAYING_HINTS, SKIP_INTRO);

        assert_eq!(skipping[0].label, SKIP_INTRO);
        assert_eq!(
            skipping[0],
            Hint {
                label: SKIP_INTRO,
                ..PAUSE
            }
        );
        assert_eq!(skipping[1..], PLAYING_HINTS[1..]);
        assert_eq!(PLAYING_HINTS[0], PAUSE, "the row it copied");
    }

    #[test]
    fn an_empty_row_stays_empty_with_another_a_label() {
        assert_eq!(with_a_label(&[], NEXT_EPISODE), []);
    }

    #[test]
    fn each_changing_bottom_panel_hint_keeps_room_for_every_label_of_its_slot() {
        let rooms = |row: &[Hint]| {
            row.iter()
                .map(|hint| hint.rooms.to_vec())
                .collect::<Vec<_>>()
        };
        let expected = vec![
            vec![
                "Resume",
                "Pause",
                "Skip Recap",
                "Skip Intro",
                "Skip Credits",
                "Next Episode",
            ],
            vec![],
            vec!["60 s", "Chapter"],
            vec!["Info", "Hide"],
            vec!["Hide", "Back"],
        ];

        for row in [
            PAUSED_HINTS,
            PAUSED_HINTS_WITH_INFO,
            PLAYING_HINTS,
            PLAYING_HINTS_WITH_INFO,
        ] {
            assert_eq!(rooms(row), expected, "{row:?}");
        }
    }
}
