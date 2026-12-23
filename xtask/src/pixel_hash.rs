//! The pixel hash of a Layer A render, which the hash files record in place of its image, and the
//! PNG files a render is written to and read back from (`specs/021-pixel-hashes.md`, FR-2 and FR-3).

use std::fmt::Write;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// The pixel hash of a render of `width` by `height` pixels whose red, green, blue and alpha bytes
/// are `rgba`, row by row from the top left: 64 lower-case hexadecimal characters of the SHA-256
/// over `width` and `height`, each as four bytes with the most significant first, then `rgba`.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[must_use]
pub fn pixel_hash(width: u32, height: u32, rgba: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(width.to_be_bytes());
    hasher.update(height.to_be_bytes());
    hasher.update(rgba);
    hasher
        .finalize()
        .iter()
        .fold(String::new(), |mut hash, byte| {
            let _ = write!(hash, "{byte:02x}");
            hash
        })
}

/// An image of a Layer A render: its size and its pixels as red, green, blue and alpha bytes, row
/// by row from the top left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Render {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Render {
    /// The pixel hash of this render.
    #[must_use]
    pub fn hash(&self) -> String {
        pixel_hash(self.width, self.height, &self.rgba)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PngError {
    #[error("cannot open {}: {source}", path.display())]
    Open { path: PathBuf, source: io::Error },
    #[error("cannot read the PNG {}: {source}", path.display())]
    Decode {
        path: PathBuf,
        source: png::DecodingError,
    },
    #[error("the PNG {} is not 8-bit RGBA", path.display())]
    NotEightBitRgba { path: PathBuf },
    #[error("cannot create {}: {source}", path.display())]
    Create { path: PathBuf, source: io::Error },
    #[error("cannot write the PNG {}: {source}", path.display())]
    Encode {
        path: PathBuf,
        source: png::EncodingError,
    },
}

/// The render in the 8-bit RGBA PNG at `path`.
///
/// # Errors
///
/// Returns [`PngError::Open`] when the file cannot be opened, [`PngError::Decode`] when it is not
/// a readable PNG, and [`PngError::NotEightBitRgba`] when its pixels are of another colour type or
/// bit depth.
pub fn read_png(path: &Path) -> Result<Render, PngError> {
    let file = File::open(path).map_err(|source| PngError::Open {
        path: path.to_owned(),
        source,
    })?;
    let undecodable = |source: png::DecodingError| PngError::Decode {
        path: path.to_owned(),
        source,
    };
    let mut reader = png::Decoder::new(BufReader::new(file))
        .read_info()
        .map_err(undecodable)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| undecodable(png::DecodingError::LimitsExceeded))?;
    let mut rgba = vec![0; size];
    let frame = reader.next_frame(&mut rgba).map_err(undecodable)?;
    if (frame.color_type, frame.bit_depth) != (png::ColorType::Rgba, png::BitDepth::Eight) {
        return Err(PngError::NotEightBitRgba {
            path: path.to_owned(),
        });
    }
    rgba.truncate(frame.buffer_size());
    Ok(Render {
        width: frame.width,
        height: frame.height,
        rgba,
    })
}

