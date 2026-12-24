//! The comparison of two folders of Layer A renders, and the checks of a folder of renders
//! against the hash files.
//!
//! Each folder holds `<profile>/<state>.png`. The comparison finds which states changed, were added
//! or were removed between them, and the images of each (`specs/021-pixel-hashes.md`, FR-8). The
//! two checks find the lines no state drew and the renders that differ from their line (FR-9), and
//! the summary text says what all of them found (FR-9, FR-12).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::hash_file::{self, HashFileError};
use crate::pixel_hash::{PngError, Render, read_png, write_png};

const SAME: [u8; 4] = [0, 0, 0, 255];
const DIFFERENT: [u8; 4] = [255, 0, 0, 255];
const DRAWN_DIFFERENTLY_WARNING: &str =
    "This machine does not draw the base as recorded (003 NFR-2).";

/// One state: a screen in one state at one profile, such as `seasons` at `tv-1080`. Its text is
/// `<profile>/<state>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct StateId {
    pub profile: String,
    pub state: String,
}

impl fmt::Display for StateId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.profile, self.state)
    }
}

/// A state whose render differs between the two folders: how many of the after image's pixels
/// differ from the before image, or have no pixel there, out of all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub id: StateId,
    pub differing: u64,
    pub total: u64,
}

/// Reads `<profile>/<state>: <differing> of <total> pixels, <share>%`, the share with two decimals.
impl fmt::Display for Change {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let share = if self.total == 0 {
            0.0
        } else {
            pixels_f64(self.differing) * 100.0 / pixels_f64(self.total)
        };
        write!(
            formatter,
            "{}: {} of {} pixels, {share:.2}%",
            self.id, self.differing, self.total
        )
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "exact up to 2^53; past it rounds to the nearest f64"
)]
fn pixels_f64(pixels: u64) -> f64 {
    pixels as f64
}

/// What differs between two folders of renders: the states both hold whose render differs, the
/// states the after folder alone holds, and the states the before folder alone holds. Each list
/// is sorted by profile, then by state.
///
/// [`compare`] fills the first three lists. [`undrawn`] fills `undrawn` and [`drawn_differently`]
/// fills `drawn_differently`: they compare with the hash files, not with the other folder.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub changed: Vec<Change>,
    pub added: Vec<StateId>,
    pub removed: Vec<StateId>,
    pub undrawn: Vec<StateId>,
    pub drawn_differently: Vec<StateId>,
}

impl Report {
    /// The text of `summary.md` for a comparison with `base`: the heading, then the five lists in
    /// FR-9's order, each entry as `- <profile>/<state>` and an empty list as `none`. A changed
    /// entry ends with its differing pixels and their share. When `drawn_differently` holds a
    /// state, the first line says this machine does not draw the base as recorded (FR-12).
    #[must_use]
    pub fn summary(&self, base: &str) -> String {
        let mut blocks = Vec::new();
        if !self.drawn_differently.is_empty() {
            blocks.push(DRAWN_DIFFERENTLY_WARNING.to_owned());
        }
        blocks.push(format!("# ui-diff against {base}"));
        blocks.push(section(
            "drawn differently on this machine (003 NFR-2)",
            &self.drawn_differently,
        ));
        blocks.push(section("changed", &self.changed));
        blocks.push(section("added", &self.added));
        blocks.push(section("removed", &self.removed));
        blocks.push(section("lines no state drew", &self.undrawn));
        blocks.join("\n\n") + "\n"
    }
}

