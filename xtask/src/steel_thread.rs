//! The Layer B steel-thread checks `cargo xtask ui-check` runs on a profile's evidence: each
//! step showed its own screen, and Shuriken drew at the profile's size and scale
//! (`specs/003-ui-test-harness.md`, ST-2).

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};

use xtask::profiles::Profile;

use crate::run::{self, SESSION_REPORT, WINDOW_LABEL};

/// The screenshots of the steel-thread steps, in step order. Each step focuses another row, so
/// no two of them may share their pixels.
const STEEL_THREAD_SCREENSHOTS: [&str; 4] = [
    "01-start.png",
    "02-move-down.png",
    "03-page-down.png",
    "04-move-up.png",
];

#[derive(Debug, thiserror::Error)]
pub enum CheckFailure {
    #[error("cannot read the screenshot {}: {source}", screenshot.display())]
    UnreadableScreenshot {
        screenshot: PathBuf,
        source: png::DecodingError,
    },
    #[error("`{later}` has the pixels of `{earlier}`")]
    Unchanged {
        earlier: &'static str,
        later: &'static str,
    },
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
}

/// Checks the evidence a run left in `evidence` at `profile`, returning every failed check.
#[must_use]
pub fn check(profile: &Profile, evidence: &Path) -> Vec<CheckFailure> {
    let mut failures = Vec::new();
    let mut screens = Vec::new();
    for screenshot in STEEL_THREAD_SCREENSHOTS {
        match pixels(&evidence.join(screenshot)) {
            Ok(pixels) => screens.push((screenshot, pixels)),
            Err(failure) => failures.push(failure),
        }
    }
    failures.extend(unchanged_screens(&screens));
    let report = evidence.join(SESSION_REPORT);
    match fs::read_to_string(&report) {
        Ok(text) => failures.extend(window_failures(&text, profile)),
        Err(source) => failures.push(CheckFailure::UnreadableReport { report, source }),
    }
    failures
}

