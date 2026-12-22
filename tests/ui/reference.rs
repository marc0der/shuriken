//! Compares renders with the pixel hashes kept in the repository, exactly
//! (`specs/021-pixel-hashes.md`, FR-3 and FR-4).

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, ErrorKind};
use std::path::{Path, PathBuf};

use slint::{Rgba8Pixel, SharedPixelBuffer};
use xtask::hash_file::{self, HashFileError};
use xtask::pixel_hash;
use xtask::profiles::{PROFILES, Profile};

pub type Image = SharedPixelBuffer<Rgba8Pixel>;

const MAX_CHANNEL_DIFFERENCE: u8 = 2;
const MAX_DIFFERING_PIXELS_PER_MILLE: usize = 1;
const DIFFERING: Rgba8Pixel = Rgba8Pixel::new(255, 0, 0, 255);
const MATCHING: Rgba8Pixel = Rgba8Pixel::new(0, 0, 0, 255);

#[derive(Debug, thiserror::Error)]
#[error(
    "the {screen} screen at {profile} does not match its reference: {problem}; \
     actual image {}, difference image {}",
    .actual.display(),
    .diff.display()
)]
pub struct Mismatch {
    pub profile: String,
    pub screen: String,
    pub problem: String,
    pub actual: PathBuf,
    pub diff: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum HashFailure {
    #[error(
        "the {screen} screen at {profile} does not match its recorded pixel hash: recorded {}, \
         actual {actual_hash}; actual image {}; run `cargo xtask ui-diff` to see the difference",
        .recorded.as_deref().unwrap_or("none (the state has no line)"),
        .actual.display()
    )]
    Mismatch {
        profile: String,
        screen: String,
        recorded: Option<String>,
        actual_hash: String,
        actual: PathBuf,
    },
    #[error(transparent)]
    File(#[from] HashFileError),
}

/// Panics with the [`HashFailure`] when the pixel hash of `image`, the `screen` drawn at
/// `profile`, is not the line of `screen` in `tests/snapshots/<profile>.txt`. Writes the actual
/// image to `ui-snapshots` in `CARGO_TARGET_TMPDIR`. With `SHURIKEN_UPDATE_SNAPSHOTS=1`, records
/// the hash as that line instead. With `SHURIKEN_UI_RENDERS` set to a folder, writes `image` there
/// as `<profile>/<screen>.png` and neither compares nor updates (`cargo xtask ui-diff`).
pub fn assert_matches_reference(image: &Image, profile: &Profile, screen: &str) {
    let renders = std::env::var_os("SHURIKEN_UI_RENDERS");
    if write_render_if_requested(image, profile, screen, renders.as_deref()) {
        return;
    }
    let hashes = hash_file::path(Path::new(env!("CARGO_MANIFEST_DIR")), profile.name);
    let output = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ui-snapshots");
    let update = update_requested(std::env::var_os("SHURIKEN_UPDATE_SNAPSHOTS").as_deref());
    if let Err(failure) = compare_hash(image, profile, screen, &hashes, &output, update) {
        panic!("{failure}");
    }
}

/// Whether `value`, the value of `SHURIKEN_UPDATE_SNAPSHOTS`, asks to record the pixel hash of
/// renders as their lines. Only `1` does.
fn update_requested(value: Option<&OsStr>) -> bool {
    value.is_some_and(|value| value == "1")
}

/// The folder `value`, the value of `SHURIKEN_UI_RENDERS`, asks to write renders to. An unset or
/// empty value asks for none.
fn renders_folder(value: Option<&OsStr>) -> Option<PathBuf> {
    value.filter(|value| !value.is_empty()).map(PathBuf::from)
}

/// Writes `image`, the `screen` drawn at `profile`, to `<folder>/<profile>/<screen>.png`.
///
/// # Panics
///
/// Panics when the image cannot be written.
fn write_render(image: &Image, profile: &Profile, screen: &str, folder: &Path) {
    let path = folder.join(profile.name).join(format!("{screen}.png"));
    pixel_hash::write_png(image.width(), image.height(), image.as_bytes(), &path)
        .unwrap_or_else(|error| panic!("{error}"));
}

