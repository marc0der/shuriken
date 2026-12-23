//! The mpv render context, drawn into Slint's OpenGL framebuffer from the rendering notifier.

use std::cell::Cell;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::num::NonZeroU32;
use std::ptr::{self, NonNull};
use std::rc::Rc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use glow::HasContext;
use libmpv2_sys::{
    MPV_RENDER_API_TYPE_OPENGL, mpv_handle, mpv_opengl_fbo, mpv_opengl_init_params,
    mpv_render_context, mpv_render_param, mpv_render_param_type,
    mpv_render_param_type_MPV_RENDER_PARAM_ADVANCED_CONTROL,
    mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
    mpv_render_param_type_MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
    mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y, mpv_render_param_type_MPV_RENDER_PARAM_INVALID,
    mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO,
    mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
    mpv_render_param_type_MPV_RENDER_PARAM_WL_DISPLAY,
    mpv_render_param_type_MPV_RENDER_PARAM_X11_DISPLAY,
    mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME,
};
use slint::{
    ComponentHandle, GraphicsAPI, PhysicalSize, RenderingState, SetRenderingNotifierError,
};
use thiserror::Error;

use crate::diag::{self, Report};
use crate::platform::{self, DisplayKind, NativeDisplay};
use crate::player::mpv_error_text;

/// What the UI thread shares with the rendering notifier.
#[derive(Debug)]
pub struct VideoState {
    /// The display connection mpv's render context was created with.
    pub display: Cell<DisplayKind>,
    /// Whether mpv's frames are drawn; while browsing the mpv render is skipped (`rules/platform.md`, RULE-104).
    pub playing: Cell<bool>,
    /// Whether the next new video frame is read back for the `first_frame` probe (`rules/diagnostics.md`, RULE-102).
    pub probe_armed: Cell<bool>,
}

impl Default for VideoState {
    fn default() -> Self {
        Self {
            display: Cell::new(DisplayKind::Unknown),
            playing: Cell::new(false),
            probe_armed: Cell::new(false),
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
    #[error("mpv cannot render a frame: {0}")]
    Render(String),
    #[error("EGL cannot set the swap interval to 0")]
    SwapInterval,
}

/// What a frame drew of mpv's video before Slint's own items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Drawn {
    /// Nothing: no render context, not playing, or mpv failed to render.
    Nothing,
    /// mpv's frame, the same video frame as before.
    SameFrame,
    /// mpv's frame, a new video frame.
    NewFrame,
}

/// Times Slint's drawing of its own items after mpv's frame, from `BeforeRendering` to
/// `AfterRendering` (`specs/006-playback-overlays.md`, NFR-1).
#[derive(Debug, Default)]
struct UiRenderTimer {
    started: Option<Instant>,
}

impl UiRenderTimer {
    /// Starts timing at `now` when mpv's frame was drawn; otherwise leaves this frame untimed.
    fn before_rendering(&mut self, drawn: Drawn, now: Instant) {
        self.started = (drawn != Drawn::Nothing).then_some(now);
    }

