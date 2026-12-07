//! The mpv render context, drawn into Slint's OpenGL framebuffer from the rendering notifier.

use std::cell::Cell;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::{self, NonNull};
use std::rc::Rc;
use std::sync::Mutex;

use libmpv2_sys::{
    MPV_RENDER_API_TYPE_OPENGL, mpv_handle, mpv_opengl_init_params, mpv_render_context,
    mpv_render_param, mpv_render_param_type,
    mpv_render_param_type_MPV_RENDER_PARAM_ADVANCED_CONTROL,
    mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
    mpv_render_param_type_MPV_RENDER_PARAM_INVALID,
    mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
    mpv_render_param_type_MPV_RENDER_PARAM_WL_DISPLAY,
    mpv_render_param_type_MPV_RENDER_PARAM_X11_DISPLAY,
};
use slint::{ComponentHandle, GraphicsAPI, RenderingState, SetRenderingNotifierError};
use thiserror::Error;

use crate::diag::Report;
use crate::platform::{self, DisplayKind, NativeDisplay};
use crate::player::mpv_error_text;

/// What the UI thread shares with the rendering notifier.
#[derive(Debug)]
pub struct VideoState {
    /// The display connection mpv's render context was created with.
    pub display: Cell<DisplayKind>,
}

impl Default for VideoState {
    fn default() -> Self {
        Self {
            display: Cell::new(DisplayKind::Unknown),
        }
    }
}

#[derive(Debug, Error)]
enum VideoError {
    #[error("Slint does not render with OpenGL")]
    NotOpenGl,
    #[error("the window is gone")]
    NoWindow,
    #[error("mpv cannot create its OpenGL render context: {0}")]
    Create(String),
}

type GetProcAddress<'a> = &'a dyn Fn(&CStr) -> *const c_void;
type RedrawRequest = Box<dyn Fn() + Send + Sync>;

/// The mpv render context, the GL functions it draws with and the target of its update callback.
struct RenderContext {
    context: NonNull<mpv_render_context>,
    #[expect(
        dead_code,
        reason = "the frame rendering reads the framebuffer binding with it"
    )]
    gl: glow::Context,
    redraw_request: Box<RedrawRequest>,
}

impl RenderContext {
    fn create(
        mpv: *mut mpv_handle,
        get_proc_address: GetProcAddress<'_>,
        display: NativeDisplay,
        redraw_request: RedrawRequest,
    ) -> Result<Self, VideoError> {
        // SAFETY: Slint calls the rendering notifier with its OpenGL context current, and
        // `get_proc_address` resolves names in that context.
        let gl = unsafe { glow::Context::from_loader_function_cstr(get_proc_address) };
        let context = create_render_context(mpv, get_proc_address, display)?;
        let render_context = Self {
            context,
            gl,
            redraw_request: Box::new(redraw_request),
        };
        let callback_target: *const RedrawRequest = &raw const *render_context.redraw_request;
        // SAFETY: the context is valid, and `Drop` removes the callback before the box it points to is freed.
        unsafe {
            libmpv2_sys::mpv_render_context_set_update_callback(
                render_context.context.as_ptr(),
                Some(on_mpv_update),
                callback_target.cast_mut().cast(),
            );
        };
        Ok(render_context)
    }
}

impl Drop for RenderContext {
    fn drop(&mut self) {
        // SAFETY: the context is valid, and mpv calls the update callback under the same lock this
        // call takes, so no callback reads `redraw_request` once it returns. It touches no OpenGL state.
        unsafe {
            libmpv2_sys::mpv_render_context_set_update_callback(
                self.context.as_ptr(),
                None,
                ptr::null_mut(),
            );
        };
    }
}

extern "C" fn on_mpv_update(target: *mut c_void) {
    // SAFETY: `target` is the `RenderContext::redraw_request` box, alive while the callback is set.
    let request_redraw = unsafe { &*target.cast_const().cast::<RedrawRequest>() };
    request_redraw();
}

