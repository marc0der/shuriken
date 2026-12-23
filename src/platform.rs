//! Gamescope detection, the switch to Gamescope's Wayland display, the Slint backend choice,
//! the window's native display and its fit to the monitor.

use std::env;
use std::ffi::{OsStr, c_void};
use std::ptr::NonNull;

use i_slint_core::item_tree::ItemTreeRc;
use i_slint_core::layout::{Orientation, min_max_size_for_layout_constraints};
use i_slint_core::window::WindowInner;
use slint::winit_030::WinitWindowAccessor;
use slint::winit_030::winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use slint::winit_030::winit::window::Fullscreen;

use crate::diag::yes_no;

/// What `switch_to_gamescope_wayland` found and did, for the session report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaylandSwitch {
    pub gamescope: bool,
    pub applied: bool,
    pub x11_forced: bool,
    pub wayland_requested: bool,
}

impl WaylandSwitch {
    /// The `platform:` report line's fields, each `yes` or `no`.
    #[must_use]
    pub fn report_fields(&self) -> [(&'static str, &'static str); 4] {
        [
            ("gamescope", yes_no(self.gamescope)),
            ("wayland_switch", yes_no(self.applied)),
            ("x11_forced", yes_no(self.x11_forced)),
            ("wayland_requested", yes_no(self.wayland_requested)),
        ]
    }
}

/// Points `WAYLAND_DISPLAY` at Gamescope's Wayland display when `SHURIKEN_WAYLAND` asks for it,
/// and stays on X11 otherwise (`rules/platform.md`, RULE-004).
///
/// Call it as the first statement of `main`, before any thread exists.
#[must_use]
pub fn switch_to_gamescope_wayland() -> WaylandSwitch {
    let gamescope_display = env::var_os("GAMESCOPE_WAYLAND_DISPLAY");
    let switch = decide_wayland_switch(
        gamescope_display.as_deref(),
        env::var_os("WAYLAND_DISPLAY").as_deref(),
        env::var_os("SHURIKEN_X11").as_deref(),
        env::var_os("SHURIKEN_WAYLAND").as_deref(),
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

/// The app ID of the window, which is the Flatpak's (`specs/023-desktop-window.md`, FR-8).
pub const APP_ID: &str = "io.github.marc0der.Shuriken";

/// Gives Slint the app ID that a window takes when it is created. Call it after
/// `select_backend` and before the window exists (`specs/023-desktop-window.md`, FR-8).
///
/// # Errors
///
/// Returns the `slint::PlatformError` when Slint has no platform yet.
pub fn set_app_id() -> Result<(), slint::PlatformError> {
    slint::set_xdg_app_id(APP_ID)
}

/// The app ID Slint holds for `window`, or `None` while it holds none.
#[must_use]
pub fn app_id(window: &slint::Window) -> Option<String> {
    WindowInner::from_pub(window)
        .xdg_app_id()
        .map(|app_id| app_id.to_string())
}

/// The display server connection behind the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayKind {
    Wayland,
    X11,
    Unknown,
}

impl DisplayKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wayland => "wayland",
            Self::X11 => "x11",
            Self::Unknown => "unknown",
        }
    }
}

/// The window's display connection: a `wl_display` for Wayland, an Xlib `Display` for X11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeDisplay {
    pub kind: DisplayKind,
    pub pointer: Option<NonNull<c_void>>,
}

/// Reads the native display of the window's winit window, for mpv (`rules/platform.md`, RULE-003).
#[must_use]
pub fn native_display(window: &slint::Window) -> NativeDisplay {
    let raw = window
        .with_winit_window(|winit_window| {
            winit_window
                .display_handle()
                .ok()
                .map(|handle| handle.as_raw())
        })
        .flatten();
    native_display_from(raw)
}

