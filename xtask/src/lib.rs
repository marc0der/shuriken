//! Shuriken's UI test harness: the display profiles and test library both test layers share, and
//! the steps Layer B plays and the tools it needs, the media of the demo library, the `ffmpeg`
//! flags and subtitles it shares with Layer B's clip, and the pixel hash of a Layer A render with
//! the PNG files of renders, the hash files that record it and the comparison of two folders of
//! renders, and the base commit that `cargo xtask ui-diff` compares them with, and the size check
//! of `cargo xtask hygiene`, kept out of the binary that ships (`specs/003-ui-test-harness.md`,
//! `specs/016-demo-library.md`, `specs/021-pixel-hashes.md`, `specs/023-code-hygiene.md`).

pub mod demo_media;
pub mod hash_file;
pub mod hygiene;
pub mod library;
pub mod media;
pub mod pixel_hash;
pub mod preflight;
pub mod profiles;
pub mod render_diff;
pub mod steps;
pub mod ui_diff;