    /// The time from the start to `now`, once per timed frame.
    fn after_rendering(&mut self, now: Instant) -> Option<Duration> {
        self.started
            .take()
            .map(|started| now.saturating_duration_since(started))
    }
}

type GetProcAddress<'a> = &'a dyn Fn(&CStr) -> *const c_void;
type RedrawRequest = Box<dyn Fn() + Send + Sync>;

/// The mpv render context, the GL functions it draws with and the target of its update callback.
struct RenderContext {
    /// `None` once `free` has released it.
    context: Option<NonNull<mpv_render_context>>,
    gl: glow::Context,
    redraw_request: Box<RedrawRequest>,
    render_failure_reported: bool,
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
            context: Some(context),
            gl,
            redraw_request: Box::new(redraw_request),
            render_failure_reported: false,
        };
        let callback_target: *const RedrawRequest = &raw const *render_context.redraw_request;
        // SAFETY: the context is valid, and `free` or `Drop` ends the callback before the box it
        // points to is freed.
        unsafe {
            libmpv2_sys::mpv_render_context_set_update_callback(
                context.as_ptr(),
                Some(on_mpv_update),
                callback_target.cast_mut().cast(),
            );
        };
        Ok(render_context)
    }

    /// First fetches mpv's update flags, then, while `playing`, draws mpv's frame into the bound
    /// framebuffer under the UI, without waiting for the frame's target time.
    fn draw_frame(&self, playing: bool, size: PhysicalSize) -> Result<Drawn, VideoError> {
        let Some(context) = self.context else {
            return Ok(Drawn::Nothing);
        };
        // SAFETY: the context is valid, and the UI thread is mpv's render thread.
        let update_flags = unsafe { libmpv2_sys::mpv_render_context_update(context.as_ptr()) };
        if !playing {
            return Ok(Drawn::Nothing);
        }
        // SAFETY: Slint calls `BeforeRendering` with its OpenGL context current.
        let framebuffer = unsafe { self.gl.get_parameter_i32(glow::FRAMEBUFFER_BINDING) };
        let mut target = target_fbo(framebuffer, size);
        let mut flip_y = flip_y(framebuffer);
        let mut block_for_target_time = c_int::default();
        let mut params = frame_params(&mut target, &mut flip_y, &mut block_for_target_time);
        let started = Instant::now();
        // SAFETY: the context is valid, the OpenGL context is current, and every pointer in
        // `params` outlives the call.
        let result = unsafe {
            libmpv2_sys::mpv_render_context_render(context.as_ptr(), params.as_mut_ptr())
        };
        let render_time = started.elapsed();
        // SAFETY: the OpenGL context is still current; this restores the framebuffer Slint draws into.
        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, native_framebuffer(framebuffer));
        };
        if result < 0 {
            return Err(VideoError::Render(mpv_error_text(result)));
        }
        diag::record_render(render_time);
        Ok(if has_new_frame(update_flags) {
            Drawn::NewFrame
        } else {
            Drawn::SameFrame
        })
    }

    /// Reads the whole bound framebuffer back and tells whether it is black.
    fn framebuffer_is_black(&self, size: PhysicalSize) -> bool {
        let width = i32::try_from(size.width).unwrap_or(i32::MAX);
        let height = i32::try_from(size.height).unwrap_or(i32::MAX);
        let byte_count = usize::try_from(size.width)
            .unwrap_or(usize::MAX)
            .saturating_mul(usize::try_from(size.height).unwrap_or(usize::MAX))
            .saturating_mul(4);
        let mut pixels = vec![0_u8; byte_count];
        // SAFETY: the OpenGL context is current with the framebuffer mpv drew into bound, and
        // `pixels` holds `width * height` RGBA pixels, which a pack alignment of 4 leaves unpadded.
        unsafe {
            self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            self.gl.read_pixels(
                0,
                0,
                width,
                height,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
        };
        is_black(&pixels)
    }

    /// Releases mpv's render context, then the update callback's target.
    fn free(mut self) {
        if let Some(context) = self.context.take() {
            // SAFETY: Slint calls `RenderingTeardown` with its OpenGL context current, and mpv
            // calls no update callback once the context is freed.
            unsafe { libmpv2_sys::mpv_render_context_free(context.as_ptr()) };
        }
    }
}

impl Drop for RenderContext {
    fn drop(&mut self) {
        let Some(context) = self.context else {
            return;
        };
        // SAFETY: the context is valid, and mpv calls the update callback under the same lock this
        // call takes, so no callback reads `redraw_request` once it returns. It touches no OpenGL
        // state, so it is sound without a current OpenGL context, unlike `free`.
        unsafe {
            libmpv2_sys::mpv_render_context_set_update_callback(
                context.as_ptr(),
                None,
                ptr::null_mut(),
            );
        };
    }
}

fn has_new_frame(update_flags: u64) -> bool {
    update_flags & u64::from(mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME) != 0
}