fn native_display_from(raw: Option<RawDisplayHandle>) -> NativeDisplay {
    match raw {
        Some(RawDisplayHandle::Wayland(handle)) => NativeDisplay {
            kind: DisplayKind::Wayland,
            pointer: Some(handle.display),
        },
        Some(RawDisplayHandle::Xlib(handle)) => NativeDisplay {
            kind: DisplayKind::X11,
            pointer: handle.display,
        },
        _ => NativeDisplay {
            kind: DisplayKind::Unknown,
            pointer: None,
        },
    }
}

/// The `display:` report line's fields (`rules/platform.md`, RULE-102).
#[must_use]
pub fn display_fields(
    kind: DisplayKind,
    native_passed: bool,
    vsync_off: bool,
) -> [(&'static str, &'static str); 3] {
    [
        ("type", kind.as_str()),
        ("native_passed", yes_no(native_passed)),
        ("vsync_off", yes_no(vsync_off)),
    ]
}

/// Whether to turn the window's swap interval off (`rules/platform.md`, RULE-009): on X11,
/// unless `SHURIKEN_VSYNC` keeps it (RULE-103).
#[must_use]
pub fn wants_vsync_off(kind: DisplayKind) -> bool {
    decide_vsync_off(kind, env::var_os("SHURIKEN_VSYNC").as_deref())
}

fn decide_vsync_off(kind: DisplayKind, shuriken_vsync: Option<&OsStr>) -> bool {
    kind == DisplayKind::X11 && !is_set(shuriken_vsync)
}

/// Whether to ask winit for fullscreen directly (`rules/platform.md`, RULE-103): on Wayland
/// outside Gamescope, unless `SHURIKEN_NO_FULLSCREEN_FIX` turns it off
/// (`specs/023-desktop-window.md`, FR-5 and FR-6).
#[must_use]
pub fn wants_fullscreen_fix(kind: DisplayKind, gamescope: bool) -> bool {
    decide_fullscreen_fix(
        kind,
        gamescope,
        env::var_os("SHURIKEN_NO_FULLSCREEN_FIX").as_deref(),
    )
}

fn decide_fullscreen_fix(
    kind: DisplayKind,
    gamescope: bool,
    shuriken_no_fullscreen_fix: Option<&OsStr>,
) -> bool {
    kind == DisplayKind::Wayland && !gamescope && !is_set(shuriken_no_fullscreen_fix)
}

/// The minimum and maximum size, in logical pixels, that Slint derives from a window's layout
/// and its winit backend states to the windowing system; `None` for a limit it does not state
/// (`specs/023-desktop-window.md`, FR-1).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SizeLimits {
    pub min: Option<slint::LogicalSize>,
    pub max: Option<slint::LogicalSize>,
}

/// Reads the size limits Slint derives from the layout of `window`'s component, as its winit
/// backend does (`specs/023-desktop-window.md`, FR-10).
///
/// Returns no limits while the window has no component.
#[must_use]
pub fn size_limits(window: &slint::Window) -> SizeLimits {
    let Some(component) = WindowInner::from_pub(window).try_component() else {
        return SizeLimits::default();
    };
    let component = ItemTreeRc::borrow_pin(&component);
    let (min, max) = min_max_size_for_layout_constraints(
        component.as_ref().layout_info(Orientation::Horizontal),
        component.as_ref().layout_info(Orientation::Vertical),
    );
    SizeLimits { min, max }
}

/// The monitor size, the window size before `fit_to_monitor` ran, whether it sized the window and
/// whether the fullscreen fix applied, for the `window:` line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub screen: slint::PhysicalSize,
    pub before: slint::PhysicalSize,
    pub fitted: bool,
    pub fullscreen_fix: bool,
}

/// What the window has when the `window:` line is written: its size and scale factor, its size
/// limits, whether it is fullscreen and its app ID (`specs/023-desktop-window.md`, FR-10 and
/// FR-11).
#[derive(Debug, Clone, PartialEq)]
pub struct WindowState {
    pub after: slint::PhysicalSize,
    pub scale: Option<f32>,
    pub limits: SizeLimits,
    pub fullscreen: bool,
    pub app_id: Option<String>,
}

