//! Draws Slint windows off screen with the software renderer, at a display profile's size and
//! scale, with the bundled fonts alone (`specs/003-ui-test-harness.md`, FR-4 and FR-5).

use std::rc::Rc;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, PhysicalSize, Rgba8Pixel, SharedPixelBuffer};
use xtask::profiles::Profile;

struct OffScreenPlatform;

impl Platform for OffScreenPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
}

/// Makes Slint draw off screen on this thread. Slint keeps its platform per thread, and a thread
/// that already has one keeps it.
pub fn init() {
    if slint::fontique_012::set_shared_collection(shuriken::ui::font_collection(false)).is_ok() {
        slint::platform::set_platform(Box::new(OffScreenPlatform))
            .expect("no Slint platform exists on a thread that accepts a font collection");
    }
}

/// Shows `component` at `profile`'s screen size and scale factor.
pub fn show_at(component: &impl ComponentHandle, profile: &Profile) {
    let window = component.window();
    window.dispatch_event(WindowEvent::ScaleFactorChanged {
        scale_factor: profile.scale(),
    });
    window.set_size(PhysicalSize::new(profile.width, profile.height));
    component.show().expect("an off-screen window shows");
}

/// Draws `component`'s window into an RGBA image of its physical size.
pub fn snapshot(component: &impl ComponentHandle) -> SharedPixelBuffer<Rgba8Pixel> {
    component
        .window()
        .take_snapshot()
        .expect("the software renderer draws a shown window")
}