/// Writes the render with [`write_render`] when `value`, the value of `SHURIKEN_UI_RENDERS`,
/// names a folder, and says whether it did.
fn write_render_if_requested(
    image: &Image,
    profile: &Profile,
    screen: &str,
    value: Option<&OsStr>,
) -> bool {
    let Some(folder) = renders_folder(value) else {
        return false;
    };
    write_render(image, profile, screen, &folder);
    true
}

/// The pixel hash of `image` (`specs/021-pixel-hashes.md`, FR-2).
pub fn hash_of(image: &Image) -> String {
    pixel_hash::pixel_hash(image.width(), image.height(), image.as_bytes())
}

/// Compares the pixel hash of `image`, the `screen` drawn at `profile`, with the line of `screen`
/// in the hash file `hashes`. With `update`, records the hash as that line instead. When the line
/// is missing or differs, writes `<screen>.actual.png` to `<output>/<profile>/`.
///
/// # Errors
///
/// Returns [`HashFailure::Mismatch`] when the line is missing or differs, and
/// [`HashFailure::File`] when the hash file cannot be read or recorded.
///
/// # Panics
///
/// Panics when the actual image cannot be written.
pub fn compare_hash(
    image: &Image,
    profile: &Profile,
    screen: &str,
    hashes: &Path,
    output: &Path,
    update: bool,
) -> Result<(), HashFailure> {
    let actual_hash = hash_of(image);
    if update {
        return Ok(hash_file::record(hashes, screen, &actual_hash)?);
    }
    let recorded = hash_file::read(hashes)?.remove(screen);
    if recorded.as_deref() == Some(actual_hash.as_str()) {
        return Ok(());
    }
    let actual = output
        .join(profile.name)
        .join(format!("{screen}.actual.png"));
    pixel_hash::write_png(image.width(), image.height(), image.as_bytes(), &actual)
        .unwrap_or_else(|error| panic!("{error}"));
    Err(HashFailure::Mismatch {
        profile: profile.name.to_owned(),
        screen: screen.to_owned(),
        recorded,
        actual_hash,
        actual,
    })
}

/// Compares `image`, the `screen` drawn at `profile`, with the reference at `reference`. With
/// `update`, writes `image` as the reference instead. When any pixel differs, writes
/// `<screen>.actual.png` and `<screen>.diff.png` to `<output>/<profile>/`, even when within
/// tolerance.
pub fn compare(
    image: &Image,
    profile: &Profile,
    screen: &str,
    reference: &Path,
    output: &Path,
    update: bool,
) -> Result<(), Mismatch> {
    if update {
        write_png(image, reference);
        return Ok(());
    }
    let (expected, problem) = match read_png(reference) {
        Ok(expected) if same_pixels(image, &expected) => return Ok(()),
        Ok(expected) => {
            let problem = tolerance_problem(image, &expected);
            (Some(expected), problem)
        }
        Err(problem) => (None, Some(problem)),
    };
    let diff = difference(image, expected.as_ref());
    if problem.is_none() && !diff.as_slice().contains(&DIFFERING) {
        return Ok(());
    }
    let folder = output.join(profile.name);
    let actual_path = folder.join(format!("{screen}.actual.png"));
    let diff_path = folder.join(format!("{screen}.diff.png"));
    write_png(image, &actual_path);
    write_png(&diff, &diff_path);
    match problem {
        None => Ok(()),
        Some(problem) => Err(Mismatch {
            profile: profile.name.to_owned(),
            screen: screen.to_owned(),
            problem,
            actual: actual_path,
            diff: diff_path,
        }),
    }
}

/// Whether `image` and `expected` hold the same pixels. It compares bytes, because the per-pixel
/// comparison is slow in unoptimised test builds (`specs/003-ui-test-harness.md`, NFR-1).
fn same_pixels(image: &Image, expected: &Image) -> bool {
    (image.width(), image.height()) == (expected.width(), expected.height())
        && image.as_bytes() == expected.as_bytes()
}

