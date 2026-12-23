//! Compares renders with the pixel hashes kept in the repository, exactly
//! (`specs/021-pixel-hashes.md`, FR-3 and FR-4).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use slint::{Rgba8Pixel, SharedPixelBuffer};
use xtask::hash_file::{self, HashFileError};
use xtask::pixel_hash;
use xtask::profiles::Profile;

pub(crate) type Image = SharedPixelBuffer<Rgba8Pixel>;

#[derive(Debug, thiserror::Error)]
pub(crate) enum HashFailure {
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
pub(crate) fn assert_matches_reference(image: &Image, profile: &Profile, screen: &str) {
    let renders = std::env::var_os(xtask::ui_diff::RENDERS_VARIABLE);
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
pub(crate) fn hash_of(image: &Image) -> String {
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
#[expect(
    clippy::too_many_arguments,
    reason = "debt: a struct for the hash file, the output folder and the update flag"
)]
pub(crate) fn compare_hash(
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

#[cfg(test)]
mod tests {
    use std::fs;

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

    #[test]
    fn the_snapshots_folder_holds_hash_files_alone() {
        let snapshots = hash_file::folder(Path::new(env!("CARGO_MANIFEST_DIR")));

        let entries: Vec<_> = fs::read_dir(&snapshots)
            .unwrap()
            .map(Result::unwrap)
            .collect();

        assert!(!entries.is_empty(), "{}", snapshots.display());
        for entry in entries {
            let path = entry.path();
            assert!(entry.file_type().unwrap().is_file(), "{}", path.display());
            assert_eq!(
                path.extension(),
                Some(OsStr::new("txt")),
                "{}",
                path.display()
            );
        }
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
}
