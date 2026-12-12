//! The Layer B steel-thread checks `cargo xtask ui-check` runs on a profile's evidence: no two
//! steps left the same screen, Shuriken drew at the profile's size and scale
//! (`specs/005-browse-screen.md`, UT-5), and it played the clip's Japanese audio and English
//! subtitles (`specs/006-playback-overlays.md`, Acceptance criteria).

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::hash::{Hash, Hasher};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};

use xtask::profiles::Profile;
use xtask::steps::Step;

use crate::run::{self, SESSION_REPORT, TRACKS_LABEL, WINDOW_LABEL};

/// The fields the `tracks:` line of the clip's playback must hold, each whole.
const CLIP_TRACKS: [&str; 4] = [
    "rule=japanese",
    "audio_lang=jpn",
    "sub_lang=eng",
    "sub_title=\"Full Subtitles\"",
];

#[derive(Debug, thiserror::Error)]
pub enum CheckFailure {
    #[error("cannot read the screenshot {}: {source}", screenshot.display())]
    UnreadableScreenshot {
        screenshot: PathBuf,
        source: png::DecodingError,
    },
    #[error("`{later}` has the pixels of `{earlier}`")]
    Unchanged { earlier: String, later: String },
    #[error("cannot read the session report {}: {source}", report.display())]
    UnreadableReport { report: PathBuf, source: io::Error },
    #[error("the session report has no `window:` line")]
    NoWindowLine,
    #[error("the session report's `window:` line has no `{key}`")]
    MissingWindowKey { key: &'static str },
    #[error(
        "the session report's `window:` line has `{key}={found}`, not `{key}={expected}` of {profile}"
    )]
    WrongWindowKey {
        key: &'static str,
        found: String,
        expected: String,
        profile: &'static str,
    },
    #[error("the session report has no `tracks:` line")]
    NoTracksLine,
    #[error("the session report's `tracks:` line has no `{field}`")]
    WrongTracks { field: &'static str },
}

/// Checks the evidence a run of `steps` left in `evidence` at `profile`, returning every failed
/// check. Each step shows another screen, so no two of their screenshots may share their pixels,
/// and the session report's first `tracks:` line must be the clip's.
#[must_use]
pub fn check(profile: &Profile, steps: &[Step], evidence: &Path) -> Vec<CheckFailure> {
    let mut failures = Vec::new();
    let mut screens = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        let screenshot = format!("{}.png", run::step_name(index + 1, &step.name));
        let path = evidence.join(&screenshot);
        match pixels(&path) {
            Ok(pixels) => screens.push((screenshot, pixels)),
            Err(source) => failures.push(CheckFailure::UnreadableScreenshot {
                screenshot: path,
                source,
            }),
        }
    }
    failures.extend(unchanged_screens(&screens));
    let report = evidence.join(SESSION_REPORT);
    match fs::read_to_string(&report) {
        Ok(text) => {
            failures.extend(window_failures(&text, profile));
            failures.extend(tracks_failures(&text));
        }
        Err(source) => failures.push(CheckFailure::UnreadableReport { report, source }),
    }
    failures
}

/// A failure for every pair of `screens`, earlier then later in step order, with equal pixels.
fn unchanged_screens(screens: &[(String, Pixels)]) -> Vec<CheckFailure> {
    let mut failures = Vec::new();
    for (index, (earlier, earlier_pixels)) in screens.iter().enumerate() {
        for (later, later_pixels) in &screens[index + 1..] {
            if later_pixels == earlier_pixels {
                failures.push(CheckFailure::Unchanged {
                    earlier: earlier.clone(),
                    later: later.clone(),
                });
            }
        }
    }
    failures
}

/// A decoded image: what two screenshots must share to show the same screen.
#[derive(Debug, PartialEq, Eq)]
pub struct Pixels {
    width: u32,
    height: u32,
    color_type: png::ColorType,
    bit_depth: png::BitDepth,
    data: Vec<u8>,
}

