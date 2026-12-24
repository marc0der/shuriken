//! The display profiles both test layers draw at (`specs/003-ui-test-harness.md`, FR-1).

/// A screen to test at: its size in physical pixels and its scale factor in twelfths, the unit
/// winit's X11 scale factors round to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    pub name: &'static str,
    pub width: u32,
    pub height: u32,
    pub scale_twelfths: u32,
}

pub const PROFILES: &[Profile] = &[
    Profile::new("deck-lcd", 1280, 800, 27),
    Profile::new("deck-oled", 1280, 800, 25),
    Profile::new("legion-go-2", 1920, 1200, 32),
    Profile::new("legion-go-s", 1920, 1200, 35),
    Profile::new("ally", 1920, 1080, 39),
    Profile::new("legion-go", 2560, 1600, 43),
    Profile::new("tv-720", 1280, 720, 12),
    Profile::new("tv-1080", 1920, 1080, 12),
    Profile::new("tv-4k", 3840, 2160, 12),
    Profile::new("tv-4k-2x", 3840, 2160, 24),
];

pub const DEFAULT_PROFILE: &str = "legion-go-2";

const TWELFTHS: u32 = 12;
const DPI_AT_SCALE_ONE: u32 = 96;

#[derive(Debug, thiserror::Error)]
#[error("unknown profile `{name}`; the profiles are: {}", profile_names().join(", "))]
pub struct UnknownProfile {
    pub name: String,
}

impl Profile {
    const fn new(name: &'static str, width: u32, height: u32, scale_twelfths: u32) -> Self {
        Self {
            name,
            width,
            height,
            scale_twelfths,
        }
    }

    #[must_use]
    pub fn scale(&self) -> f32 {
        twelfths_f32(self.scale_twelfths) / twelfths_f32(TWELFTHS)
    }

    /// The scale as the session report's `window` line writes it (FR-18): up to four decimals.
    #[must_use]
    pub fn scale_text(&self) -> String {
        format!("{:.4}", self.scale())
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }

    /// The `Xft.dpi` that makes winit on X11 draw at this profile's scale.
    #[must_use]
    pub fn xft_dpi(&self) -> u32 {
        self.scale_twelfths * DPI_AT_SCALE_ONE / TWELFTHS
    }
}

/// Finds the profile named `name`.
///
/// # Errors
///
/// Returns [`UnknownProfile`], which lists every profile name, when no profile has that name.
pub fn profile(name: &str) -> Result<&'static Profile, UnknownProfile> {
    PROFILES
        .iter()
        .find(|profile| profile.name == name)
        .ok_or_else(|| UnknownProfile {
            name: name.to_owned(),
        })
}

#[expect(
    clippy::cast_precision_loss,
    reason = "exact up to 2^24; past it rounds to the nearest f32"
)]
fn twelfths_f32(twelfths: u32) -> f32 {
    twelfths as f32
}

fn profile_names() -> Vec<&'static str> {
    PROFILES.iter().map(|profile| profile.name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_are_listed_in_the_spec_tables_order() {
        assert_eq!(
            profile_names(),
            [
                "deck-lcd",
                "deck-oled",
                "legion-go-2",
                "legion-go-s",
                "ally",
                "legion-go",
                "tv-720",
                "tv-1080",
                "tv-4k",
                "tv-4k-2x",
            ]
        );
    }

    #[test]
    fn profiles_have_the_spec_tables_screen_sizes() {
        let sizes: Vec<_> = PROFILES.iter().map(|p| (p.width, p.height)).collect();
        assert_eq!(
            sizes,
            [
                (1280, 800),
                (1280, 800),
                (1920, 1200),
                (1920, 1200),
                (1920, 1080),
                (2560, 1600),
                (1280, 720),
                (1920, 1080),
                (3840, 2160),
                (3840, 2160),
            ]
        );
    }

    #[test]
    fn the_default_profile_is_legion_go_2() {
        let default = profile(DEFAULT_PROFILE).unwrap();
        assert_eq!(default.name, "legion-go-2");
    }

    #[test]
    fn profiles_write_the_spec_tables_scales() {
        let scales: Vec<_> = PROFILES.iter().map(Profile::scale_text).collect();
        assert_eq!(
            scales,
            [
                "2.25", "2.0833", "2.6667", "2.9167", "3.25", "3.5833", "1", "1", "1", "2",
            ]
        );
    }

    #[test]
    fn scale_is_twelfths_divided_by_twelve() {
        let deck_lcd = profile("deck-lcd").unwrap();
        assert_eq!(deck_lcd.scale(), 2.25);
    }

    #[test]
    fn twelfths_f32_pins_every_input() {
        assert_eq!(twelfths_f32(27), 27.0);
        assert_eq!(twelfths_f32(u32::MAX), 4_294_967_296.0);
    }

    #[test]
    fn xft_dpi_is_the_scale_times_96() {
        let dpis: Vec<_> = PROFILES.iter().map(Profile::xft_dpi).collect();
        assert_eq!(dpis, [216, 200, 256, 280, 312, 344, 96, 96, 96, 192]);
    }

    #[test]
    fn profile_finds_a_profile_by_name() {
        let tv = profile("tv-720").unwrap();
        assert_eq!((tv.width, tv.height, tv.scale_twelfths), (1280, 720, 12));
    }

    #[test]
    fn an_unknown_profile_names_itself_and_every_profile() {
        assert_eq!(
            profile("nope").unwrap_err().to_string(),
            "unknown profile `nope`; the profiles are: deck-lcd, deck-oled, legion-go-2, \
             legion-go-s, ally, legion-go, tv-720, tv-1080, tv-4k, tv-4k-2x"
        );
    }
}