/// Reads the window's state now. `fullscreen` is what winit reports, and `false` while the window
/// has no winit window.
#[must_use]
pub fn window_state(window: &slint::Window) -> WindowState {
    WindowState {
        after: window.size(),
        scale: Some(window.scale_factor()),
        limits: size_limits(window),
        fullscreen: window
            .with_winit_window(|winit_window| winit_window.fullscreen().is_some())
            .unwrap_or(false),
        app_id: app_id(window),
    }
}

/// Sizes the window to its monitor's physical size, then requests fullscreen
/// (`rules/platform.md`, RULE-005). `SHURIKEN_NO_FIT` skips the sizing (RULE-103).
///
/// With the fullscreen fix (`wants_fullscreen_fix`), the request goes to winit directly, which
/// Slint's own copy of winit's state does not withdraw (`specs/023-desktop-window.md`, FR-3).
/// Otherwise it goes through `slint::Window::set_fullscreen`.
///
/// Returns `None`, and changes nothing, while the window has no winit window or no monitor.
#[must_use]
pub fn fit_to_monitor(window: &slint::Window, gamescope: bool) -> Option<Fit> {
    let screen = window
        .with_winit_window(|winit_window| {
            winit_window
                .current_monitor()
                .or_else(|| winit_window.available_monitors().next())
                .map(|monitor| monitor.size())
        })
        .flatten()?;
    let screen = slint::PhysicalSize::new(screen.width, screen.height);
    let before = window.size();
    let fitted = !is_set(env::var_os("SHURIKEN_NO_FIT").as_deref());
    if fitted {
        window.set_size(screen);
    }
    let fullscreen_fix = wants_fullscreen_fix(native_display(window).kind, gamescope);
    if fullscreen_fix {
        window.with_winit_window(|winit_window| {
            winit_window.set_fullscreen(Some(Fullscreen::Borderless(None)));
        });
    } else {
        window.set_fullscreen(true);
    }
    Some(Fit {
        screen,
        before,
        fitted,
        fullscreen_fix,
    })
}