extern "C" fn resolve_gl_name(loader: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `loader` points at the `GetProcAddress` of `create_render_context`, and mpv calls
    // this only inside `mpv_render_context_create` (mpv `common.h`: the loader is "not necessarily
    // valid to use after VO init").
    let get_proc_address = unsafe { &*loader.cast_const().cast::<GetProcAddress<'_>>() };
    // SAFETY: mpv passes a NUL-terminated function name.
    let name = unsafe { CStr::from_ptr(name) };
    get_proc_address(name).cast_mut()
}

fn create_render_context(
    mpv: *mut mpv_handle,
    get_proc_address: GetProcAddress<'_>,
    display: NativeDisplay,
) -> Result<NonNull<mpv_render_context>, VideoError> {
    let mut init_params = mpv_opengl_init_params {
        get_proc_address: Some(resolve_gl_name),
        get_proc_address_ctx: (&raw const get_proc_address).cast_mut().cast(),
    };
    let mut advanced_control: c_int = 1;
    let mut params = render_params(&mut init_params, &mut advanced_control, display);
    let mut context: *mut mpv_render_context = ptr::null_mut();
    // SAFETY: `mpv` is the process-long mpv handle, and every pointer in `params` outlives the call.
    let result = unsafe {
        libmpv2_sys::mpv_render_context_create(&raw mut context, mpv, params.as_mut_ptr())
    };
    if result < 0 {
        return Err(VideoError::Create(mpv_error_text(result)));
    }
    NonNull::new(context).ok_or_else(|| VideoError::Create("no context returned".to_owned()))
}

fn render_params(
    init_params: &mut mpv_opengl_init_params,
    advanced_control: &mut c_int,
    display: NativeDisplay,
) -> Vec<mpv_render_param> {
    let mut params = vec![
        param(
            mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
            MPV_RENDER_API_TYPE_OPENGL.as_ptr().cast_mut().cast(),
        ),
        param(
            mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
            (&raw mut *init_params).cast(),
        ),
        param(
            mpv_render_param_type_MPV_RENDER_PARAM_ADVANCED_CONTROL,
            (&raw mut *advanced_control).cast(),
        ),
    ];
    params.extend(display_param(display));
    params.push(param(
        mpv_render_param_type_MPV_RENDER_PARAM_INVALID,
        ptr::null_mut(),
    ));
    params
}

/// The native display parameter for mpv, which it needs for zero-copy decoding (`rules/platform.md`, RULE-003).
fn display_param(display: NativeDisplay) -> Option<mpv_render_param> {
    let type_ = match display.kind {
        DisplayKind::Wayland => mpv_render_param_type_MPV_RENDER_PARAM_WL_DISPLAY,
        DisplayKind::X11 => mpv_render_param_type_MPV_RENDER_PARAM_X11_DISPLAY,
        DisplayKind::Unknown => return None,
    };
    display
        .pointer
        .map(|pointer| param(type_, pointer.as_ptr()))
}

fn param(type_: mpv_render_param_type, data: *mut c_void) -> mpv_render_param {
    mpv_render_param { type_, data }
}

/// Creates mpv's render context when Slint sets up its OpenGL context, and writes the `display:`
/// report line, or an error line when the context cannot be created.
///
/// # Errors
///
/// Returns the `SetRenderingNotifierError` when the window takes no rendering notifier.
pub fn install<C: ComponentHandle + 'static>(
    component: &C,
    mpv: *mut mpv_handle,
    report: Report,
    state: Rc<VideoState>,
) -> Result<(), SetRenderingNotifierError> {
    let weak = component.as_weak();
    let mut render_context: Option<RenderContext> = None;
    component
        .window()
        .set_rendering_notifier(move |rendering_state, graphics_api| {
            if let RenderingState::RenderingSetup = rendering_state {
                match set_up(&weak, mpv, graphics_api) {
                    Ok((context, display)) => {
                        let native_passed = display_param(display).is_some();
                        state.display.set(display.kind);
                        report.line(
                            "display",
                            &platform::display_fields(display.kind, native_passed),
                        );
                        render_context.replace(context);
                    }
                    Err(error) => report.error(&format!("video: {error}")),
                }
            }
        })
}