/// Says how `image` breaks the tolerance against `expected`, if it does.
fn tolerance_problem(image: &Image, expected: &Image) -> Option<String> {
    if (image.width(), image.height()) != (expected.width(), expected.height()) {
        return Some(format!(
            "the render is {}x{}, the reference {}x{}",
            image.width(),
            image.height(),
            expected.width(),
            expected.height()
        ));
    }
    let pairs = image.as_slice().iter().zip(expected.as_slice());
    let largest = pairs
        .clone()
        .map(|(actual, expected)| channel_difference(*actual, *expected))
        .max()
        .unwrap_or(0);
    if largest > MAX_CHANNEL_DIFFERENCE {
        return Some(format!(
            "a colour channel differs by {largest}, more than {MAX_CHANNEL_DIFFERENCE}"
        ));
    }
    let differing = pairs
        .filter(|(actual, expected)| actual != expected)
        .count();
    let total = image.as_slice().len();
    (differing * 1000 > total * MAX_DIFFERING_PIXELS_PER_MILLE)
        .then(|| format!("{differing} of {total} pixels differ, more than 0.1%"))
}

fn channel_difference(a: Rgba8Pixel, b: Rgba8Pixel) -> u8 {
    [
        a.r.abs_diff(b.r),
        a.g.abs_diff(b.g),
        a.b.abs_diff(b.b),
        a.a.abs_diff(b.a),
    ]
    .into_iter()
    .max()
    .unwrap_or(0)
}

/// Red where the images differ or only one of them has a pixel, black elsewhere. A missing
/// reference has no pixel.
fn difference(image: &Image, expected: Option<&Image>) -> Image {
    let pixel_at = |image: &Image, x: u32, y: u32| {
        (x < image.width() && y < image.height())
            .then(|| image.as_slice()[(y * image.width() + x) as usize])
    };
    let width = image.width().max(expected.map_or(0, Image::width));
    let height = image.height().max(expected.map_or(0, Image::height));
    let mut diff = Image::new(width, height);
    for (index, pixel) in diff.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (index as u32 % width, index as u32 / width);
        let actual = pixel_at(image, x, y);
        let expected = expected.and_then(|expected| pixel_at(expected, x, y));
        *pixel = if actual.is_some() && actual == expected {
            MATCHING
        } else {
            DIFFERING
        };
    }
    diff
}

fn read_png(path: &Path) -> Result<Image, String> {
    let file = File::open(path).map_err(|error| match error.kind() {
        ErrorKind::NotFound => format!("no reference image at {}", path.display()),
        _ => format!("cannot open the reference {}: {error}", path.display()),
    })?;
    let unreadable = |error: png::DecodingError| {
        format!("cannot read the reference {}: {error}", path.display())
    };
    let mut reader = png::Decoder::new(BufReader::new(file))
        .read_info()
        .map_err(unreadable)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("the reference {} is too large", path.display()))?;
    let mut bytes = vec![0; size];
    let frame = reader.next_frame(&mut bytes).map_err(unreadable)?;
    if (frame.color_type, frame.bit_depth) != (png::ColorType::Rgba, png::BitDepth::Eight) {
        return Err(format!(
            "the reference {} is not 8-bit RGBA",
            path.display()
        ));
    }
    Ok(Image::clone_from_slice(
        &bytes[..frame.buffer_size()],
        frame.width,
        frame.height,
    ))
}