impl Pixels {
    /// Whether every colour channel of every pixel is zero, whatever its alpha holds. An indexed
    /// image is never black: its palette, not its data, holds the colours.
    #[must_use]
    pub fn is_black(&self) -> bool {
        let (samples, colour_samples) = match self.color_type {
            png::ColorType::Grayscale => (1, 1),
            png::ColorType::GrayscaleAlpha => (2, 1),
            png::ColorType::Rgb => (3, 3),
            png::ColorType::Rgba => (4, 3),
            png::ColorType::Indexed => return false,
        };
        let sample_bytes = if self.bit_depth == png::BitDepth::Sixteen {
            2
        } else {
            1
        };
        self.data.chunks(samples * sample_bytes).all(|pixel| {
            pixel
                .iter()
                .take(colour_samples * sample_bytes)
                .all(|&byte| byte == 0)
        })
    }
}

impl Hash for Pixels {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // `png` derives no `Hash` for these `repr(u8)` enums.
        let (color_type, bit_depth) = (self.color_type as u8, self.bit_depth as u8);
        (self.width, self.height, color_type, bit_depth, &self.data).hash(state);
    }
}

/// The decoded image of the PNG at `screenshot`.
pub fn pixels(screenshot: &Path) -> Result<Pixels, png::DecodingError> {
    let file = File::open(screenshot)?;
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info()?;
    let size = reader
        .output_buffer_size()
        .ok_or(png::DecodingError::LimitsExceeded)?;
    let mut data = vec![0; size];
    let frame = reader.next_frame(&mut data)?;
    data.truncate(frame.buffer_size());
    Ok(Pixels {
        width: frame.width,
        height: frame.height,
        color_type: frame.color_type,
        bit_depth: frame.bit_depth,
        data,
    })
}

/// The failures of the `window:` line in `report`: `screen` and `after` must be the profile's
/// screen size, and `scale` its scale as the report writes it (FR-18).
fn window_failures(report: &str, profile: &Profile) -> Vec<CheckFailure> {
    let Some(fields) = window_fields(report) else {
        return vec![CheckFailure::NoWindowLine];
    };
    let size = format!("{}x{}", profile.width, profile.height);
    [
        ("screen", size.clone()),
        ("after", size),
        ("scale", profile.scale_text()),
    ]
    .into_iter()
    .filter_map(|(key, expected)| match fields.get(key) {
        None => Some(CheckFailure::MissingWindowKey { key }),
        Some(&found) if found != expected => Some(CheckFailure::WrongWindowKey {
            key,
            found: found.to_owned(),
            expected,
            profile: profile.name,
        }),
        Some(_) => None,
    })
    .collect()
}

/// A failure for each field of [`CLIP_TRACKS`] that the first `tracks:` line in `report` does not
/// hold whole, or one for a report without that line.
fn tracks_failures(report: &str) -> Vec<CheckFailure> {
    let Some(entry) = run::report_entry(report, TRACKS_LABEL) else {
        return vec![CheckFailure::NoTracksLine];
    };
    let fields: Vec<&str> = run::entry_fields(entry).collect();
    CLIP_TRACKS
        .into_iter()
        .filter(|field| !fields.contains(field))
        .map(|field| CheckFailure::WrongTracks { field })
        .collect()
}