/// Whether no RGBA pixel has a red, green or blue value above 16 (`specs/001-steel-thread.md`, Decisions).
fn is_black(rgba: &[u8]) -> bool {
    let (pixels, _) = rgba.as_chunks::<4>();
    pixels
        .iter()
        .all(|[red, green, blue, _]| [red, green, blue].iter().all(|&&channel| channel <= 16))
}

fn first_frame_fields(black: bool) -> [(&'static str, &'static str); 1] {
    [("black", diag::yes_no(black))]
}

fn target_fbo(framebuffer: i32, size: PhysicalSize) -> mpv_opengl_fbo {
    mpv_opengl_fbo {
        fbo: framebuffer,
        w: c_int::try_from(size.width).unwrap_or(c_int::MAX),
        h: c_int::try_from(size.height).unwrap_or(c_int::MAX),
        internal_format: 0,
    }
}

/// The default framebuffer is bottom-up, so mpv must flip its frame there.
fn flip_y(framebuffer: i32) -> c_int {
    c_int::from(framebuffer == 0)
}

fn native_framebuffer(framebuffer: i32) -> Option<glow::NativeFramebuffer> {
    u32::try_from(framebuffer)
        .ok()
        .and_then(NonZeroU32::new)
        .map(glow::NativeFramebuffer)
}

fn frame_params(
    target: &mut mpv_opengl_fbo,
    flip_y: &mut c_int,
    block_for_target_time: &mut c_int,
) -> [mpv_render_param; 4] {
    *block_for_target_time = 0;
    [
        param(
            mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO,
            (&raw mut *target).cast(),
        ),
        param(
            mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y,
            (&raw mut *flip_y).cast(),
        ),
        param(
            mpv_render_param_type_MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
            (&raw mut *block_for_target_time).cast(),
        ),
        param(
            mpv_render_param_type_MPV_RENDER_PARAM_INVALID,
            ptr::null_mut(),
        ),
    ]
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
    let mut advanced_control = c_int::default();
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
    *advanced_control = 1;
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

/// Draws mpv's frame under the UI while playing, and writes the `first_frame` line for the first
/// new video frame after `VideoState::probe_armed` is set; reports the first failure to render.
fn draw_video(
    context: &mut RenderContext,
    size: PhysicalSize,
    state: &VideoState,
    report: &Report,
) -> Drawn {
    match context.draw_frame(state.playing.get(), size) {
        Ok(Drawn::NewFrame) if state.probe_armed.get() => {
            let black = context.framebuffer_is_black(size);
            report.line("first_frame", &first_frame_fields(black));
            state.probe_armed.set(false);
            Drawn::NewFrame
        }
        Ok(drawn) => drawn,
        Err(error) => {
            if !context.render_failure_reported {
                context.render_failure_reported = true;
                report.error(&format!("video: {error}"));
            }
            Drawn::Nothing
        }
    }
}

/// Creates mpv's render context when Slint sets up its OpenGL context, and writes the `display:`
/// report line, or an error line when the context cannot be created. Before each frame it draws
/// mpv's frame under the UI while playing, writes the `first_frame` line for the first new video
/// frame after `VideoState::probe_armed` is set, and starts timing Slint's drawing over a drawn
/// frame. After each frame it records that time with `diag::record_ui_render`, then calls
/// `after_frame`. On teardown it frees the context.
///
/// # Errors
///
/// Returns the `SetRenderingNotifierError` when the window takes no rendering notifier.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
pub fn install<C: ComponentHandle + 'static>(
    component: &C,
    mpv: *mut mpv_handle,
    report: Report,
    state: Rc<VideoState>,
    mut after_frame: impl FnMut() + 'static,
) -> Result<(), SetRenderingNotifierError> {
    let weak = component.as_weak();
    let mut render_context: Option<RenderContext> = None;
    let mut ui_render_timer = UiRenderTimer::default();
    component
        .window()
        .set_rendering_notifier(move |rendering_state, graphics_api| match rendering_state {
            RenderingState::RenderingSetup => match set_up(&weak, mpv, graphics_api) {
                Ok((context, display)) => {
                    let native_passed = display_param(display).is_some();
                    let vsync_off = platform::wants_vsync_off(display.kind)
                        && match turn_off_vsync(graphics_api) {
                            Ok(applied) => applied,
                            Err(error) => {
                                report.error(&format!("video: {error}"));
                                false
                            }
                        };
                    state.display.set(display.kind);
                    report.line(
                        "display",
                        &platform::display_fields(display.kind, native_passed, vsync_off),
                    );
                    render_context.replace(context);
                }
                Err(error) => report.error(&format!("video: {error}")),
            },
            RenderingState::BeforeRendering => {
                let drawn = match (render_context.as_mut(), weak.upgrade()) {
                    (Some(context), Some(component)) => {
                        draw_video(context, component.window().size(), &state, &report)
                    }
                    _ => Drawn::Nothing,
                };
                ui_render_timer.before_rendering(drawn, Instant::now());
            }
            RenderingState::AfterRendering => {
                if let Some(ui_render_time) = ui_render_timer.after_rendering(Instant::now()) {
                    diag::record_ui_render(ui_render_time);
                }
                after_frame();
            }
            RenderingState::RenderingTeardown => {
                if let Some(context) = render_context.take() {
                    context.free();
                }
            }
            _ => {}
        })
}