/// Writes `image` to `path` as an 8-bit RGBA PNG, creating the folders on the way.
fn write_png(image: &Image, path: &Path) {
    let folder = path
        .parent()
        .expect("an image path names a file in a folder");
    fs::create_dir_all(folder)
        .unwrap_or_else(|error| panic!("cannot create {}: {error}", folder.display()));
    let file = File::create(path)
        .unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
    let mut encoder = png::Encoder::new(BufWriter::new(file), image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(image.as_bytes())?;
            writer.finish()
        })
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", path.display()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use xtask::profiles::profile;

    fn grey(width: u32, height: u32) -> Image {
        let mut image = Image::new(width, height);
        image
            .make_mut_slice()
            .fill(Rgba8Pixel::new(100, 100, 100, 255));
        image
    }

    fn with_pixels_off_by_one(image: &Image, count: usize) -> Image {
        let mut changed = image.clone();
        for pixel in &mut changed.make_mut_slice()[..count] {
            pixel.g += 1;
        }
        changed
    }

    fn compare_with_reference(image: &Image, reference: &Image) -> Result<(), Mismatch> {
        let folder = tempfile::tempdir().unwrap();
        let profile = profile("tv-720").unwrap();
        let reference_path = folder.path().join("reference.png");
        compare(
            reference,
            profile,
            "grey",
            &reference_path,
            folder.path(),
            true,
        )
        .unwrap();
        compare(
            image,
            profile,
            "grey",
            &reference_path,
            folder.path(),
            false,
        )
    }

    #[test]
    fn update_writes_the_reference_and_its_folders() {
        let folder = tempfile::tempdir().unwrap();
        let reference_path = folder.path().join("tv-720").join("grey.png");
        let image = with_pixels_off_by_one(&grey(3, 2), 1);

        compare(
            &image,
            profile("tv-720").unwrap(),
            "grey",
            &reference_path,
            folder.path(),
            true,
        )
        .unwrap();

        let read = read_png(&reference_path).unwrap();
        assert_eq!((read.width(), read.height()), (3, 2));
        assert_eq!(read.as_slice(), image.as_slice());
    }

    #[test]
    fn update_is_requested_by_1_alone() {
        assert!(update_requested(Some(OsStr::new("1"))));
        assert!(!update_requested(Some(OsStr::new("0"))));
        assert!(!update_requested(None));
    }

    #[test]
    fn renders_are_requested_by_a_folder_alone() {
        assert_eq!(renders_folder(None), None);
        assert_eq!(renders_folder(Some(OsStr::new(""))), None);
        assert_eq!(
            renders_folder(Some(OsStr::new("target/renders"))),
            Some(PathBuf::from("target/renders"))
        );
        assert_eq!(
            renders_folder(Some(OsStr::new("1"))),
            Some(PathBuf::from("1"))
        );
    }

    #[test]
    fn a_render_is_written_as_profile_and_state() {
        let folder = tempfile::tempdir().unwrap();
        let image = with_pixels_off_by_one(&grey(3, 2), 1);

        write_render(&image, profile("tv-720").unwrap(), "grey", folder.path());

        let written = pixel_hash::read_png(&folder.path().join("tv-720").join("grey.png")).unwrap();
        assert_eq!((written.width, written.height), (3, 2));
        assert_eq!(written.hash(), hash_of(&image));
    }

    #[test]
    fn a_requested_render_is_written_and_reported() {
        let folder = tempfile::tempdir().unwrap();

        let written = write_render_if_requested(
            &grey(3, 2),
            profile("tv-720").unwrap(),
            "grey",
            Some(folder.path().as_os_str()),
        );

        assert!(written);
        assert!(folder.path().join("tv-720").join("grey.png").is_file());
    }

    #[test]
    fn no_render_is_written_without_a_folder() {
        let written = write_render_if_requested(
            &grey(3, 2),
            profile("tv-720").unwrap(),
            "grey",
            Some(OsStr::new("")),
        );

        assert!(!written);
        assert!(!write_render_if_requested(
            &grey(3, 2),
            profile("tv-720").unwrap(),
            "grey",
            None
        ));
    }

    #[test]
    fn a_render_of_another_size_fails() {
        let mismatch = compare_with_reference(&grey(10, 10), &grey(10, 11)).unwrap_err();

        assert!(
            mismatch.problem.contains("10x10, the reference 10x11"),
            "{mismatch}"
        );
    }

    #[test]
    fn a_render_of_the_same_bytes_in_another_shape_fails() {
        let mismatch = compare_with_reference(&grey(3, 2), &grey(2, 3)).unwrap_err();

        assert!(
            mismatch.problem.contains("3x2, the reference 2x3"),
            "{mismatch}"
        );
    }

    #[test]
    fn the_difference_image_is_red_where_only_one_image_has_pixels() {
        let diff = difference(&grey(1, 1), Some(&grey(1, 2)));
        assert_eq!(diff.as_slice(), [MATCHING, DIFFERING]);

        let diff = difference(&grey(2, 1), None);
        assert_eq!(diff.as_slice(), [DIFFERING, DIFFERING]);
    }

    #[test]
    fn a_tenth_of_a_percent_of_pixels_off_by_one_passes() {
        let reference = grey(10, 100);

        compare_with_reference(&with_pixels_off_by_one(&reference, 1), &reference).unwrap();
    }

    #[test]
    fn a_pixel_off_by_2_in_one_channel_passes() {
        let reference = grey(10, 100);
        let mut changed = reference.clone();
        changed.make_mut_slice()[0].r += 2;

        compare_with_reference(&changed, &reference).unwrap();
    }

    #[test]
    fn more_than_a_tenth_of_a_percent_of_pixels_off_by_one_fails() {
        let reference = grey(10, 100);

        let mismatch =
            compare_with_reference(&with_pixels_off_by_one(&reference, 2), &reference).unwrap_err();

        assert!(
            mismatch.problem.contains("2 of 1000 pixels differ"),
            "{mismatch}"
        );
    }

    #[test]
    fn a_state_with_no_line_fails_naming_no_recorded_hash() {
        let folder = tempfile::tempdir().unwrap();
        let hashes = hash_file::path(folder.path(), "tv-720");
        let image = grey(3, 2);

        let failure = compare_hash(
            &image,
            profile("tv-720").unwrap(),
            "grey",
            &hashes,
            folder.path(),
            false,
        )
        .unwrap_err();

        let HashFailure::Mismatch {
            recorded, actual, ..
        } = &failure
        else {
            panic!("not a mismatch: {failure}");
        };
        assert_eq!(*recorded, None, "{failure}");
        assert!(
            failure.to_string().contains("the state has no line"),
            "{failure}"
        );
        assert!(actual.is_file(), "{failure}");
    }

    #[test]
    fn update_records_the_hash_in_place_of_comparing() {
        let folder = tempfile::tempdir().unwrap();
        let hashes = hash_file::path(folder.path(), "tv-720");
        let tv_720 = profile("tv-720").unwrap();
        let image = grey(3, 2);
        let other = with_pixels_off_by_one(&image, 1);
        compare_hash(&other, tv_720, "grey", &hashes, folder.path(), true).unwrap();

        compare_hash(&image, tv_720, "grey", &hashes, folder.path(), true).unwrap();

        assert_eq!(
            fs::read_to_string(&hashes).unwrap(),
            format!("grey {}\n", hash_of(&image))
        );
        assert!(!folder.path().join("tv-720").exists());
    }

    #[test]
    fn every_committed_image_has_its_recorded_hash() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut checked = 0;
        let mut differing = Vec::new();
        for profile in PROFILES {
            let lines = hash_file::read(&hash_file::path(root, profile.name)).unwrap();
            for (state, recorded) in lines {
                let image = root
                    .join("tests/snapshots")
                    .join(profile.name)
                    .join(format!("{state}.png"));
                if pixel_hash::read_png(&image).unwrap().hash() != recorded {
                    differing.push(format!("{}/{state}", profile.name));
                }
                checked += 1;
            }
        }

        assert_eq!(checked, 390);
        assert!(
            differing.is_empty(),
            "images with another hash than their line: {differing:?}"
        );
    }

    #[test]
    fn the_difference_image_is_red_where_pixels_differ_and_black_elsewhere() {
        let reference = grey(3, 1);

        let diff = difference(&with_pixels_off_by_one(&reference, 1), Some(&reference));

        assert_eq!(diff.as_slice(), [DIFFERING, MATCHING, MATCHING]);
    }
}
