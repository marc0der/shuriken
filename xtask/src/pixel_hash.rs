//! The pixel hash of a Layer A render, which the hash files record in place of its image
//! (`specs/021-pixel-hashes.md`, FR-2).

use std::fmt::Write;

use sha2::{Digest, Sha256};

/// The pixel hash of a render of `width` by `height` pixels whose red, green, blue and alpha bytes
/// are `rgba`, row by row from the top left: 64 lower-case hexadecimal characters of the SHA-256
/// over `width` and `height`, each as four bytes with the most significant first, then `rgba`.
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
}