/// The `key=value` fields of the `window:` line in `report`, by key, if it has that line.
fn window_fields(report: &str) -> Option<BTreeMap<&str, &str>> {
    let entry = run::report_entry(report, WINDOW_LABEL)?;
    Some(
        run::entry_fields(entry)
            .filter_map(|field| field.split_once('='))
            .collect(),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use tempfile::TempDir;
    use xtask::profiles::{self, DEFAULT_PROFILE};

    fn legion_go_2() -> &'static Profile {
        profiles::profile("legion-go-2").unwrap()
    }

    pub(crate) fn default_profile() -> &'static Profile {
        profiles::profile(DEFAULT_PROFILE).unwrap()
    }

    /// The screen size of `profile` as the `window:` line writes it.
    pub(crate) fn size_text(profile: &Profile) -> String {
        format!("{}x{}", profile.width, profile.height)
    }

    /// The `window:` report line of a window fitted to the screen of `profile`, at its scale.
    fn window_line(profile: &Profile) -> String {
        let size = size_text(profile);
        format!(
            "22:32:10 UTC  window: screen={size} before=800x600 after={size} fit=yes scale={}\n",
            profile.scale_text()
        )
    }

    #[test]
    fn the_window_line_parser_reads_a_line_with_a_scale() {
        let size = size_text(legion_go_2());
        let scale = legion_go_2().scale_text();
        let report = window_line(legion_go_2());

        let fields = window_fields(&report).unwrap();

        assert_eq!(
            fields,
            BTreeMap::from([
                ("screen", size.as_str()),
                ("before", "800x600"),
                ("after", size.as_str()),
                ("fit", "yes"),
                ("scale", scale.as_str()),
            ])
        );
    }

    #[test]
    fn the_window_line_parser_reads_a_line_without_a_scale() {
        let size = size_text(legion_go_2());
        let report = format!(
            "22:32:09 UTC  scan: files=114 errors=0\n\
             22:32:10 UTC  window: screen={size} before=800x600 after={size} fit=yes\n"
        );

        let fields = window_fields(&report).unwrap();

        assert_eq!(fields.get("screen"), Some(&size.as_str()));
        assert_eq!(fields.get("fit"), Some(&"yes"));
        assert_eq!(fields.get("scale"), None);
    }

    #[test]
    fn the_window_line_parser_finds_nothing_without_a_window_line() {
        assert_eq!(
            window_fields("22:32:09 UTC  scan: files=114 errors=0\n"),
            None
        );
    }

    #[test]
    fn a_window_line_at_the_profiles_size_and_scale_passes() {
        assert!(window_failures(&window_line(legion_go_2()), legion_go_2()).is_empty());
    }

    #[test]
    fn a_window_line_at_another_size_fails_screen_and_after() {
        let size = size_text(legion_go_2());
        let report = format!(
            "22:32:10 UTC  window: screen=1280x800 before=800x600 after=1280x720 fit=yes scale={}\n",
            legion_go_2().scale_text()
        );

        let failures: Vec<String> = window_failures(&report, legion_go_2())
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            failures,
            [
                format!(
                    "the session report's `window:` line has `screen=1280x800`, not \
                     `screen={size}` of legion-go-2"
                ),
                format!(
                    "the session report's `window:` line has `after=1280x720`, not \
                     `after={size}` of legion-go-2"
                ),
            ]
        );
    }

    #[test]
    fn a_window_line_at_another_scale_fails_scale() {
        let size = size_text(legion_go_2());
        let report = format!(
            "22:32:10 UTC  window: screen={size} before=800x600 after={size} fit=yes scale=1\n"
        );

        let failures = window_failures(&report, legion_go_2());

        assert!(
            matches!(
                failures.as_slice(),
                [CheckFailure::WrongWindowKey { key: "scale", found, expected, .. }]
                    if found == "1" && *expected == legion_go_2().scale_text()
            ),
            "{failures:?}"
        );
    }

    #[test]
    fn a_window_line_without_a_scale_fails_naming_it() {
        let size = size_text(legion_go_2());
        let report =
            format!("22:32:10 UTC  window: screen={size} before=800x600 after={size} fit=yes\n");

        let failures = window_failures(&report, legion_go_2());

        assert!(
            matches!(
                failures.as_slice(),
                [CheckFailure::MissingWindowKey { key: "scale" }]
            ),
            "{failures:?}"
        );
    }

    #[test]
    fn a_report_without_a_window_line_fails() {
        let failures = window_failures("22:32:09 UTC  startup: files=114\n", legion_go_2());

        assert!(
            matches!(failures.as_slice(), [CheckFailure::NoWindowLine]),
            "{failures:?}"
        );
    }

    /// The `tracks:` report line of the clip playing, as Shuriken writes it.
    const CLIP_TRACKS_LINE: &str = "22:32:14 UTC  tracks: rule=japanese audio=1 audio_lang=jpn \
        audio_codec=flac audio_channels=2 sub=1 sub_lang=eng sub_title=\"Full Subtitles\" \
        sub_external=no\n";

    /// The text of each failure of the `tracks:` line in `report`.
    fn tracks_failure_texts(report: &str) -> Vec<String> {
        tracks_failures(report)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn the_tracks_line_of_the_clip_passes() {
        let failures = tracks_failures(CLIP_TRACKS_LINE);

        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn a_tracks_line_chosen_by_the_defaults_rule_fails_naming_the_rule() {
        let report = CLIP_TRACKS_LINE.replace("rule=japanese", "rule=defaults");

        assert_eq!(
            tracks_failure_texts(&report),
            ["the session report's `tracks:` line has no `rule=japanese`"]
        );
    }

    #[test]
    fn a_tracks_line_of_other_tracks_fails_naming_each_missing_field() {
        let report = "22:32:14 UTC  tracks: rule=defaults audio=1 audio_lang=eng \
                      audio_codec=eac3 audio_channels=6 sub=no sub_lang=none sub_title=none \
                      sub_external=none\n";

        assert_eq!(
            tracks_failure_texts(report),
            [
                "the session report's `tracks:` line has no `rule=japanese`",
                "the session report's `tracks:` line has no `audio_lang=jpn`",
                "the session report's `tracks:` line has no `sub_lang=eng`",
                "the session report's `tracks:` line has no `sub_title=\"Full Subtitles\"`",
            ]
        );
    }

    #[test]
    fn only_whole_tracks_fields_match() {
        let report = CLIP_TRACKS_LINE
            .replace("audio_lang=jpn", "audio_lang=jpn-JP")
            .replace("\"Full Subtitles\"", "\"Full Subtitles (SDH)\"");

        assert_eq!(
            tracks_failure_texts(&report),
            [
                "the session report's `tracks:` line has no `audio_lang=jpn`",
                "the session report's `tracks:` line has no `sub_title=\"Full Subtitles\"`",
            ]
        );
    }

    #[test]
    fn only_the_first_tracks_line_counts() {
        let defaults = CLIP_TRACKS_LINE.replace("rule=japanese", "rule=defaults");

        assert_eq!(
            tracks_failure_texts(&format!("{defaults}{CLIP_TRACKS_LINE}")),
            ["the session report's `tracks:` line has no `rule=japanese`"]
        );
    }

    #[test]
    fn a_report_without_a_tracks_line_fails() {
        let failures = tracks_failures(&window_line(legion_go_2()));

        assert!(
            matches!(failures.as_slice(), [CheckFailure::NoTracksLine]),
            "{failures:?}"
        );
        assert_eq!(
            failures[0].to_string(),
            "the session report has no `tracks:` line"
        );
    }

    fn pixels_of(color_type: png::ColorType, bit_depth: png::BitDepth, data: &[u8]) -> Pixels {
        Pixels {
            width: 2,
            height: 1,
            color_type,
            bit_depth,
            data: data.to_vec(),
        }
    }

    #[test]
    fn pixels_with_no_lit_colour_channel_are_black_whatever_their_alpha() {
        let rgba = [0, 0, 0, 255, 0, 0, 0, 0];

        assert!(pixels_of(png::ColorType::Rgba, png::BitDepth::Eight, &rgba).is_black());
    }

    #[test]
    fn one_lit_channel_of_one_pixel_makes_the_screen_not_black() {
        for lit in 0..3 {
            for pixel in 0..2 {
                let mut rgba = [0, 0, 0, 255, 0, 0, 0, 255];
                rgba[pixel * 4 + lit] = 1;

                assert!(
                    !pixels_of(png::ColorType::Rgba, png::BitDepth::Eight, &rgba).is_black(),
                    "channel {lit} of pixel {pixel}"
                );
            }
        }
    }

    #[test]
    fn an_alpha_channel_alone_does_not_light_a_screen() {
        let grayscale_alpha = [0, 255, 0, 255];

        assert!(
            pixels_of(
                png::ColorType::GrayscaleAlpha,
                png::BitDepth::Eight,
                &grayscale_alpha
            )
            .is_black()
        );
    }

    #[test]
    fn a_pixel_lit_in_its_low_byte_of_sixteen_bits_is_not_black() {
        let black = [0; 12];
        let mut lit = black;
        lit[11] = 1;

        assert!(pixels_of(png::ColorType::Rgb, png::BitDepth::Sixteen, &black).is_black());
        assert!(!pixels_of(png::ColorType::Rgb, png::BitDepth::Sixteen, &lit).is_black());
    }

    #[test]
    fn an_indexed_image_is_never_black() {
        assert!(!pixels_of(png::ColorType::Indexed, png::BitDepth::Eight, &[0, 0]).is_black());
    }

    /// Writes a 2x2 RGBA PNG whose pixels are all `value`.
    fn write_png(path: &Path, value: u8) {
        let mut encoder = png::Encoder::new(File::create(path).unwrap(), 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[value; 16]).unwrap();
        writer.finish().unwrap();
    }

    /// An evidence folder with one screenshot for each of `steps`, filled with that step's value
    /// in `values`, and a session report at the default profile that played the clip.
    pub(crate) fn evidence(steps: &[Step], values: &[u8]) -> TempDir {
        assert_eq!(steps.len(), values.len(), "one value for each step");
        let folder = TempDir::new().unwrap();
        for (index, (step, value)) in steps.iter().zip(values).enumerate() {
            let name = run::step_name(index + 1, &step.name);
            write_png(&folder.path().join(format!("{name}.png")), *value);
        }
        fs::write(
            folder.path().join(SESSION_REPORT),
            format!("{}{CLIP_TRACKS_LINE}", window_line(default_profile())),
        )
        .unwrap();
        folder
    }

    /// Four steps whose keys are empty, as the check reads only their names.
    fn four_steps() -> Vec<Step> {
        ["start", "move-right", "to-seasons", "into-grid"]
            .map(|name| Step {
                name: name.to_owned(),
                keys: Vec::new(),
            })
            .to_vec()
    }

    /// The text of each failure the check of [`four_steps`] finds in `folder`.
    fn failure_texts(folder: &Path) -> Vec<String> {
        check(default_profile(), &four_steps(), folder)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn evidence_whose_steps_change_the_screen_passes() {
        let folder = evidence(&four_steps(), &[1, 2, 3, 4]);

        let failures = check(default_profile(), &four_steps(), folder.path());

        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn a_step_with_the_pixels_of_the_step_before_fails() {
        let folder = evidence(&four_steps(), &[1, 1, 3, 4]);

        assert_eq!(
            failure_texts(folder.path()),
            ["`02-move-right.png` has the pixels of `01-start.png`"]
        );
    }

    #[test]
    fn a_last_step_with_the_pixels_of_the_step_before_fails() {
        let folder = evidence(&four_steps(), &[1, 2, 3, 3]);

        assert_eq!(
            failure_texts(folder.path()),
            ["`04-into-grid.png` has the pixels of `03-to-seasons.png`"]
        );
    }

    #[test]
    fn a_step_with_the_pixels_of_an_earlier_step_fails() {
        let folder = evidence(&four_steps(), &[1, 2, 3, 1]);

        assert_eq!(
            failure_texts(folder.path()),
            ["`04-into-grid.png` has the pixels of `01-start.png`"]
        );
    }

    #[test]
    fn four_screenshots_with_the_same_pixels_fail_every_pair_in_step_order() {
        let folder = evidence(&four_steps(), &[1, 1, 1, 1]);

        assert_eq!(
            failure_texts(folder.path()),
            [
                "`02-move-right.png` has the pixels of `01-start.png`",
                "`03-to-seasons.png` has the pixels of `01-start.png`",
                "`04-into-grid.png` has the pixels of `01-start.png`",
                "`03-to-seasons.png` has the pixels of `02-move-right.png`",
                "`04-into-grid.png` has the pixels of `02-move-right.png`",
                "`04-into-grid.png` has the pixels of `03-to-seasons.png`",
            ]
        );
    }

    #[test]
    fn screenshots_that_differ_only_in_their_file_bytes_have_the_same_pixels() {
        let folder = evidence(&four_steps(), &[1, 2, 3, 4]);
        let move_right = folder.path().join("02-move-right.png");
        let mut encoder = png::Encoder::new(File::create(&move_right).unwrap(), 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .add_text_chunk("Comment".to_owned(), "move-right".to_owned())
            .unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[1; 16]).unwrap();
        writer.finish().unwrap();
        assert_ne!(
            fs::read(&move_right).unwrap(),
            fs::read(folder.path().join("01-start.png")).unwrap()
        );

        assert_eq!(
            failure_texts(folder.path()),
            ["`02-move-right.png` has the pixels of `01-start.png`"]
        );
    }

    #[test]
    fn a_missing_screenshot_fails_once_naming_it() {
        let folder = evidence(&four_steps(), &[1, 2, 3, 4]);
        fs::remove_file(folder.path().join("04-into-grid.png")).unwrap();

        let failures = check(default_profile(), &four_steps(), folder.path());

        assert!(
            matches!(
                failures.as_slice(),
                [CheckFailure::UnreadableScreenshot { screenshot, .. }]
                    if screenshot.ends_with("04-into-grid.png")
            ),
            "{failures:?}"
        );
    }

    #[test]
    fn a_missing_session_report_fails() {
        let folder = evidence(&four_steps(), &[1, 2, 3, 4]);
        fs::remove_file(folder.path().join(SESSION_REPORT)).unwrap();

        let failures = check(default_profile(), &four_steps(), folder.path());

        assert!(
            matches!(failures.as_slice(), [CheckFailure::UnreadableReport { .. }]),
            "{failures:?}"
        );
    }

    #[test]
    fn a_wrong_window_line_fails_the_check_beside_unchanged_screens() {
        let folder = evidence(&four_steps(), &[1, 1, 3, 3]);
        let size = size_text(default_profile());
        fs::write(
            folder.path().join(SESSION_REPORT),
            format!("22:32:10 UTC  window: screen={size} after={size}\n{CLIP_TRACKS_LINE}"),
        )
        .unwrap();

        let failures = check(default_profile(), &four_steps(), folder.path());

        assert!(
            matches!(
                failures.as_slice(),
                [
                    CheckFailure::Unchanged { .. },
                    CheckFailure::Unchanged { .. },
                    CheckFailure::MissingWindowKey { key: "scale" },
                ]
            ),
            "{failures:?}"
        );
    }

    #[test]
    fn a_report_that_played_other_tracks_fails_the_check() {
        let folder = evidence(&four_steps(), &[1, 2, 3, 4]);
        let report = folder.path().join(SESSION_REPORT);
        let other_subtitles = fs::read_to_string(&report)
            .unwrap()
            .replace("sub_lang=eng", "sub_lang=ger");
        fs::write(&report, other_subtitles).unwrap();

        assert_eq!(
            failure_texts(folder.path()),
            ["the session report's `tracks:` line has no `sub_lang=eng`"]
        );
    }

    #[test]
    fn a_report_without_a_tracks_line_fails_the_check() {
        let folder = evidence(&four_steps(), &[1, 2, 3, 4]);
        fs::write(
            folder.path().join(SESSION_REPORT),
            window_line(default_profile()),
        )
        .unwrap();

        assert_eq!(
            failure_texts(folder.path()),
            ["the session report has no `tracks:` line"]
        );
    }
}
