//! Gamescope detection, the switch to Gamescope's Wayland display and the Slint backend choice.

use std::env;
use std::ffi::OsStr;

/// What `switch_to_gamescope_wayland` found and did, for the session report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaylandSwitch {
    pub gamescope: bool,
    pub applied: bool,
    pub x11_forced: bool,
}

impl WaylandSwitch {
    /// The `platform:` report line's fields, each `yes` or `no`.
    #[must_use]
    pub fn report_fields(&self) -> [(&'static str, &'static str); 3] {
        [
            ("gamescope", yes_no(self.gamescope)),
            ("wayland_switch", yes_no(self.applied)),
            ("x11_forced", yes_no(self.x11_forced)),
        ]
    }
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

/// Points `WAYLAND_DISPLAY` at Gamescope's Wayland display (`rules/platform.md`, RULE-004).
///
/// Call it as the first statement of `main`, before any thread exists.
#[must_use]
pub fn switch_to_gamescope_wayland() -> WaylandSwitch {
    let gamescope_display = env::var_os("GAMESCOPE_WAYLAND_DISPLAY");
    let switch = decide_wayland_switch(
        gamescope_display.as_deref(),
        env::var_os("WAYLAND_DISPLAY").as_deref(),
        env::var_os("SHURIKEN_X11").as_deref(),
    );
    if switch.applied
        && let Some(display) = gamescope_display
    {
        // SAFETY: `main` calls this first, while the process has one thread, so nothing reads the environment concurrently.
        unsafe { env::set_var("WAYLAND_DISPLAY", display) };
    }
    switch
}

/// Selects Slint's winit backend with its OpenGL renderer (`rules/platform.md`, RULE-006).
///
/// # Errors
///
/// Returns the `slint::PlatformError` when that backend or renderer cannot start.
pub fn select_backend() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .backend_name("winit".to_owned())
        .renderer_name("femtovg".to_owned())
        .select()
}

fn decide_wayland_switch(
    gamescope_wayland_display: Option<&OsStr>,
    wayland_display: Option<&OsStr>,
    shuriken_x11: Option<&OsStr>,
) -> WaylandSwitch {
    let gamescope = is_set(gamescope_wayland_display);
    let x11_forced = is_set(shuriken_x11);
    WaylandSwitch {
        gamescope,
        applied: gamescope && !is_set(wayland_display) && !x11_forced,
        x11_forced,
    }
}

fn is_set(value: Option<&OsStr>) -> bool {
    value.is_some_and(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decide(
        gamescope_wayland_display: Option<&str>,
        wayland_display: Option<&str>,
        shuriken_x11: Option<&str>,
    ) -> WaylandSwitch {
        decide_wayland_switch(
            gamescope_wayland_display.map(OsStr::new),
            wayland_display.map(OsStr::new),
            shuriken_x11.map(OsStr::new),
        )
    }

    #[test]
    fn without_gamescope_nothing_is_switched() {
        assert_eq!(
            decide(None, None, None),
            WaylandSwitch {
                gamescope: false,
                applied: false,
                x11_forced: false,
            }
        );
    }

    #[test]
    fn gamescope_without_wayland_display_applies_the_switch() {
        assert_eq!(
            decide(Some("gamescope-0"), None, None),
            WaylandSwitch {
                gamescope: true,
                applied: true,
                x11_forced: false,
            }
        );
    }

    #[test]
    fn existing_wayland_display_is_kept() {
        assert_eq!(
            decide(Some("gamescope-0"), Some("wayland-1"), None),
            WaylandSwitch {
                gamescope: true,
                applied: false,
                x11_forced: false,
            }
        );
    }

    #[test]
    fn shuriken_x11_prevents_the_switch() {
        assert_eq!(
            decide(Some("gamescope-0"), None, Some("1")),
            WaylandSwitch {
                gamescope: true,
                applied: false,
                x11_forced: true,
            }
        );
    }

    #[test]
    fn shuriken_x11_is_reported_without_gamescope() {
        assert_eq!(
            decide(None, None, Some("1")),
            WaylandSwitch {
                gamescope: false,
                applied: false,
                x11_forced: true,
            }
        );
    }

    #[test]
    fn empty_values_count_as_unset() {
        assert_eq!(
            decide(Some(""), None, None),
            WaylandSwitch {
                gamescope: false,
                applied: false,
                x11_forced: false,
            }
        );
        assert_eq!(
            decide(Some("gamescope-0"), Some(""), Some("")),
            WaylandSwitch {
                gamescope: true,
                applied: true,
                x11_forced: false,
            }
        );
    }

    #[test]
    fn report_fields_write_each_decision_as_yes_or_no() {
        let switch = WaylandSwitch {
            gamescope: true,
            applied: false,
            x11_forced: true,
        };
        assert_eq!(
            switch.report_fields(),
            [
                ("gamescope", "yes"),
                ("wayland_switch", "no"),
                ("x11_forced", "yes"),
            ]
        );
    }

    #[test]
    fn report_fields_name_the_applied_switch_wayland_switch() {
        let switch = WaylandSwitch {
            gamescope: false,
            applied: true,
            x11_forced: false,
        };
        assert_eq!(
            switch.report_fields(),
            [
                ("gamescope", "no"),
                ("wayland_switch", "yes"),
                ("x11_forced", "no"),
            ]
        );
    }
}