/// Writes the render of `width` by `height` pixels whose bytes are `rgba` to `path` as an 8-bit
/// RGBA PNG, creating the folders on the way.
///
/// # Errors
///
/// Returns [`PngError::Create`] when a folder or the file cannot be created, and
/// [`PngError::Encode`] when `rgba` is not `width` by `height` pixels or the file cannot be
/// written.
pub fn write_png(width: u32, height: u32, rgba: &[u8], path: &Path) -> Result<(), PngError> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|source| PngError::Create {
            path: folder.to_owned(),
            source,
        })?;
    }
    let file = File::create(path).map_err(|source| PngError::Create {
        path: path.to_owned(),
        source,
    })?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(rgba)?;
            writer.finish()
        })
        .map_err(|source| PngError::Encode {
            path: path.to_owned(),
            source,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED_THEN_BLUE: [u8; 8] = [255, 0, 0, 255, 0, 0, 255, 255];

    #[test]
    fn a_known_image_has_its_known_hash() {
        assert_eq!(
            pixel_hash(2, 1, &RED_THEN_BLUE),
            "08bdd2476193f2d7d7a363e4f46ca51c272e31fec7d1be729a831909ccc7674e"
        );
    }

    #[test]
    fn the_same_bytes_in_another_shape_hash_differently() {
        assert_ne!(
            pixel_hash(2, 1, &RED_THEN_BLUE),
            pixel_hash(1, 2, &RED_THEN_BLUE)
        );
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "debt: `u8::try_from` with the error handled"
    )]
    fn render_of_distinct_bytes(width: u32, height: u32) -> Render {
        let length = width as usize * height as usize * 4;
        Render {
            width,
            height,
            rgba: (0..length).map(|index| (index * 7 % 256) as u8).collect(),
        }
    }

    fn write_png_of(
        path: &Path,
        color: png::ColorType,
        depth: png::BitDepth,
        bytes_per_pixel: usize,
    ) {
        let mut encoder = png::Encoder::new(File::create(path).unwrap(), 2, 1);
        encoder.set_color(color);
        encoder.set_depth(depth);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![9; 2 * bytes_per_pixel])
            .unwrap();
        writer.finish().unwrap();
    }

    #[test]
    fn a_render_written_and_read_back_has_the_same_hash() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tv-720").join("seasons.png");
        let render = render_of_distinct_bytes(5, 3);

        write_png(render.width, render.height, &render.rgba, &path).unwrap();
        let read = read_png(&path).unwrap();

        assert_eq!(
            read.hash(),
            pixel_hash(render.width, render.height, &render.rgba)
        );
        assert_eq!(read, render);
    }

    #[test]
    fn a_png_that_is_not_8_bit_rgba_fails_to_read() {
        let folder = tempfile::tempdir().unwrap();
        let kinds = [
            (png::ColorType::Rgb, png::BitDepth::Eight, 3),
            (png::ColorType::Rgba, png::BitDepth::Sixteen, 8),
            (png::ColorType::Grayscale, png::BitDepth::Eight, 1),
        ];
        for (index, (color, depth, bytes_per_pixel)) in kinds.into_iter().enumerate() {
            let path = folder.path().join(format!("{index}.png"));
            write_png_of(&path, color, depth, bytes_per_pixel);

            let error = read_png(&path).unwrap_err();

            assert!(
                matches!(&error, PngError::NotEightBitRgba { path: named } if *named == path),
                "{color:?} {depth:?}: {error}"
            );
        }
    }

    #[test]
    fn a_missing_png_fails_to_read_naming_its_path() {
        let path = Path::new("no-such-folder").join("missing.png");

        let error = read_png(&path).unwrap_err();

        assert!(matches!(error, PngError::Open { .. }), "{error}");
        assert!(error.to_string().contains("no-such-folder"), "{error}");
    }

    #[test]
    fn a_file_that_is_not_a_png_fails_to_read_naming_its_path() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("text.png");
        fs::write(&path, "not an image").unwrap();

        let error = read_png(&path).unwrap_err();

        assert!(matches!(error, PngError::Decode { .. }), "{error}");
        assert!(error.to_string().contains("text.png"), "{error}");
    }

    #[test]
    fn a_png_below_a_file_fails_to_write_naming_its_path() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("file");
        fs::write(&file, "").unwrap();
        let path = file.join("seasons.png");

        let error = write_png(1, 1, &[0; 4], &path).unwrap_err();

        assert!(matches!(error, PngError::Create { .. }), "{error}");
        assert!(error.to_string().contains("file"), "{error}");
    }

    #[test]
    fn pixels_that_do_not_fill_the_size_fail_to_write_naming_the_path() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("short.png");

        let error = write_png(2, 2, &[0; 4], &path).unwrap_err();

        assert!(matches!(error, PngError::Encode { .. }), "{error}");
        assert!(error.to_string().contains("short.png"), "{error}");
    }
}