type EglGetCurrentDisplay = unsafe extern "C" fn() -> *mut c_void;
type EglSwapInterval = unsafe extern "C" fn(*mut c_void, i32) -> u32;

/// Sets the swap interval of Slint's current EGL surface to 0 (`rules/platform.md`, RULE-009).
/// Returns `Ok(false)` when Slint's OpenGL context is not EGL, for example GLX.
fn turn_off_vsync(graphics_api: &GraphicsAPI<'_>) -> Result<bool, VideoError> {
    let GraphicsAPI::NativeOpenGL { get_proc_address } = graphics_api else {
        return Ok(false);
    };
    // GLX and EGL loaders both return null for an EGL name they do not serve: GLX stubs only
    // names starting with `gl`.
    let current_display = get_proc_address(c"eglGetCurrentDisplay");
    let swap_interval = get_proc_address(c"eglSwapInterval");
    if current_display.is_null() || swap_interval.is_null() {
        return Ok(false);
    }
    // SAFETY: both pointers are non-null EGL entry points resolved under their EGL names, so
    // they have these C signatures (EGL 1.4, sections 3.1 and 3.10.3).
    let (current_display, swap_interval) = unsafe {
        (
            std::mem::transmute::<*const c_void, EglGetCurrentDisplay>(current_display),
            std::mem::transmute::<*const c_void, EglSwapInterval>(swap_interval),
        )
    };
    // SAFETY: Slint calls `RenderingSetup` on the UI thread with its OpenGL context current.
    let display = unsafe { current_display() };
    if display.is_null() {
        return Ok(false);
    }
    // SAFETY: `display` is the current EGL display, and the interval applies to the surface
    // bound to the current context, which is Slint's window surface.
    if unsafe { swap_interval(display, 0) } == 0 {
        return Err(VideoError::SwapInterval);
    }
    Ok(true)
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
        let mut advanced_control: c_int = 0;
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
    fn frame_params_render_into_the_target_without_blocking_and_end_with_a_terminator() {
        let mut target = target_fbo(7, PhysicalSize::new(1920, 1200));
        let mut flip = flip_y(7);
        let mut block_for_target_time: c_int = 1;
        let params = frame_params(&mut target, &mut flip, &mut block_for_target_time);
        let types: Vec<_> = params.iter().map(|param| param.type_).collect();
        assert_eq!(
            types,
            [
                mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO,
                mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y,
                mpv_render_param_type_MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
                mpv_render_param_type_MPV_RENDER_PARAM_INVALID,
            ]
        );
        // SAFETY: the FBO parameter points at `target`, still alive here.
        let passed_target = unsafe { &*params[0].data.cast::<mpv_opengl_fbo>() };
        assert_eq!(
            (passed_target.fbo, passed_target.w, passed_target.h),
            (7, 1920, 1200)
        );
        // SAFETY: the flip parameter points at `flip`, still alive here.
        assert_eq!(unsafe { *params[1].data.cast::<c_int>() }, 0);
        // SAFETY: the block parameter points at `block_for_target_time`, still alive here.
        assert_eq!(unsafe { *params[2].data.cast::<c_int>() }, 0);
        assert!(params[3].data.is_null());
    }

    #[test]
    fn all_zero_pixels_count_as_black() {
        assert!(is_black(&[0, 0, 0, 255, 0, 0, 0, 255]));
    }

    #[test]
    fn dark_grey_counts_as_black() {
        assert!(is_black(&[16, 16, 16, 255, 8, 12, 16, 255]));
    }

    #[test]
    fn one_channel_above_16_is_not_black() {
        assert!(!is_black(&[0, 0, 0, 255, 0, 0, 17, 255]));
        assert!(!is_black(&[0, 17, 0, 255]));
        assert!(!is_black(&[200, 40, 90, 255]));
    }

    #[test]
    fn alpha_does_not_make_a_frame_coloured() {
        assert!(is_black(&[0, 0, 0, 0, 16, 16, 16, 0]));
    }

    #[test]
    fn only_the_frame_update_flag_marks_a_new_frame() {
        assert!(has_new_frame(1));
        assert!(has_new_frame(3));
        assert!(!has_new_frame(0));
        assert!(!has_new_frame(2));
    }

    #[test]
    fn ui_render_time_runs_from_a_drawn_frame_to_after_rendering() {
        let start = Instant::now();
        for drawn in [Drawn::SameFrame, Drawn::NewFrame] {
            let mut timer = UiRenderTimer::default();
            timer.before_rendering(drawn, start);
            assert_eq!(
                timer.after_rendering(start + Duration::from_micros(1500)),
                Some(Duration::from_micros(1500)),
                "{drawn:?}"
            );
        }
    }

    #[test]
    fn a_frame_without_mpvs_frame_is_not_timed() {
        let start = Instant::now();
        let mut timer = UiRenderTimer::default();
        timer.before_rendering(Drawn::Nothing, start);
        assert_eq!(
            timer.after_rendering(start + Duration::from_millis(2)),
            None
        );
    }

    #[test]
    fn a_timed_frame_gives_its_time_once() {
        let start = Instant::now();
        let mut timer = UiRenderTimer::default();
        timer.before_rendering(Drawn::SameFrame, start);
        assert!(timer.after_rendering(start).is_some());
        assert_eq!(
            timer.after_rendering(start + Duration::from_millis(2)),
            None
        );
    }

    #[test]
    fn a_frame_without_mpvs_frame_drops_a_start_left_unfinished() {
        let start = Instant::now();
        let mut timer = UiRenderTimer::default();
        timer.before_rendering(Drawn::NewFrame, start);
        timer.before_rendering(Drawn::Nothing, start + Duration::from_millis(16));
        assert_eq!(
            timer.after_rendering(start + Duration::from_millis(17)),
            None
        );
    }

    #[test]
    fn first_frame_fields_say_yes_or_no() {
        assert_eq!(first_frame_fields(true), [("black", "yes")]);
        assert_eq!(first_frame_fields(false), [("black", "no")]);
    }

    #[test]
    fn only_the_default_framebuffer_is_flipped() {
        assert_eq!(flip_y(0), 1);
        assert_eq!(flip_y(3), 0);
    }

    #[test]
    fn target_fbo_takes_the_window_size() {
        let target = target_fbo(0, PhysicalSize::new(1280, 800));
        assert_eq!((target.fbo, target.w, target.h), (0, 1280, 800));
    }

    #[test]
    fn framebuffer_zero_rebinds_the_default_framebuffer() {
        assert_eq!(native_framebuffer(0), None);
        assert_eq!(
            native_framebuffer(4),
            Some(glow::NativeFramebuffer(NonZeroU32::new(4).unwrap()))
        );
    }

    #[test]
    fn create_resolves_gl_names_through_the_loader_and_fails_without_opengl() {
        let report_folder = tempfile::tempdir().unwrap();
        let report = Report::create(Some(report_folder.path()));
        let player = Player::new(None, &report).unwrap();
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
