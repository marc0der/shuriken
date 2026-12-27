//! Draws Slint windows off screen with the software renderer, at a display profile's size and
//! scale, with the bundled fonts alone (`specs/003-ui-test-harness.md`, FR-4 and FR-5).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use shuriken::platform::{SizeLimits, size_limits};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgba8Pixel, SharedPixelBuffer};
use xtask::profiles::Profile;

/// Longer than any animation of the UI, so one step of the clock finishes them all.
const ANIMATION_STEP: Duration = Duration::from_secs(1);

thread_local! {
    /// Slint's clock on this thread, which moves only in `advance_animations`, which
    /// `finish_animations` calls. A short `advance_animations` step catches an animation part way.
    static CLOCK: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

struct OffScreenPlatform;

impl Platform for OffScreenPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }

    fn duration_since_start(&self) -> Duration {
        CLOCK.get()
    }
}

/// Makes Slint draw off screen on this thread. Slint keeps its platform per thread, and a thread
/// that already has one keeps it.
pub(crate) fn init() {
    if slint::fontique_012::set_shared_collection(shuriken::ui::font_collection(false)).is_ok() {
        slint::platform::set_platform(Box::new(OffScreenPlatform))
            .expect("no Slint platform exists on a thread that accepts a font collection");
    }
}

/// Moves Slint's clock past the end of every running animation, then lets Slint run its timers,
/// animations and change handlers up to that time.
pub(crate) fn finish_animations() {
    advance_animations(ANIMATION_STEP);
}

/// Moves Slint's clock on by `step`, then lets Slint run its timers, animations and change
/// handlers up to that time.
pub(crate) fn advance_animations(step: Duration) {
    CLOCK.set(CLOCK.get() + step);
    slint::platform::update_timers_and_animations();
}

/// Shows `component` at `profile`'s screen size and scale factor.
pub(crate) fn show_at(component: &impl ComponentHandle, profile: &Profile) {
    let window = component.window();
    window.dispatch_event(WindowEvent::ScaleFactorChanged {
        scale_factor: profile.scale(),
    });
    window.set_size(PhysicalSize::new(profile.width, profile.height));
    component.show().expect("an off-screen window shows");
}

/// Draws `component`'s window into an RGBA image of its physical size.
pub(crate) fn snapshot(component: &impl ComponentHandle) -> SharedPixelBuffer<Rgba8Pixel> {
    component
        .window()
        .take_snapshot()
        .expect("the software renderer draws a shown window")
}

/// A message naming `profile`, `state` and both size limits when `component`'s window states any
/// (`specs/023-desktop-window.md`, UT-33); `None` when it states none.
pub(crate) fn size_limit_failure(
    component: &impl ComponentHandle,
    profile: &Profile,
    state: &str,
) -> Option<String> {
    let limits = size_limits(component.window());
    if limits == SizeLimits::default() {
        return None;
    }
    let profile = profile.name;
    Some(format!(
        "the {state} state at {profile} states size limits: min {:?}, max {:?}",
        limits.min, limits.max
    ))
}

/// Panics with the message of `size_limit_failure` when `component`'s window states any size
/// limit (`specs/023-desktop-window.md`, UT-33).
pub(crate) fn assert_no_size_limits(
    component: &impl ComponentHandle,
    profile: &Profile,
    state: &str,
) {
    if let Some(failure) = size_limit_failure(component, profile, state) {
        panic!("{failure}");
    }
}

/// `pixels`, a count or an index of an image's pixels, as a length in pixels.
#[expect(
    clippy::cast_precision_loss,
    reason = "exact up to 2^24; past it rounds to the nearest f32"
)]
pub(crate) fn pixel_length(pixels: usize) -> f32 {
    pixels as f32
}

/// Taps `component`'s window at `position`, in logical pixels: a left press, its release, and the
/// pointer leaving the window.
pub(crate) fn tap(component: &impl ComponentHandle, position: LogicalPosition) {
    let button = PointerEventButton::Left;
    for event in [
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
        WindowEvent::PointerExited,
    ] {
        component.window().dispatch_event(event);
    }
}
