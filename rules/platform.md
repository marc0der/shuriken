# Platform and Playback Integration

How Shuriken integrates with mpv, Slint, OpenGL, gamepads and Gamescope. Every rule here prevents a known problem on real hardware; breaking one brings that problem back.

## Context

*Applies to:* `video`, `player`, `platform` and `input`, and any code that runs on the UI thread
*Level:* Operational
*Audience:* Developers and coding agents

## Core Principles

1. *The UI thread is sacred:* gamepad, touch and drawing share one thread; anything that blocks it makes the app feel broken.
2. *Frames stay on the GPU:* zero-copy hardware decoding is the difference between about 13% and 35% CPU on a handheld.
3. *Native and sharp everywhere:* the app renders at the screen's real resolution, inside Gamescope and out.
4. *Measure on real hardware:* the session report from a real GPU, and on a desktop the compositor's own listing, decide whether an integration works.

## Rules

### Must Have (Critical)

- *RULE-001:* Never block the UI thread: no file or network I/O, no sleeping and no waiting on mpv in event-loop callbacks, timers or the rendering notifier. *Why:* mpv waiting inside each render cut input handling to about 24 times a second.
- *RULE-002:* Create the mpv render context with `MPV_RENDER_PARAM_ADVANCED_CONTROL = 1`. Call `mpv_render_context_update` before every render, and render with `MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME = 0`.
- *RULE-003:* Pass the window's native display (`MPV_RENDER_PARAM_WL_DISPLAY` or `MPV_RENDER_PARAM_X11_DISPLAY`) when creating the render context. *Why:* without it mpv cannot use zero-copy decoding.
- *RULE-004:* When `GAMESCOPE_WAYLAND_DISPLAY` is set and `WAYLAND_DISPLAY` is not, stay on X11 unless `SHURIKEN_WAYLAND` is set; with it set, and `SHURIKEN_X11` not set, set `WAYLAND_DISPLAY` to its value. Do this as the first statement of `main`, before any thread is spawned or window created: `env::set_var` is `unsafe` in Rust 2024 and sound only while the process has one thread (`rules/architecture.md`, RULE-006). *Why:* X11 is the default inside Gamescope. Steam Gaming Mode on the Legion Go 2 shows the window only over X11, and a Flatpak started from Steam has no launch script to set `SHURIKEN_X11`. `SHURIKEN_X11` keeps X11, which Steam Gaming Mode on the Legion Go 2 needs to show the window; Slint (from the fork in `Cargo.toml`) prefers EGL on X11 too, so zero-copy decoding works on both. Without the fork, X11 gets GLX and falls back to `vaapi-copy`.
- *RULE-005:* Inside Gamescope, after the window exists, size it to the monitor's physical size, then ask for fullscreen. Never rely on the fullscreen request alone. *Why:* Gamescope's Wayland server ignores it, and the window is upscaled and blurry.
- *RULE-006:* Keep Slint on its OpenGL renderer (femtovg on winit). Never enable another renderer or backend as the default. *Why:* the video is drawn into Slint's OpenGL framebuffer.
- *RULE-007:* Configure mpv with `vo=libmpv`, `hwdec=auto-safe` (overridable with `SHURIKEN_HWDEC`) and `keep-open=yes`. When a file has Japanese audio and English subtitles, play those, chosen as `specs/002-track-selection.md` describes, from the file's first frame; for any other file, leave track selection to mpv, which honours the file's default flags; only a replay changes it during playback: Left sets the replay's subtitle track, and its end sets back the track that showed before (`specs/027-chapter-seeks.md`, FR-10 to FR-12, FR-23). *Why:* Shuriken is built for anime first, and dual-audio releases often mark the English dub as default.
- *RULE-008:* Drain mpv's event queue from the event loop at least every 8 ms, with `wait_event(0.0)`, never with a positive timeout.
- *RULE-009:* On X11 with an EGL context, set the swap interval to 0 when the rendering context is set up (`SHURIKEN_VSYNC` keeps Slint's interval of 1). *Why:* Slint asks for vsync, and Mesa's EGL swap on X11 then waits for the vertical blank on the UI thread, which held `ui_ticks/s` at 60 (RULE-001).
- *RULE-010:* Take input only from devices gilrs maps a `South` button for (`specs/008-gamepad-discovery.md`, FR-3 and FR-4). *Why:* with `dev-input` discovery, as in every Flatpak, gilrs offers every device with a button and two axes. A touchscreen then acts as a left stick held where the finger last was, and the focus drifts.
- *RULE-011:* The window states no minimum or maximum size: no element of `AppWindow` adds a size limit (`specs/023-desktop-window.md`, FR-1). *Why:* Slint merges the layout constraints of every child of the window that binds neither `x` nor `y` into the window's minimum and maximum size. Children sized from `Theme`, which scales with the window's height, then limit the window by its own height, and Hyprland shrank 0.3.0's window to 20×6. Gamescope does not enforce the limits, so only a desktop compositor shows the fault.

### Should Have (Important)

- *RULE-101:* Read gamepads directly with gilrs. Keep a keyboard mapping too, so Steam Input keyboard layouts and desktop use still work.
- *RULE-102:* Record every platform decision in the session report: Gamescope detected, Wayland switch, display type, native display passed, swap interval turned off, screen and window size, the window's size limits, whether it is fullscreen, its app ID, whether the screen is kept awake and through which service, decoding mode.
- *RULE-103:* Every new platform workaround gets an environment variable that turns it off for comparison (as `SHURIKEN_X11` does), and a report line saying whether it was applied.
- *RULE-104:* Draw the video only while playing; while browsing, skip the mpv render entirely.
- *RULE-105:* Leave the discovery to gilrs; never set `GILRS_DISABLE_UDEV` from Shuriken. A launch inside a rootless container sets it in its launch script. *Why:* udev's notifications do not reach a rootless container, so a pad that is reconnected or replaced is never seen; on the host udev works, and in a Flatpak gilrs already watches `/dev/input`.
- *RULE-106:* Build libmpv in the Flatpak against the runtime's FFmpeg, with codecs-extra for H.264 and HEVC; never ship an FFmpeg in the package. *Why:* it keeps the package to a few small modules and lets the runtime's security updates reach the codecs; the cost is that the package needs a runtime at least as new as the one it was built on.
- *RULE-107:* The Flatpak's permissions are those of `specs/009-flatpak-package.md`, FR-3, with `--talk-name=org.freedesktop.ScreenSaver` (`specs/029-screen-awake.md`, FR-9); a new one needs its reason recorded in a spec. `tests/flatpak.rs` pins them.
- *RULE-108:* Give the window the app ID `io.github.marc0der.Shuriken` before it is created, in and out of the Flatpak. *Why:* without it, a compositor cannot match the window to its desktop entry and icon, and window rules cannot name it.
- *RULE-109:* On a desktop compositor, never ask for fullscreen and never size the window to its monitor: ask once for two thirds of the monitor's size, and leave fullscreen to the compositor's own key (`specs/023-desktop-window.md`, FR-3 to FR-5). *Why:* outside Gaming Mode, Shuriken is a window among others, and opening fullscreen there is jarring.
- *RULE-110:* While a video plays, and only then, keep the screen awake through the freedesktop screensaver service, or the desktop portal when that does not grant it (`specs/029-screen-awake.md`, FR-1 to FR-7). `SHURIKEN_NO_INHIBIT` turns it off. *Why:* Steam dims and sleeps the device after its idle time even while a film plays, and mpv's own screensaver handling does not reach Shuriken's window.

### Could Have (Preferred)

- *RULE-201:* If the report shows mistimed or delayed frames rising above 0, schedule frames by mpv's target time (`MPV_RENDER_PARAM_NEXT_FRAME_INFO`) instead of rendering as soon as a frame arrives.

## Patterns & Anti-Patterns

### ✅ Do This

```rust
// platform: called as the first statement of main
if let Some(wl) = env::var_os("GAMESCOPE_WAYLAND_DISPLAY") {
    if env::var_os("WAYLAND_DISPLAY").is_none()
        && env::var_os("SHURIKEN_WAYLAND").is_some()
        && env::var_os("SHURIKEN_X11").is_none()
    {
        // SAFETY: runs first in main, before any other thread exists.
        unsafe { env::set_var("WAYLAND_DISPLAY", wl) };
    }
}
```

### ❌ Don't Do This

```rust
// Blocks the UI thread for up to a frame at a time
ctx.render(0, w, h, true); // default: waits for the frame's target time

// Scanning a large folder inside a Slint callback
app.on_action(|_| { let files = scan_videos(&dir); /* ... */ });
```

## Decision Framework

*When rules conflict:*
1. UI responsiveness (RULE-001) wins.
2. Zero-copy decoding wins over simplicity.
3. A workaround must be measurable and switchable (RULE-103).

*When facing edge cases:*
- New device or session type: run it, read the report, compare `hwdec`, CPU, `ui_ticks/s` and window size with the reference values below.
- New desktop compositor: check the window's class, fullscreen state and size with the compositor's own tool, such as `hyprctl clients -j`, as well as the report.
- Results from a machine without a GPU (software rendering) do not count. That environment showed black video in about half of runs, which never happened on real hardware.

## Exceptions & Waivers

*Valid reasons for exceptions:*
- A device where zero-copy decoding is impossible may use `vaapi-copy`, if the report shows CPU still within budget.

*Process for exceptions:*
1. Record the device, report excerpt and reason in the progress log.
2. Keep the switch for the old behaviour (RULE-103).

## Quality Gates

- *Automated checks:* `rg -n "BLOCK_FOR_TARGET_TIME|ADVANCED_CONTROL" src/video*` finds both settings.
- *Code review focus:* blocking calls on the UI thread; render-context parameters; environment handling before window creation.
- *Testing requirements:* on a real device, the session report must show, during 1080p playback: `hwdec=vaapi` (not `vaapi-copy`) where supported, 0 dropped frames, `ui_ticks/s` of at least 100, `avg_render_ms` under 2, and the window at the screen's size. On a desktop compositor, the compositor's own listing shows the window as a normal window, neither fullscreen nor floating on a tiling compositor, with the app ID `io.github.marc0der.Shuriken`. With Steam's dim time at its shortest, a video plays past it without the screen dimming, and a paused one dims.

## Related Rules

- rules/architecture.md - module boundaries these rules live inside
- rules/diagnostics.md - the report used to verify these rules

## References

- [libmpv render API](https://github.com/mpv-player/mpv/blob/master/include/mpv/render.h) - render context, update and render parameters
- [Kodi Steam Deck development](https://kodi.wiki/view/Steam_Deck_development) - same Gamescope Wayland approach

---

## TL;DR

*Key Principles:*
- Never block the UI thread.
- Keep frames on the GPU.
- Render at the screen's native size.

*Critical Rules:*
- Must use advanced control with `BLOCK_FOR_TARGET_TIME = 0`
- Must pass the native display to mpv
- Must stay on X11 inside Gamescope unless asked, and size the window to the screen
- Must state no size limits for the window

*Quick Decision Guide:*
When in doubt: run it on real hardware and let the session report decide.