fn set_up<C: ComponentHandle + 'static>(
    weak: &slint::Weak<C>,
    mpv: *mut mpv_handle,
    graphics_api: &GraphicsAPI<'_>,
) -> Result<(RenderContext, NativeDisplay), VideoError> {
    let GraphicsAPI::NativeOpenGL { get_proc_address } = graphics_api else {
        return Err(VideoError::NotOpenGl);
    };
    let component = weak.upgrade().ok_or(VideoError::NoWindow)?;
    let display = platform::native_display(component.window());
    let redraw_target = Mutex::new(weak.clone());
    let redraw_request: RedrawRequest = Box::new(move || {
        if let Ok(weak) = redraw_target.lock() {
            // An error means the event loop has ended, so no frame is due.
            let _ = weak.upgrade_in_event_loop(|component| component.window().request_redraw());
        }
    });
    let context = RenderContext::create(mpv, *get_proc_address, display, redraw_request)?;
    Ok((context, display))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Player;

    fn dangling_display(kind: DisplayKind) -> NativeDisplay {
        NativeDisplay {
            kind,
            pointer: Some(NonNull::dangling()),
        }
    }

    #[test]
    fn wayland_display_is_passed_as_wl_display() {
        let display = dangling_display(DisplayKind::Wayland);
        let param = display_param(display).unwrap();
        assert_eq!(
            param.type_,
            mpv_render_param_type_MPV_RENDER_PARAM_WL_DISPLAY
        );
        assert_eq!(param.data, NonNull::<c_void>::dangling().as_ptr());
    }

    #[test]
    fn x11_display_is_passed_as_x11_display() {
        let param = display_param(dangling_display(DisplayKind::X11)).unwrap();
        assert_eq!(
            param.type_,
            mpv_render_param_type_MPV_RENDER_PARAM_X11_DISPLAY
        );
    }

    #[test]
    fn display_without_pointer_is_not_passed() {
        let display = NativeDisplay {
            kind: DisplayKind::X11,
            pointer: None,
        };
        assert!(display_param(display).is_none());
    }

    #[test]
    fn unknown_display_is_not_passed() {
        assert!(display_param(dangling_display(DisplayKind::Unknown)).is_none());
    }

    #[test]
    fn render_params_request_opengl_with_advanced_control_and_end_with_a_terminator() {
        let mut init_params = mpv_opengl_init_params {
            get_proc_address: Some(resolve_gl_name),
            get_proc_address_ctx: ptr::null_mut(),
        };
        let mut advanced_control: c_int = 1;
        let params = render_params(
            &mut init_params,
            &mut advanced_control,
            dangling_display(DisplayKind::Wayland),
        );
        let types: Vec<_> = params.iter().map(|param| param.type_).collect();
        assert_eq!(
            types,
            [
                mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
                mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                mpv_render_param_type_MPV_RENDER_PARAM_ADVANCED_CONTROL,
                mpv_render_param_type_MPV_RENDER_PARAM_WL_DISPLAY,
                mpv_render_param_type_MPV_RENDER_PARAM_INVALID,
            ]
        );
        // SAFETY: the API type parameter points at the static `MPV_RENDER_API_TYPE_OPENGL` string.
        let api_type = unsafe { CStr::from_ptr(params[0].data.cast()) };
        assert_eq!(api_type, c"opengl");
        // SAFETY: the advanced control parameter points at `advanced_control`, still alive here.
        assert_eq!(unsafe { *params[2].data.cast::<c_int>() }, 1);
        assert!(params[4].data.is_null());
    }

    #[test]
    fn create_resolves_gl_names_through_the_loader_and_fails_without_opengl() {
        let player = Player::new(None).unwrap();
        let requested = Cell::new(0_usize);
        let no_opengl = |_name: &CStr| {
            requested.set(requested.get() + 1);
            ptr::null()
        };
        let result = create_render_context(
            player.mpv_handle(),
            &no_opengl,
            dangling_display(DisplayKind::Unknown),
        );
        assert!(matches!(result, Err(VideoError::Create(_))));
        assert!(requested.get() > 0);
    }
}