/// A failure for every pair of `screens`, earlier then later in step order, with equal pixels.
fn unchanged_screens(screens: &[(&'static str, Pixels)]) -> Vec<CheckFailure> {
    let mut failures = Vec::new();
    for (index, (earlier, earlier_pixels)) in screens.iter().enumerate() {
        for (later, later_pixels) in &screens[index + 1..] {
            if later_pixels == earlier_pixels {
                failures.push(CheckFailure::Unchanged { earlier, later });
            }
        }
    }
    failures
}

/// A decoded image: what two screenshots must share to show the same screen.
#[derive(Debug, PartialEq, Eq)]
struct Pixels {
    width: u32,
    height: u32,
    color_type: png::ColorType,
    bit_depth: png::BitDepth,
    data: Vec<u8>,
}

fn pixels(screenshot: &Path) -> Result<Pixels, CheckFailure> {
    let unreadable = |source| CheckFailure::UnreadableScreenshot {
        screenshot: screenshot.to_owned(),
        source,
    };
    let file = File::open(screenshot)
        .map_err(png::DecodingError::from)
        .map_err(unreadable)?;
    let mut reader = png::Decoder::new(BufReader::new(file))
        .read_info()
        .map_err(unreadable)?;
    let size = reader
        .output_buffer_size()
        .ok_or(png::DecodingError::LimitsExceeded)
        .map_err(unreadable)?;
    let mut data = vec![0; size];
    let frame = reader.next_frame(&mut data).map_err(unreadable)?;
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

/// The `key=value` fields of the `window:` line in `report`, by key, if it has that line.
fn window_fields(report: &str) -> Option<BTreeMap<&str, &str>> {
    let entry = run::report_entry(report, WINDOW_LABEL)?;
    Some(
        entry
            .split_whitespace()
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

    /// Writes a 2x2 RGBA PNG whose pixels are all `value`.
    fn write_png(path: &Path, value: u8) {
        let mut encoder = png::Encoder::new(File::create(path).unwrap(), 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[value; 16]).unwrap();
        writer.finish().unwrap();
    }

    /// An evidence folder with the four steel-thread screenshots, each filled with its value, and
    /// a session report at the default profile.
    pub(crate) fn evidence(values: [u8; 4]) -> TempDir {
        let folder = TempDir::new().unwrap();
        let names = ["01-start", "02-move-down", "03-page-down", "04-move-up"];
        for (name, value) in names.iter().zip(values) {
            write_png(&folder.path().join(format!("{name}.png")), value);
        }
        fs::write(
            folder.path().join(SESSION_REPORT),
            window_line(default_profile()),
        )
        .unwrap();
        folder
    }

    #[test]
    fn evidence_whose_steps_change_the_screen_passes() {
        let folder = evidence([1, 2, 3, 4]);

        let failures = check(default_profile(), folder.path());

        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn a_move_down_with_the_pixels_of_start_fails() {
        let folder = evidence([1, 1, 3, 4]);

        let failures: Vec<String> = check(default_profile(), folder.path())
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            failures,
            ["`02-move-down.png` has the pixels of `01-start.png`"]
        );
    }

    #[test]
    fn a_move_up_with_the_pixels_of_page_down_fails() {
        let folder = evidence([1, 2, 3, 3]);

        let failures: Vec<String> = check(default_profile(), folder.path())
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            failures,
            ["`04-move-up.png` has the pixels of `03-page-down.png`"]
        );
    }

    #[test]
    fn a_move_up_with_the_pixels_of_start_fails() {
        let folder = evidence([1, 2, 3, 1]);

        let failures: Vec<String> = check(default_profile(), folder.path())
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            failures,
            ["`04-move-up.png` has the pixels of `01-start.png`"]
        );
    }

    #[test]
    fn four_screenshots_with_the_same_pixels_fail_every_pair_in_step_order() {
        let folder = evidence([1, 1, 1, 1]);

        let failures: Vec<String> = check(default_profile(), folder.path())
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            failures,
            [
                "`02-move-down.png` has the pixels of `01-start.png`",
                "`03-page-down.png` has the pixels of `01-start.png`",
                "`04-move-up.png` has the pixels of `01-start.png`",
                "`03-page-down.png` has the pixels of `02-move-down.png`",
                "`04-move-up.png` has the pixels of `02-move-down.png`",
                "`04-move-up.png` has the pixels of `03-page-down.png`",
            ]
        );
    }

    #[test]
    fn screenshots_that_differ_only_in_their_file_bytes_have_the_same_pixels() {
        let folder = evidence([1, 2, 3, 4]);
        let move_down = folder.path().join("02-move-down.png");
        let mut encoder = png::Encoder::new(File::create(&move_down).unwrap(), 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .add_text_chunk("Comment".to_owned(), "move-down".to_owned())
            .unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[1; 16]).unwrap();
        writer.finish().unwrap();
        assert_ne!(
            fs::read(&move_down).unwrap(),
            fs::read(folder.path().join("01-start.png")).unwrap()
        );

        let failures = check(default_profile(), folder.path());

        assert!(
            matches!(
                failures.as_slice(),
                [CheckFailure::Unchanged {
                    later: "02-move-down.png",
                    ..
                }]
            ),
            "{failures:?}"
        );
    }

    #[test]
    fn a_missing_screenshot_fails_once_naming_it() {
        let folder = evidence([1, 2, 3, 4]);
        fs::remove_file(folder.path().join("04-move-up.png")).unwrap();

        let failures = check(default_profile(), folder.path());

        assert!(
            matches!(
                failures.as_slice(),
                [CheckFailure::UnreadableScreenshot { screenshot, .. }]
                    if screenshot.ends_with("04-move-up.png")
            ),
            "{failures:?}"
        );
    }

    #[test]
    fn a_missing_session_report_fails() {
        let folder = evidence([1, 2, 3, 4]);
        fs::remove_file(folder.path().join(SESSION_REPORT)).unwrap();

        let failures = check(default_profile(), folder.path());

        assert!(
            matches!(failures.as_slice(), [CheckFailure::UnreadableReport { .. }]),
            "{failures:?}"
        );
    }

    #[test]
    fn a_wrong_window_line_fails_the_check_beside_unchanged_screens() {
        let folder = evidence([1, 1, 3, 3]);
        let size = size_text(default_profile());
        fs::write(
            folder.path().join(SESSION_REPORT),
            format!("22:32:10 UTC  window: screen={size} after={size}\n"),
        )
        .unwrap();

        let failures = check(default_profile(), folder.path());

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
}