/// The `window:` report line's fields: sizes as `<w>x<h>`, `fit` as `yes` or `no`, `scale` with
/// up to four decimals or `unknown`, `test_redraw`, whether the test redraw hook is on, as `yes`
/// or `no`, then the size limits as `<w>x<h>` in logical pixels with up to two decimals or
/// `none`, `fullscreen` and `fullscreen_fix` as `yes` or `no`, and the app ID or `none`
/// (`specs/023-desktop-window.md`, FR-10).
#[must_use]
pub fn size_fields(
    fit: &Fit,
    state: &WindowState,
    test_redraw: bool,
) -> [(&'static str, String); 11] {
    [
        ("screen", width_x_height(fit.screen)),
        ("before", width_x_height(fit.before)),
        ("after", width_x_height(state.after)),
        ("fit", yes_no(fit.fitted).to_owned()),
        (
            "scale",
            state.scale.map_or_else(|| "unknown".to_owned(), scale_text),
        ),
        ("test_redraw", yes_no(test_redraw).to_owned()),
        ("min_size", limit_text(state.limits.min)),
        ("max_size", limit_text(state.limits.max)),
        ("fullscreen", yes_no(state.fullscreen).to_owned()),
        ("fullscreen_fix", yes_no(fit.fullscreen_fix).to_owned()),
        (
            "app_id",
            state.app_id.as_deref().unwrap_or("none").to_owned(),
        ),
    ]
}

fn scale_text(scale: f32) -> String {
    trimmed_decimals(scale, 4)
}

fn limit_text(limit: Option<slint::LogicalSize>) -> String {
    limit.map_or_else(
        || "none".to_owned(),
        |size| {
            format!(
                "{}x{}",
                trimmed_decimals(size.width, 2),
                trimmed_decimals(size.height, 2)
            )
        },
    )
}

fn trimmed_decimals(value: f32, decimals: usize) -> String {
    format!("{value:.decimals$}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn width_x_height(size: slint::PhysicalSize) -> String {
    format!("{}x{}", size.width, size.height)
}

fn decide_wayland_switch(
    gamescope_wayland_display: Option<&OsStr>,
    wayland_display: Option<&OsStr>,
    shuriken_x11: Option<&OsStr>,
    shuriken_wayland: Option<&OsStr>,
) -> WaylandSwitch {
    let gamescope = is_set(gamescope_wayland_display);
    let x11_forced = is_set(shuriken_x11);
    let wayland_requested = is_set(shuriken_wayland);
    WaylandSwitch {
        gamescope,
        applied: gamescope && !is_set(wayland_display) && wayland_requested && !x11_forced,
        x11_forced,
        wayland_requested,
    }
}

/// Whether an environment variable's value is set and not empty.
#[must_use]
pub fn is_set(value: Option<&OsStr>) -> bool {
    value.is_some_and(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::winit_030::winit::raw_window_handle::{
        WaylandDisplayHandle, XcbDisplayHandle, XlibDisplayHandle,
    };

    fn decide(
        gamescope_wayland_display: Option<&str>,
        wayland_display: Option<&str>,
        shuriken_x11: Option<&str>,
        shuriken_wayland: Option<&str>,
    ) -> WaylandSwitch {
        decide_wayland_switch(
            gamescope_wayland_display.map(OsStr::new),
            wayland_display.map(OsStr::new),
            shuriken_x11.map(OsStr::new),
            shuriken_wayland.map(OsStr::new),
        )
    }

    #[test]
    fn each_variable_combination_gives_its_decision_and_report_fields() {
        const GAMESCOPE: Option<&str> = Some("gamescope-0");
        const WAYLAND: Option<&str> = Some("wayland-1");
        const SET: Option<&str> = Some("1");
        // GAMESCOPE_WAYLAND_DISPLAY, WAYLAND_DISPLAY, SHURIKEN_WAYLAND, SHURIKEN_X11, then
        // gamescope, wayland_switch, x11_forced, wayland_requested.
        let combinations = [
            (None, None, None, None, ["no", "no", "no", "no"]),
            (None, None, None, SET, ["no", "no", "yes", "no"]),
            (None, None, SET, None, ["no", "no", "no", "yes"]),
            (None, None, SET, SET, ["no", "no", "yes", "yes"]),
            (None, WAYLAND, None, None, ["no", "no", "no", "no"]),
            (None, WAYLAND, None, SET, ["no", "no", "yes", "no"]),
            (None, WAYLAND, SET, None, ["no", "no", "no", "yes"]),
            (None, WAYLAND, SET, SET, ["no", "no", "yes", "yes"]),
            (GAMESCOPE, None, None, None, ["yes", "no", "no", "no"]),
            (GAMESCOPE, None, None, SET, ["yes", "no", "yes", "no"]),
            (GAMESCOPE, None, SET, None, ["yes", "yes", "no", "yes"]),
            (GAMESCOPE, None, SET, SET, ["yes", "no", "yes", "yes"]),
            (GAMESCOPE, WAYLAND, None, None, ["yes", "no", "no", "no"]),
            (GAMESCOPE, WAYLAND, None, SET, ["yes", "no", "yes", "no"]),
            (GAMESCOPE, WAYLAND, SET, None, ["yes", "no", "no", "yes"]),
            (GAMESCOPE, WAYLAND, SET, SET, ["yes", "no", "yes", "yes"]),
        ];
        for (gamescope_display, wayland_display, shuriken_wayland, shuriken_x11, fields) in
            combinations
        {
            let switch = decide(
                gamescope_display,
                wayland_display,
                shuriken_x11,
                shuriken_wayland,
            );
            let inputs = (
                gamescope_display,
                wayland_display,
                shuriken_wayland,
                shuriken_x11,
            );
            assert_eq!(
                switch,
                WaylandSwitch {
                    gamescope: fields[0] == "yes",
                    applied: fields[1] == "yes",
                    x11_forced: fields[2] == "yes",
                    wayland_requested: fields[3] == "yes",
                },
                "{inputs:?}"
            );
            assert_eq!(
                switch.report_fields(),
                [
                    ("gamescope", fields[0]),
                    ("wayland_switch", fields[1]),
                    ("x11_forced", fields[2]),
                    ("wayland_requested", fields[3]),
                ],
                "{inputs:?}"
            );
        }
    }

    #[test]
    fn empty_values_count_as_unset() {
        assert_eq!(
            decide(Some(""), None, None, Some("1")),
            WaylandSwitch {
                gamescope: false,
                applied: false,
                x11_forced: false,
                wayland_requested: true,
            }
        );
        assert_eq!(
            decide(Some("gamescope-0"), None, None, Some("")),
            WaylandSwitch {
                gamescope: true,
                applied: false,
                x11_forced: false,
                wayland_requested: false,
            }
        );
        assert_eq!(
            decide(Some("gamescope-0"), Some(""), Some(""), Some("1")),
            WaylandSwitch {
                gamescope: true,
                applied: true,
                x11_forced: false,
                wayland_requested: true,
            }
        );
    }

    fn some_pointer() -> NonNull<c_void> {
        NonNull::<u8>::dangling().cast()
    }

    #[test]
    fn wayland_handle_gives_its_wl_display() {
        let raw = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(some_pointer()));
        assert_eq!(
            native_display_from(Some(raw)),
            NativeDisplay {
                kind: DisplayKind::Wayland,
                pointer: Some(some_pointer()),
            }
        );
    }

    #[test]
    fn xlib_handle_gives_its_display() {
        let raw = RawDisplayHandle::Xlib(XlibDisplayHandle::new(Some(some_pointer()), 0));
        assert_eq!(
            native_display_from(Some(raw)),
            NativeDisplay {
                kind: DisplayKind::X11,
                pointer: Some(some_pointer()),
            }
        );
    }

    #[test]
    fn xlib_handle_without_display_gives_no_pointer() {
        let raw = RawDisplayHandle::Xlib(XlibDisplayHandle::new(None, 0));
        assert_eq!(
            native_display_from(Some(raw)),
            NativeDisplay {
                kind: DisplayKind::X11,
                pointer: None,
            }
        );
    }

    #[test]
    fn other_handles_and_no_window_give_unknown() {
        let unknown = NativeDisplay {
            kind: DisplayKind::Unknown,
            pointer: None,
        };
        let xcb = RawDisplayHandle::Xcb(XcbDisplayHandle::new(Some(some_pointer()), 0));
        assert_eq!(native_display_from(Some(xcb)), unknown);
        assert_eq!(native_display_from(None), unknown);
    }

    #[test]
    fn display_fields_report_wayland_passed() {
        assert_eq!(
            display_fields(DisplayKind::Wayland, true, false),
            [
                ("type", "wayland"),
                ("native_passed", "yes"),
                ("vsync_off", "no")
            ]
        );
    }

    #[test]
    fn display_fields_report_x11_not_passed() {
        assert_eq!(
            display_fields(DisplayKind::X11, false, true),
            [
                ("type", "x11"),
                ("native_passed", "no"),
                ("vsync_off", "yes")
            ]
        );
    }

    #[test]
    fn display_fields_report_unknown_not_passed() {
        assert_eq!(
            display_fields(DisplayKind::Unknown, false, false),
            [
                ("type", "unknown"),
                ("native_passed", "no"),
                ("vsync_off", "no")
            ]
        );
    }

    #[test]
    fn vsync_is_turned_off_on_x11_only() {
        assert!(decide_vsync_off(DisplayKind::X11, None));
        assert!(!decide_vsync_off(DisplayKind::Wayland, None));
        assert!(!decide_vsync_off(DisplayKind::Unknown, None));
    }

    #[test]
    fn shuriken_vsync_keeps_vsync_on_x11() {
        assert!(!decide_vsync_off(DisplayKind::X11, Some(OsStr::new("1"))));
        assert!(decide_vsync_off(DisplayKind::X11, Some(OsStr::new(""))));
    }

    type FullscreenFixCase = (DisplayKind, bool, Option<&'static str>, bool);

    /// Every display kind, Gamescope or not and `SHURIKEN_NO_FULLSCREEN_FIX` unset, empty or set,
    /// each with whether the fullscreen fix applies.
    fn fullscreen_fix_combinations() -> Vec<FullscreenFixCase> {
        let applies = [
            (DisplayKind::Wayland, false, None),
            (DisplayKind::Wayland, false, Some("")),
        ];
        let mut combinations = Vec::new();
        for kind in [DisplayKind::Wayland, DisplayKind::X11, DisplayKind::Unknown] {
            for gamescope in [false, true] {
                for value in [None, Some(""), Some("1")] {
                    let applies = applies.contains(&(kind, gamescope, value));
                    combinations.push((kind, gamescope, value, applies));
                }
            }
        }
        combinations
    }

    #[test]
    fn the_fullscreen_fix_applies_on_wayland_outside_gamescope_alone() {
        let combinations = fullscreen_fix_combinations();
        assert_eq!(combinations.len(), 18);
        for (kind, gamescope, value, applies) in combinations {
            assert_eq!(
                decide_fullscreen_fix(kind, gamescope, value.map(OsStr::new)),
                applies,
                "{kind:?}, gamescope {gamescope}, SHURIKEN_NO_FULLSCREEN_FIX {value:?}"
            );
        }
    }

    fn fit(fitted: bool) -> Fit {
        Fit {
            screen: slint::PhysicalSize::new(2560, 1600),
            before: slint::PhysicalSize::new(1280, 800),
            fitted,
            fullscreen_fix: false,
        }
    }

    fn state() -> WindowState {
        WindowState {
            after: slint::PhysicalSize::new(2560, 1600),
            scale: Some(2.0),
            limits: SizeLimits::default(),
            fullscreen: false,
            app_id: None,
        }
    }

    fn scale_field(scale: Option<f32>) -> (&'static str, String) {
        let state = WindowState { scale, ..state() };
        size_fields(&fit(true), &state, false)[4].clone()
    }

    fn field(key: &str, fit: &Fit, state: &WindowState) -> String {
        size_fields(fit, state, false)
            .into_iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value)
            .unwrap_or_else(|| panic!("size_fields has no {key} field"))
    }

    fn limit_fields(
        min: Option<slint::LogicalSize>,
        max: Option<slint::LogicalSize>,
    ) -> (String, String) {
        let state = WindowState {
            limits: SizeLimits { min, max },
            ..state()
        };
        (
            field("min_size", &fit(true), &state),
            field("max_size", &fit(true), &state),
        )
    }

    #[test]
    fn size_fields_format_width_x_height() {
        let state = WindowState {
            after: slint::PhysicalSize::new(1412, 1719),
            ..state()
        };
        assert_eq!(
            size_fields(&fit(true), &state, false)[..6],
            [
                ("screen", "2560x1600".to_owned()),
                ("before", "1280x800".to_owned()),
                ("after", "1412x1719".to_owned()),
                ("fit", "yes".to_owned()),
                ("scale", "2".to_owned()),
                ("test_redraw", "no".to_owned()),
            ]
        );
    }

    #[test]
    fn size_fields_append_the_new_keys_in_order() {
        let state = WindowState {
            scale: Some(1.5),
            limits: SizeLimits {
                min: Some(slint::LogicalSize::new(16.0, 6.0)),
                max: Some(slint::LogicalSize::new(16_777_215.0, 6.0)),
            },
            fullscreen: true,
            app_id: Some(APP_ID.to_owned()),
            ..state()
        };
        assert_eq!(
            size_fields(&fit(true), &state, true),
            [
                ("screen", "2560x1600".to_owned()),
                ("before", "1280x800".to_owned()),
                ("after", "2560x1600".to_owned()),
                ("fit", "yes".to_owned()),
                ("scale", "1.5".to_owned()),
                ("test_redraw", "yes".to_owned()),
                ("min_size", "16x6".to_owned()),
                ("max_size", "16777215x6".to_owned()),
                ("fullscreen", "yes".to_owned()),
                ("fullscreen_fix", "no".to_owned()),
                ("app_id", "io.github.marc0der.Shuriken".to_owned()),
            ]
        );
    }

    #[test]
    fn size_fields_write_a_size_limit_as_none_or_width_x_height() {
        let stated = slint::LogicalSize::new(16.0, 6.0);
        let unbounded = slint::LogicalSize::new(16_777_215.0, 6.0);
        let fractional = slint::LogicalSize::new(941.3333, 566.5);
        assert_eq!(
            limit_fields(None, None),
            ("none".to_owned(), "none".to_owned())
        );
        assert_eq!(
            limit_fields(Some(stated), None),
            ("16x6".to_owned(), "none".to_owned())
        );
        assert_eq!(
            limit_fields(None, Some(unbounded)),
            ("none".to_owned(), "16777215x6".to_owned())
        );
        assert_eq!(
            limit_fields(Some(fractional), Some(fractional)),
            ("941.33x566.5".to_owned(), "941.33x566.5".to_owned())
        );
    }

    #[test]
    fn size_fields_write_fullscreen_as_yes_or_no() {
        let fullscreen = |fullscreen, fullscreen_fix| {
            let fit = Fit {
                fullscreen_fix,
                ..fit(true)
            };
            let state = WindowState {
                fullscreen,
                ..state()
            };
            field("fullscreen", &fit, &state)
        };
        assert_eq!(fullscreen(true, false), "yes");
        assert_eq!(fullscreen(false, true), "no");
    }

    #[test]
    fn size_fields_write_the_app_id_or_none() {
        let app_id = |app_id: Option<&str>| {
            let state = WindowState {
                app_id: app_id.map(str::to_owned),
                ..state()
            };
            field("app_id", &fit(true), &state)
        };
        assert_eq!(app_id(Some("org.example.Player")), "org.example.Player");
        assert_eq!(app_id(None), "none");
    }

    #[test]
    fn size_fields_take_the_scale_from_the_window_state() {
        let fit = fit(true);
        let scale = |scale| {
            let state = WindowState {
                scale: Some(scale),
                ..state()
            };
            field("scale", &fit, &state)
        };
        assert_eq!(scale(1.0), "1");
        assert_eq!(scale(1.5), "1.5");
    }

    #[test]
    fn size_fields_report_the_fullscreen_fix_of_every_combination() {
        let combinations = fullscreen_fix_combinations();
        assert_eq!(combinations.len(), 18);
        for (kind, gamescope, value, applies) in combinations {
            let fit = Fit {
                fullscreen_fix: decide_fullscreen_fix(kind, gamescope, value.map(OsStr::new)),
                ..fit(true)
            };
            assert_eq!(
                field("fullscreen_fix", &fit, &state()),
                if applies { "yes" } else { "no" },
                "{kind:?}, gamescope {gamescope}, SHURIKEN_NO_FULLSCREEN_FIX {value:?}"
            );
        }
    }

    #[test]
    fn size_fields_report_the_test_redraw_hook_as_yes_or_no() {
        assert_eq!(
            size_fields(&fit(true), &state(), true)[5],
            ("test_redraw", "yes".to_owned())
        );
        assert_eq!(
            size_fields(&fit(true), &state(), false)[5],
            ("test_redraw", "no".to_owned())
        );
    }

    #[test]
    fn size_fields_write_the_scale_with_up_to_four_decimals() {
        assert_eq!(scale_field(Some(8.0 / 3.0)), ("scale", "2.6667".to_owned()));
        assert_eq!(scale_field(Some(2.25)), ("scale", "2.25".to_owned()));
        assert_eq!(scale_field(Some(1.0)), ("scale", "1".to_owned()));
    }

    #[test]
    fn size_fields_write_an_unknown_scale() {
        assert_eq!(scale_field(None), ("scale", "unknown".to_owned()));
    }

    #[test]
    fn size_fields_report_a_skipped_fit_as_no() {
        assert_eq!(
            size_fields(&fit(false), &state(), false)[3],
            ("fit", "no".to_owned())
        );
    }
}