fn section(heading: &str, entries: &[impl fmt::Display]) -> String {
    let lines = if entries.is_empty() {
        "none".to_owned()
    } else {
        entries
            .iter()
            .map(|entry| format!("- {entry}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    format!("## {heading}\n\n{lines}")
}

#[derive(Debug, thiserror::Error)]
pub enum DiffError {
    #[error("cannot list the renders in {}: {source}", folder.display())]
    List { folder: PathBuf, source: io::Error },
    #[error(transparent)]
    Png(#[from] PngError),
    #[error(transparent)]
    HashFile(#[from] HashFileError),
}

/// Compares the states of `before` and `after`. For each state both hold whose size or pixels
/// differ, writes `<state>.before.png`, `<state>.after.png` and `<state>.diff.png` to
/// `<output>/<profile>/`. The difference image is the size of the after image: red where a pixel
/// differs in any channel or the before image has no pixel, black elsewhere. For a state only
/// `after` holds, writes its `<state>.after.png` alone, and for a state only `before` holds, its
/// `<state>.before.png` alone.
///
/// # Errors
///
/// Returns [`DiffError::List`] when a folder cannot be listed, and [`DiffError::Png`] when a
/// render cannot be read or an image cannot be written.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
pub fn compare(before: &Path, after: &Path, output: &Path) -> Result<Report, DiffError> {
    let before_states = states(before)?;
    let after_states = states(after)?;
    let mut report = Report::default();
    for id in before_states.intersection(&after_states) {
        let before_render = read_png(&render_path(before, id))?;
        let after_render = read_png(&render_path(after, id))?;
        if before_render == after_render {
            continue;
        }
        let (difference, differing) = difference_image(&before_render, &after_render);
        write_render(&before_render, &image_path(output, id, "before"))?;
        write_render(&after_render, &image_path(output, id, "after"))?;
        write_png(
            after_render.width,
            after_render.height,
            &difference,
            &image_path(output, id, "diff"),
        )?;
        report.changed.push(Change {
            id: id.clone(),
            differing,
            total: u64::from(after_render.width) * u64::from(after_render.height),
        });
    }
    for id in after_states.difference(&before_states) {
        write_render(
            &read_png(&render_path(after, id))?,
            &image_path(output, id, "after"),
        )?;
        report.added.push(id.clone());
    }
    for id in before_states.difference(&after_states) {
        write_render(
            &read_png(&render_path(before, id))?,
            &image_path(output, id, "before"),
        )?;
        report.removed.push(id.clone());
    }
    Ok(report)
}

/// The states with a line in a hash file of `hashes` that no render in `after` draws, sorted by
/// profile, then by state. `hashes` is a folder of `<profile>.txt` hash files, such as
/// `tests/snapshots`, and `after` a folder of `<profile>/<state>.png` renders.
///
/// # Errors
///
/// Returns [`DiffError::List`] when `hashes` cannot be listed, and [`DiffError::HashFile`] when a
/// hash file cannot be read.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
pub fn undrawn(hashes: &Path, after: &Path) -> Result<Vec<StateId>, DiffError> {
    Ok(recorded_lines(hashes)?
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| !render_path(after, id).is_file())
        .collect())
}

/// The states whose render in `before` has another pixel hash than its line in a hash file of
/// `hashes`, sorted by profile, then by state. A render with no line, and a line with no render,
/// are skipped. `hashes` is a folder of `<profile>.txt` hash files, such as `tests/snapshots`, and
/// `before` a folder of `<profile>/<state>.png` renders.
///
/// # Errors
///
/// Returns [`DiffError::List`] when `hashes` cannot be listed, [`DiffError::HashFile`] when a hash
/// file cannot be read, and [`DiffError::Png`] when a render with a line cannot be read.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
pub fn drawn_differently(hashes: &Path, before: &Path) -> Result<Vec<StateId>, DiffError> {
    let mut differing = Vec::new();
    for (id, recorded) in recorded_lines(hashes)? {
        let path = render_path(before, &id);
        if path.is_file() && read_png(&path)?.hash() != recorded {
            differing.push(id);
        }
    }
    Ok(differing)
}

/// Every line of every `<profile>.txt` hash file in `hashes`, as its state and recorded hash,
/// sorted by profile, then by state.
fn recorded_lines(hashes: &Path) -> Result<Vec<(StateId, String)>, DiffError> {
    let mut files = BTreeMap::new();
    for path in list(hashes)? {
        if let (true, Some(profile)) = (
            hash_file::is_hash_file(&path),
            path.file_stem().and_then(|stem| stem.to_str()),
        ) {
            files.insert(profile.to_owned(), path);
        }
    }
    let mut lines = Vec::new();
    for (profile, file) in files {
        for (state, hash) in hash_file::read(&file)? {
            lines.push((
                StateId {
                    profile: profile.clone(),
                    state,
                },
                hash,
            ));
        }
    }
    Ok(lines)
}

fn image_path(output: &Path, id: &StateId, kind: &str) -> PathBuf {
    output
        .join(&id.profile)
        .join(format!("{}.{kind}.png", id.state))
}

fn write_render(render: &Render, path: &Path) -> Result<(), PngError> {
    write_png(render.width, render.height, &render.rgba, path)
}

fn render_path(folder: &Path, id: &StateId) -> PathBuf {
    folder.join(&id.profile).join(format!("{}.png", id.state))
}

fn list(folder: &Path) -> Result<Vec<PathBuf>, DiffError> {
    let list_error = |source| DiffError::List {
        folder: folder.to_owned(),
        source,
    };
    fs::read_dir(folder)
        .map_err(list_error)?
        .map(|entry| entry.map(|entry| entry.path()).map_err(list_error))
        .collect()
}

fn name_of(path: &Path) -> Option<&str> {
    path.file_name()?.to_str()
}

/// The states of the renders `<profile>/<state>.png` under `folder`. Anything else there, such as a
/// hash file beside the profile folders, is not a render.
fn states(folder: &Path) -> Result<BTreeSet<StateId>, DiffError> {
    let mut states = BTreeSet::new();
    for profile_folder in list(folder)?.into_iter().filter(|path| path.is_dir()) {
        let Some(profile) = name_of(&profile_folder) else {
            continue;
        };
        for render in list(&profile_folder)? {
            let is_png = render
                .extension()
                .is_some_and(|extension| extension == "png");
            let state = render.file_stem().and_then(|stem| stem.to_str());
            if let (true, true, Some(state)) = (render.is_file(), is_png, state) {
                states.insert(StateId {
                    profile: profile.to_owned(),
                    state: state.to_owned(),
                });
            }
        }
    }
    Ok(states)
}

/// The difference image of `after` against `before`, and how many of its pixels are red.
fn difference_image(before: &Render, after: &Render) -> (Vec<u8>, u64) {
    let mut image = Vec::with_capacity(after.rgba.len());
    let mut differing = 0;
    for y in 0..after.height {
        for x in 0..after.width {
            if pixel(before, x, y) == pixel(after, x, y) {
                image.extend_from_slice(&SAME);
            } else {
                image.extend_from_slice(&DIFFERENT);
                differing += 1;
            }
        }
    }
    (image, differing)
}

/// The red, green, blue and alpha bytes at column `x` and row `y` of `render`, if it has that pixel.
fn pixel(render: &Render, x: u32, y: u32) -> Option<&[u8]> {
    if x >= render.width || y >= render.height {
        return None;
    }
    let start = (y as usize * render.width as usize + x as usize) * 4;
    render.rgba.get(start..start + 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILE: &str = "tv-720";
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREY: [u8; 4] = [10, 20, 30, 255];
    const LIGHTER_GREY: [u8; 4] = [10, 20, 31, 255];
    const WHITE: [u8; 4] = [255, 255, 255, 255];

    fn render(width: u32, height: u32, pixels: &[[u8; 4]]) -> Render {
        assert_eq!(pixels.len(), width as usize * height as usize);
        Render {
            width,
            height,
            rgba: pixels.concat(),
        }
    }

    fn draw(folder: &Path, profile: &str, state: &str, render: &Render) {
        let path = folder.join(profile).join(format!("{state}.png"));
        write_png(render.width, render.height, &render.rgba, &path).unwrap();
    }

    fn state_id(profile: &str, state: &str) -> StateId {
        StateId {
            profile: profile.to_owned(),
            state: state.to_owned(),
        }
    }

    fn files_below(folder: &Path) -> Vec<String> {
        fn walk(folder: &Path, files: &mut Vec<String>, root: &Path) {
            let Ok(entries) = fs::read_dir(folder) else {
                return;
            };
            for entry in entries {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, files, root);
                } else {
                    let relative = path.strip_prefix(root).unwrap();
                    files.push(relative.to_string_lossy().into_owned());
                }
            }
        }
        let mut files = Vec::new();
        walk(folder, &mut files, folder);
        files.sort();
        files
    }

    /// Writes the hash file of `profile` in `hashes`, with the pixel hash of each render as the line
    /// of its state.
    fn write_hash_file(hashes: &Path, profile: &str, lines: &[(&str, &Render)]) {
        let lines = lines
            .iter()
            .map(|(state, render)| ((*state).to_owned(), render.hash()))
            .collect();
        fs::write(
            hashes.join(format!("{profile}.txt")),
            hash_file::render(&lines),
        )
        .unwrap();
    }

    struct Folders {
        before: tempfile::TempDir,
        after: tempfile::TempDir,
        output: tempfile::TempDir,
    }

    impl Folders {
        fn new() -> Self {
            Self {
                before: tempfile::tempdir().unwrap(),
                after: tempfile::tempdir().unwrap(),
                output: tempfile::tempdir().unwrap(),
            }
        }

        fn draw_both(&self, state: &str, before: &Render, after: &Render) {
            draw(self.before.path(), PROFILE, state, before);
            draw(self.after.path(), PROFILE, state, after);
        }

        fn compare(&self) -> Report {
            compare(self.before.path(), self.after.path(), self.output.path()).unwrap()
        }

        fn image(&self, state: &str, kind: &str) -> Render {
            let path = self
                .output
                .path()
                .join(PROFILE)
                .join(format!("{state}.{kind}.png"));
            read_png(&path).unwrap()
        }
    }

    #[test]
    fn a_changed_state_gets_three_images() {
        let folders = Folders::new();
        let before = render(2, 2, &[GREY, GREY, GREY, GREY]);
        let after = render(2, 2, &[GREY, LIGHTER_GREY, GREY, GREY]);
        folders.draw_both("seasons", &before, &after);

        let report = folders.compare();

        assert_eq!(
            report,
            Report {
                changed: vec![Change {
                    id: state_id(PROFILE, "seasons"),
                    differing: 1,
                    total: 4,
                }],
                ..Report::default()
            }
        );
        assert_eq!(
            files_below(folders.output.path()),
            [
                "tv-720/seasons.after.png",
                "tv-720/seasons.before.png",
                "tv-720/seasons.diff.png",
            ]
        );
        assert_eq!(folders.image("seasons", "before"), before);
        assert_eq!(folders.image("seasons", "after"), after);
        assert_eq!(
            folders.image("seasons", "diff"),
            render(2, 2, &[BLACK, RED, BLACK, BLACK])
        );
    }

    #[test]
    fn an_equal_state_gets_no_image() {
        let folders = Folders::new();
        let same = render(2, 1, &[GREY, WHITE]);
        folders.draw_both("seasons", &same, &same);
        draw(folders.before.path(), "tv-4k", "empty", &same);
        draw(folders.after.path(), "tv-4k", "empty", &same);

        let report = folders.compare();

        assert_eq!(report, Report::default());
        assert_eq!(files_below(folders.output.path()), Vec::<String>::new());
    }

    #[test]
    fn only_the_changed_state_of_two_gets_images() {
        let folders = Folders::new();
        let same = render(1, 1, &[GREY]);
        folders.draw_both("empty", &same, &same);
        folders.draw_both("seasons", &same, &render(1, 1, &[WHITE]));

        let report = folders.compare();

        assert_eq!(
            report.changed,
            [Change {
                id: state_id(PROFILE, "seasons"),
                differing: 1,
                total: 1,
            }]
        );
        assert_eq!(
            files_below(folders.output.path()),
            [
                "tv-720/seasons.after.png",
                "tv-720/seasons.before.png",
                "tv-720/seasons.diff.png",
            ]
        );
    }

    #[test]
    fn a_wider_state_is_red_past_the_before_image() {
        let folders = Folders::new();
        let before = render(2, 1, &[GREY, WHITE]);
        let after = render(3, 1, &[GREY, WHITE, WHITE]);
        folders.draw_both("seasons", &before, &after);

        let report = folders.compare();

        assert_eq!(
            report.changed,
            [Change {
                id: state_id(PROFILE, "seasons"),
                differing: 1,
                total: 3,
            }]
        );
        assert_eq!(
            folders.image("seasons", "diff"),
            render(3, 1, &[BLACK, BLACK, RED])
        );
    }

    #[test]
    fn a_wider_state_of_two_rows_is_red_past_the_before_image() {
        let folders = Folders::new();
        let before = render(1, 2, &[GREY, WHITE]);
        let after = render(2, 2, &[GREY, WHITE, WHITE, GREY]);
        folders.draw_both("seasons", &before, &after);

        let report = folders.compare();

        assert_eq!(
            report.changed,
            [Change {
                id: state_id(PROFILE, "seasons"),
                differing: 2,
                total: 4,
            }]
        );
        assert_eq!(
            folders.image("seasons", "diff"),
            render(2, 2, &[BLACK, RED, BLACK, RED])
        );
    }

    #[test]
    fn a_narrower_state_with_the_same_pixels_is_changed_with_no_red() {
        let folders = Folders::new();
        let before = render(2, 1, &[GREY, WHITE]);
        let after = render(1, 1, &[GREY]);
        folders.draw_both("seasons", &before, &after);

        let report = folders.compare();

        assert_eq!(
            report.changed,
            [Change {
                id: state_id(PROFILE, "seasons"),
                differing: 0,
                total: 1,
            }]
        );
        assert_eq!(folders.image("seasons", "diff"), render(1, 1, &[BLACK]));
    }

    #[test]
    fn the_same_bytes_in_another_shape_are_a_changed_state() {
        let folders = Folders::new();
        let before = render(2, 1, &[GREY, WHITE]);
        let after = render(1, 2, &[GREY, WHITE]);
        folders.draw_both("seasons", &before, &after);

        let report = folders.compare();

        assert_eq!(
            report.changed,
            [Change {
                id: state_id(PROFILE, "seasons"),
                differing: 1,
                total: 2,
            }]
        );
        assert_eq!(
            folders.image("seasons", "diff"),
            render(1, 2, &[BLACK, RED])
        );
    }

    #[test]
    fn a_pixel_that_differs_in_one_channel_alone_is_red() {
        for channel in 0..4 {
            let folders = Folders::new();
            let mut other = GREY;
            other[channel] ^= 1;
            folders.draw_both("seasons", &render(1, 1, &[GREY]), &render(1, 1, &[other]));

            let report = folders.compare();

            assert_eq!(report.changed.len(), 1, "channel {channel}");
            assert_eq!(report.changed[0].differing, 1, "channel {channel}");
            assert_eq!(
                folders.image("seasons", "diff"),
                render(1, 1, &[RED]),
                "channel {channel}"
            );
        }
    }

    #[test]
    fn changed_states_come_sorted_by_profile_then_state() {
        let folders = Folders::new();
        let before = render(1, 1, &[GREY]);
        let after = render(1, 1, &[WHITE]);
        for (profile, state) in [
            ("tv-720", "seasons"),
            ("ally", "seasons"),
            ("tv-720", "empty"),
        ] {
            draw(folders.before.path(), profile, state, &before);
            draw(folders.after.path(), profile, state, &after);
        }

        let report = folders.compare();

        let ids: Vec<_> = report.changed.into_iter().map(|change| change.id).collect();
        assert_eq!(
            ids,
            [
                state_id("ally", "seasons"),
                state_id("tv-720", "empty"),
                state_id("tv-720", "seasons"),
            ]
        );
    }

    #[test]
    fn an_added_state_gets_its_after_image_alone() {
        let folders = Folders::new();
        let same = render(1, 1, &[GREY]);
        let added = render(2, 1, &[GREY, WHITE]);
        draw(folders.before.path(), PROFILE, "seasons", &same);
        draw(folders.after.path(), PROFILE, "seasons", &same);
        draw(folders.after.path(), PROFILE, "episodes", &added);

        let report = folders.compare();

        assert_eq!(
            report,
            Report {
                added: vec![state_id(PROFILE, "episodes")],
                ..Report::default()
            }
        );
        assert_eq!(
            files_below(folders.output.path()),
            ["tv-720/episodes.after.png"]
        );
        assert_eq!(folders.image("episodes", "after"), added);
    }

    #[test]
    fn a_removed_state_gets_its_before_image_alone() {
        let folders = Folders::new();
        let same = render(1, 1, &[GREY]);
        let removed = render(1, 2, &[GREY, WHITE]);
        draw(folders.before.path(), PROFILE, "seasons", &same);
        draw(folders.after.path(), PROFILE, "seasons", &same);
        draw(folders.before.path(), PROFILE, "episodes", &removed);

        let report = folders.compare();

        assert_eq!(
            report,
            Report {
                removed: vec![state_id(PROFILE, "episodes")],
                ..Report::default()
            }
        );
        assert_eq!(
            files_below(folders.output.path()),
            ["tv-720/episodes.before.png"]
        );
        assert_eq!(folders.image("episodes", "before"), removed);
    }

    #[test]
    fn every_state_of_a_new_profile_is_added() {
        let folders = Folders::new();
        let grey = render(1, 1, &[GREY]);
        draw(folders.before.path(), PROFILE, "seasons", &grey);
        draw(folders.after.path(), PROFILE, "seasons", &grey);
        draw(folders.after.path(), "ally", "seasons", &grey);
        draw(folders.after.path(), "ally", "empty", &grey);

        let report = folders.compare();

        assert_eq!(
            report.added,
            [state_id("ally", "empty"), state_id("ally", "seasons")]
        );
        assert_eq!(
            files_below(folders.output.path()),
            ["ally/empty.after.png", "ally/seasons.after.png"]
        );
    }

    #[test]
    fn added_and_removed_states_come_sorted_by_profile_then_state() {
        let folders = Folders::new();
        let grey = render(1, 1, &[GREY]);
        for (profile, state) in [
            ("tv-720", "seasons"),
            ("ally", "seasons"),
            ("tv-720", "empty"),
        ] {
            draw(folders.before.path(), profile, state, &grey);
            draw(folders.after.path(), profile, state, &grey);
        }
        for (profile, state) in [("tv-720", "zebra"), ("ally", "zebra"), ("tv-720", "apple")] {
            draw(folders.before.path(), profile, state, &grey);
        }
        for (profile, state) in [("tv-4k", "zebra"), ("deck", "zebra"), ("tv-4k", "apple")] {
            draw(folders.after.path(), profile, state, &grey);
        }

        let report = folders.compare();

        assert_eq!(
            report.added,
            [
                state_id("deck", "zebra"),
                state_id("tv-4k", "apple"),
                state_id("tv-4k", "zebra"),
            ]
        );
        assert_eq!(
            report.removed,
            [
                state_id("ally", "zebra"),
                state_id("tv-720", "apple"),
                state_id("tv-720", "zebra"),
            ]
        );
    }

    #[test]
    fn files_that_are_not_renders_are_not_compared() {
        let folders = Folders::new();
        let grey = render(1, 1, &[GREY]);
        draw(folders.before.path(), PROFILE, "seasons", &grey);
        draw(folders.after.path(), PROFILE, "seasons", &grey);
        fs::write(folders.before.path().join("tv-720.txt"), "seasons 00\n").unwrap();
        fs::write(folders.before.path().join(PROFILE).join("notes.md"), "").unwrap();
        fs::write(folders.after.path().join(PROFILE).join("seasons.txt"), "").unwrap();

        assert_eq!(folders.compare(), Report::default());
    }

    #[test]
    fn a_missing_folder_fails_naming_it() {
        let folders = Folders::new();
        let missing = folders.before.path().join("no-such-folder");

        let error = compare(&missing, folders.after.path(), folders.output.path()).unwrap_err();

        assert!(matches!(error, DiffError::List { .. }), "{error}");
        assert!(error.to_string().contains("no-such-folder"), "{error}");
    }

    #[test]
    fn an_added_or_removed_render_that_is_not_a_png_fails_naming_its_path() {
        for side in ["before", "after"] {
            let folders = Folders::new();
            let alone = if side == "before" {
                folders.before.path()
            } else {
                folders.after.path()
            };
            fs::create_dir_all(alone.join(PROFILE)).unwrap();
            fs::write(alone.join(PROFILE).join("episodes.png"), "not an image").unwrap();

            let error = compare(
                folders.before.path(),
                folders.after.path(),
                folders.output.path(),
            )
            .unwrap_err();

            assert!(
                matches!(error, DiffError::Png(PngError::Decode { .. })),
                "{side}: {error}"
            );
            assert!(
                error.to_string().contains("episodes.png"),
                "{side}: {error}"
            );
        }
    }

    #[test]
    fn a_render_that_is_not_a_png_fails_naming_its_path() {
        let folders = Folders::new();
        let grey = render(1, 1, &[GREY]);
        draw(folders.before.path(), PROFILE, "other", &grey);
        draw(folders.after.path(), PROFILE, "other", &grey);
        let broken = folders.before.path().join(PROFILE).join("seasons.png");
        fs::write(&broken, "not an image").unwrap();
        draw(folders.after.path(), PROFILE, "seasons", &grey);

        let error = compare(
            folders.before.path(),
            folders.after.path(),
            folders.output.path(),
        )
        .unwrap_err();

        assert!(
            matches!(error, DiffError::Png(PngError::Decode { .. })),
            "{error}"
        );
        assert!(error.to_string().contains("seasons.png"), "{error}");
    }

    #[test]
    fn a_line_no_state_drew_is_listed() {
        let hashes = tempfile::tempdir().unwrap();
        let after = tempfile::tempdir().unwrap();
        let grey = render(1, 1, &[GREY]);
        write_hash_file(
            hashes.path(),
            PROFILE,
            &[("empty", &grey), ("seasons", &grey), ("zebra", &grey)],
        );
        write_hash_file(
            hashes.path(),
            "ally",
            &[("episodes", &grey), ("seasons", &grey)],
        );
        draw(after.path(), PROFILE, "seasons", &grey);
        draw(after.path(), "ally", "seasons", &grey);
        draw(after.path(), PROFILE, "has-no-line", &grey);
        draw(after.path(), "tv-4k", "seasons", &grey);

        let undrawn = undrawn(hashes.path(), after.path()).unwrap();

        assert_eq!(
            undrawn,
            [
                state_id("ally", "episodes"),
                state_id(PROFILE, "empty"),
                state_id(PROFILE, "zebra"),
            ]
        );
    }

    #[test]
    fn a_base_render_that_differs_from_its_line_is_listed() {
        let hashes = tempfile::tempdir().unwrap();
        let before = tempfile::tempdir().unwrap();
        let grey = render(1, 1, &[GREY]);
        let white = render(1, 1, &[WHITE]);
        let tall = render(1, 2, &[GREY, WHITE]);
        let wide = render(2, 1, &[GREY, WHITE]);
        write_hash_file(
            hashes.path(),
            PROFILE,
            &[
                ("empty", &grey),
                ("gone", &grey),
                ("seasons", &grey),
                ("shape", &wide),
            ],
        );
        write_hash_file(hashes.path(), "ally", &[("seasons", &grey)]);
        draw(before.path(), PROFILE, "empty", &white);
        draw(before.path(), PROFILE, "seasons", &grey);
        draw(before.path(), PROFILE, "shape", &tall);
        draw(before.path(), PROFILE, "has-no-line", &white);
        draw(before.path(), "ally", "seasons", &white);
        draw(before.path(), "tv-4k", "seasons", &white);

        let differing = drawn_differently(hashes.path(), before.path()).unwrap();

        assert_eq!(
            differing,
            [
                state_id("ally", "seasons"),
                state_id(PROFILE, "empty"),
                state_id(PROFILE, "shape"),
            ]
        );
    }

    #[test]
    fn a_render_whose_pixels_match_its_line_is_not_drawn_differently() {
        let hashes = tempfile::tempdir().unwrap();
        let before = tempfile::tempdir().unwrap();
        let grey = render(2, 1, &[GREY, WHITE]);
        write_hash_file(hashes.path(), PROFILE, &[("seasons", &grey)]);
        draw(before.path(), PROFILE, "seasons", &grey);

        assert_eq!(
            drawn_differently(hashes.path(), before.path()).unwrap(),
            Vec::<StateId>::new()
        );
        assert_eq!(
            undrawn(hashes.path(), before.path()).unwrap(),
            Vec::<StateId>::new()
        );
    }

    #[test]
    fn only_txt_files_are_hash_files() {
        let hashes = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let grey = render(1, 1, &[GREY]);
        write_hash_file(hashes.path(), PROFILE, &[("seasons", &grey)]);
        fs::write(hashes.path().join("notes.md"), "not a hash file\n").unwrap();
        fs::create_dir_all(hashes.path().join("ally.txt")).unwrap();

        assert_eq!(
            undrawn(hashes.path(), folder.path()).unwrap(),
            [state_id(PROFILE, "seasons")]
        );
        assert_eq!(
            drawn_differently(hashes.path(), folder.path()).unwrap(),
            Vec::<StateId>::new()
        );
    }

    #[test]
    fn a_hash_file_that_does_not_parse_fails_naming_the_file_and_line() {
        let hashes = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let grey = render(1, 1, &[GREY]);
        let line = format!("empty {}\nseasons short\n", grey.hash());
        fs::write(hashes.path().join("tv-720.txt"), line).unwrap();
        let errors = [
            undrawn(hashes.path(), folder.path()).unwrap_err(),
            drawn_differently(hashes.path(), folder.path()).unwrap_err(),
        ];

        for error in errors {
            assert!(
                matches!(error, DiffError::HashFile(HashFileError::Line { .. })),
                "{error}"
            );
            let text = error.to_string();
            assert!(text.contains("tv-720.txt, line 2"), "{text}");
        }
    }

    #[test]
    fn a_missing_hashes_folder_fails_naming_it() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("no-such-folder");
        let errors = [
            undrawn(&missing, folder.path()).unwrap_err(),
            drawn_differently(&missing, folder.path()).unwrap_err(),
        ];

        for error in errors {
            assert!(matches!(error, DiffError::List { .. }), "{error}");
            assert!(error.to_string().contains("no-such-folder"), "{error}");
        }
    }

    #[test]
    fn a_base_render_with_a_line_that_is_not_a_png_fails_naming_its_path() {
        let hashes = tempfile::tempdir().unwrap();
        let before = tempfile::tempdir().unwrap();
        let grey = render(1, 1, &[GREY]);
        write_hash_file(hashes.path(), PROFILE, &[("seasons", &grey)]);
        fs::create_dir_all(before.path().join(PROFILE)).unwrap();
        fs::write(
            before.path().join(PROFILE).join("seasons.png"),
            "not an image",
        )
        .unwrap();

        let error = drawn_differently(hashes.path(), before.path()).unwrap_err();

        assert!(
            matches!(error, DiffError::Png(PngError::Decode { .. })),
            "{error}"
        );
        assert!(error.to_string().contains("seasons.png"), "{error}");
    }

    fn change(profile: &str, state: &str, differing: u64, total: u64) -> Change {
        Change {
            id: state_id(profile, state),
            differing,
            total,
        }
    }

    #[test]
    fn summary_reads_none_for_each_empty_list() {
        let summary = Report::default().summary("2e84ffe");

        assert_eq!(
            summary,
            "# ui-diff against 2e84ffe\n\
             \n\
             ## drawn differently on this machine (003 NFR-2)\n\
             \n\
             none\n\
             \n\
             ## changed\n\
             \n\
             none\n\
             \n\
             ## added\n\
             \n\
             none\n\
             \n\
             ## removed\n\
             \n\
             none\n\
             \n\
             ## lines no state drew\n\
             \n\
             none\n"
        );
    }

    #[test]
    fn summary_warns_first() {
        let report = Report {
            drawn_differently: vec![state_id("ally", "seasons"), state_id(PROFILE, "empty")],
            ..Report::default()
        };

        let summary = report.summary("2e84ffe");

        assert_eq!(
            summary,
            "This machine does not draw the base as recorded (003 NFR-2).\n\
             \n\
             # ui-diff against 2e84ffe\n\
             \n\
             ## drawn differently on this machine (003 NFR-2)\n\
             \n\
             - ally/seasons\n\
             - tv-720/empty\n\
             \n\
             ## changed\n\
             \n\
             none\n\
             \n\
             ## added\n\
             \n\
             none\n\
             \n\
             ## removed\n\
             \n\
             none\n\
             \n\
             ## lines no state drew\n\
             \n\
             none\n"
        );
    }

    #[test]
    fn pixels_f64_pins_every_input() {
        assert_eq!(pixels_f64(3), 3.0);
        assert_eq!(pixels_f64(u64::MAX), 18_446_744_073_709_551_616.0);
    }

    #[test]
    fn summary_gives_a_share() {
        let report = Report {
            changed: vec![
                change("ally", "quarter", 1, 4),
                change("ally", "third", 1, 3),
                change("ally", "two-thirds", 2, 3),
                change("ally", "whole", 4, 4),
                change("ally", "none-of-none", 0, 0),
                change("tv-4k", "of-a-4k-screen", 1, 8_294_400),
            ],
            ..Report::default()
        };

        let summary = report.summary("2e84ffe");

        let changed: Vec<_> = summary
            .lines()
            .skip_while(|line| *line != "## changed")
            .skip(2)
            .take_while(|line| !line.is_empty())
            .collect();
        assert_eq!(
            changed,
            [
                "- ally/quarter: 1 of 4 pixels, 25.00%",
                "- ally/third: 1 of 3 pixels, 33.33%",
                "- ally/two-thirds: 2 of 3 pixels, 66.67%",
                "- ally/whole: 4 of 4 pixels, 100.00%",
                "- ally/none-of-none: 0 of 0 pixels, 0.00%",
                "- tv-4k/of-a-4k-screen: 1 of 8294400 pixels, 0.00%",
            ]
        );
    }

    #[test]
    fn a_report_names_each_state_under_its_own_list() {
        let report = Report {
            changed: vec![change(PROFILE, "seasons", 3, 12)],
            added: vec![state_id(PROFILE, "episodes"), state_id("tv-4k", "episodes")],
            removed: vec![state_id("ally", "old")],
            undrawn: vec![state_id("ally", "stale")],
            ..Report::default()
        };

        let summary = report.summary("main");

        assert_eq!(
            summary,
            "# ui-diff against main\n\
             \n\
             ## drawn differently on this machine (003 NFR-2)\n\
             \n\
             none\n\
             \n\
             ## changed\n\
             \n\
             - tv-720/seasons: 3 of 12 pixels, 25.00%\n\
             \n\
             ## added\n\
             \n\
             - tv-720/episodes\n\
             - tv-4k/episodes\n\
             \n\
             ## removed\n\
             \n\
             - ally/old\n\
             \n\
             ## lines no state drew\n\
             \n\
             - ally/stale\n"
        );
    }
}
