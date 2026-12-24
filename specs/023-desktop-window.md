---
id: "023"
title: "Desktop Window"
status: implemented
created: 2026-12-23
amends: ["001", "003"]
---

# 023: Desktop Window

Dec 23, 2026 · @Marco Vermeulen

## Summary

On a desktop, Shuriken opens as a blip. On the owner's laptop (NixOS, Hyprland 0.57.2 on
Wayland, one 2880×1800 monitor at scale 1.5), Shuriken 0.3.0 from the stable channel, started
with `flatpak run io.github.marc0der.Shuriken ~/Videos/Demo`, opened a window 20×6 logical
pixels in the middle of the screen: floating, not fullscreen, and with no class. Three faults
add up to it:

- The window states a maximum height to the compositor, and that maximum shrinks with the
  window, until it settles at a few pixels (Decisions, 'The fault behind the blip').
- Shuriken asks for fullscreen, and on Wayland the request is withdrawn a moment later by Slint
  itself (Decisions, 'Slint withdraws a fullscreen request'). The window would have been tiled
  had it not been for the first fault.
- The window gives no app ID, so the compositor cannot match it to its desktop entry or icon, and
  window rules cannot name it.

The session report hid part of it: its `window` line said `scale=1` for a window that was
drawing at 1.5. Gaming Mode never showed the first two faults: Gamescope does not enforce size
limits, and on X11, where Shuriken runs there, the fullscreen request holds and Slint stops
applying the limits once the window has asked for it. Every release since 0.1.0 has all three.

From now on the window states no size limits, and is named `io.github.marc0der.Shuriken`, as its
package is. On a desktop it is a normal window: Shuriken neither asks for fullscreen nor sizes it
to the monitor, the desktop places and sizes it, and where the desktop lets it choose, it opens
at two thirds of its monitor. The desktop's own fullscreen key makes it fullscreen. In Steam
Gaming Mode it opens fullscreen, as before. The `window` line records the limits, the app ID and
whether the window is fullscreen, and its scale is the one the window has. Gaming Mode sees
nothing new but the app ID and the report's keys.

This amends FR-8 and NFR-5 of `specs/001-steel-thread.md`, which ask for fullscreen on the
desktop as well as in Gamescope: fullscreen is now for Gamescope only (FR-3, FR-6 here). It
amends FR-18 of `specs/003-ui-test-harness.md`: the `window` line's `scale` is the window's scale
factor when the line is written, not when the window was fitted (FR-11 here). It builds on FR-1
of `specs/009-flatpak-package.md`, whose app ID the window now carries.

It needs no other spec implemented first.

## Scope

**In scope**

- The window's size limits, and a Layer A check of them in every state (FR-1, FR-2).
- The window on a desktop compositor: no fullscreen, a default size, and the compositor's
  fullscreen key (FR-3 to FR-5); the window in Gamescope, unchanged, and the fit switch (FR-6,
  FR-7).
- The window's app ID on Wayland and X11 (FR-8, FR-9).
- The `window` report line: four new keys, and `scale` read when the line is written (FR-10,
  FR-11).

**Out of scope**

- The message when no folder is given and no Videos folder is configured. Without
  `~/.config/user-dirs.dirs`, Shuriken prints only `Error: usage: shuriken <media-folder>`, as
  009's 'No folder argument' rows decided. A clearer message changes the start-up errors, not the
  window, and belongs to a later spec.
- A setting or switch for fullscreen on the desktop, a control of Shuriken's own for fullscreen,
  and remembering the window's size or monitor. The compositor's own fullscreen key puts the
  window into fullscreen and takes it out.
- Choosing the monitor on a desktop with several.
- Window rules for Hyprland, KWin or any other compositor, shipped with Shuriken.
- `StartupWMClass` in the desktop entry, and the instance part of X11's `WM_CLASS` (Decisions,
  'The X11 instance name').
- A display profile for the owner's laptop. 2880×1800 is 16:10, as legion-go-2 and legion-go are,
  so its layout is already checked (`rules/ui-testing.md`, RULE-102).
- Any change to how the window behaves inside Gamescope, but its app ID (FR-6).
- Any change to Slint. The fix of the withdrawn fullscreen request in Slint's winit backend is
  offered upstream on its own (Decisions, 'Slint withdraws a fullscreen request').

## Terms

- **Size limits:** the minimum and maximum size a window states to the windowing system, which a
  compositor may enforce: a Wayland toplevel's `set_min_size` and `set_max_size`, X11's
  `WM_NORMAL_HINTS`. Slint derives them from the window's layout.
- **Desktop compositor:** a Wayland compositor or X11 window manager other than Gamescope, such
  as Hyprland or KWin. Steam's Desktop Mode on the Legion Go 2 is a desktop compositor.
- **Gamescope:** detected as the `platform` line's `gamescope=yes` says (009 FR-10), which Steam
  Gaming Mode always is, and which a nested `gamescope -- shuriken` on a desktop is too.
- **App ID:** the name a window gives the windowing system for the app it belongs to: a Wayland
  toplevel's app ID, or the class part of an X11 window's `WM_CLASS`. Compositors match it to
  desktop entries, for the window's name and icon, and window rules match it.
- **Default size:** the size Shuriken asks for its window on a desktop compositor (FR-4).

## Functional requirements

### Size limits

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Size limits | The window states no minimum and no maximum size, in every state of every screen and at every size: the compositor may give it any size, and the layout follows the size it gets (`rules/ui.md`, RULE-006). No element of the window, shown, hidden or never drawn, adds a limit, so the limits never depend on the window's own size, on `Theme` or on what the window shows. |
| FR-2 | No visible change | Every screen looks as it does today, at every profile. The overlays keep the sizes and places the hidden measures give them (006 FR-17 to FR-22, 012 FR-5), and no pixel hash changes. |

### Desktop and Gaming Mode

| ID | Area | Requirement |
| --- | --- | --- |
| FR-3 | Desktop window | On a desktop compositor, Shuriken never asks for fullscreen and never sizes the window to its monitor: the compositor places and sizes it, tiled or floating, and the layout follows the size it gets (`rules/ui.md`, RULE-006). This amends 001 FR-8 and NFR-5, which asked for fullscreen on the desktop too: on a desktop, the video plays at the window's size, sharp at the window's scale. |
| FR-4 | Default size | On a desktop compositor, Shuriken asks once for a default size for the window: two thirds of the monitor's size in each direction, rounded down to whole physical pixels, so the window keeps the monitor's aspect ratio. The monitor is the one winit reports for the window, as for the fit. A compositor that places windows itself, as a tiling one does, may give another size, and Shuriken does not ask again. |
| FR-5 | Fullscreen by the user | On a desktop compositor, the compositor's own fullscreen key, or its window menu, puts the window into fullscreen and takes it out, and the layout follows. Shuriken never puts the window into fullscreen or takes it out itself. |
| FR-6 | Gaming Mode | Inside Gamescope, Shuriken sizes the window to the screen and asks for fullscreen as 0.3.0 does (`rules/platform.md`, RULE-005; 009 FR-10). Nothing else of its window changes there but the app ID. |
| FR-7 | Fit switch | `SHURIKEN_NO_FIT` keeps its meaning (001, Decisions, 'Window fit switch'): it turns off Shuriken's sizing of the window, which is the fit inside Gamescope and the default size outside it. Inside Gamescope, fullscreen is still asked for. |

### App ID

| ID | Area | Requirement |
| --- | --- | --- |
| FR-8 | App ID | The window's app ID is `io.github.marc0der.Shuriken`, the app ID of 009 FR-1, in and out of the Flatpak, for release and devel builds alike: on Wayland the toplevel's app ID, on X11 the class of `WM_CLASS`. The window has it from its creation, so the compositor knows it before the window's first frame. |
| FR-9 | App ID error | When Slint does not take the app ID, Shuriken writes `Error: app id: <reason>` to stderr and the report, and runs on without it (`rules/diagnostics.md`, RULE-005). |

### Report

| ID | Area | Requirement |
| --- | --- | --- |
| FR-10 | Report: window | The `window` line keeps its keys (`rules/diagnostics.md`, RULE-002) and gains four, after `test_redraw`, in this order. `min_size` and `max_size`: the size limits Slint derives from the window's layout when the line is written, whether or not it states them to the windowing system at that moment, each `<w>x<h>` in logical pixels with up to two decimals, trailing zeros dropped as for `scale`, or `none`. `fullscreen`: `yes` when the windowing system reports the window fullscreen when the line is written, else `no`. `app_id`: the app ID Slint took, or `none`. `fit` keeps its meaning, the window sized to the monitor, so it says `no` on a desktop compositor, where Shuriken asks for the default size instead (FR-4). |
| FR-11 | Report: scale | Amends 003 FR-18: `scale` is the window's scale factor when the line is written, at the moment `after` is read, so `after` divided by `scale` is the window's logical size. Its format, and `unknown`, stay as 003 FR-18 says. |

On the owner's laptop, with Hyprland tiling the window beside one other, the `window` line then
ends
`after=1412x849 fit=no scale=1.5 test_redraw=no min_size=none max_size=none fullscreen=no app_id=io.github.marc0der.Shuriken`,
where 0.3.0's ended `after=30x9 fit=yes scale=1 test_redraw=no`.

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| The user puts the window into fullscreen with the compositor's key, then takes it out | Fullscreen on the window's monitor, then back to the size the compositor gives, with no limits from Shuriken (FR-1); the layout follows each time (FR-5). Slint's copy of the state follows the compositor: it withdraws nothing the user asked for. |
| A tiling compositor, such as Hyprland | It tiles the window at the size its layout gives, not the default size (FR-4). The window is neither floating nor tiny (FR-1). |
| A floating compositor, such as KWin | The window opens at the default size where the compositor places it. A compositor that placed the window at its first size and keeps that top-left corner when it takes the default size shows it off centre; the user can move it. |
| The user makes the window very small | The layout scales down with it, as `Theme` scales with the window's height. Below the smallest display profile the layout is not checked. |
| Two monitors | The window opens on the monitor the compositor chooses. The default size and the `window` line's `screen` come from the monitor winit reports for the window when the fit runs, as before; when winit reports none yet, as on Wayland before the compositor has placed the window, it is the first monitor winit lists. So with several monitors, the default size can be two thirds of another monitor, and `screen` and `after` can differ. |
| `SHURIKEN_NO_FIT` set | No sizing by Shuriken, `fit=no` (FR-7). On a desktop the window keeps the size it opened at; inside Gamescope fullscreen is still asked for. |
| An X11 desktop, or Xwayland on a Wayland desktop | A normal window, as on Wayland (FR-3, FR-4), with `fullscreen=no`. The class of `WM_CLASS` is the app ID (FR-8). |
| Steam's Desktop Mode, or Shuriken started from Steam on a desktop | A desktop compositor: a normal window (FR-3). Only Gamescope gives fullscreen. |
| Inside Gamescope, on X11 (the default) or on Wayland with `SHURIKEN_WAYLAND`, or nested with `gamescope -- shuriken` | Fitted to the screen and asked for fullscreen as in 0.3.0 (FR-6), with `fit=yes`. The app ID is the only change Gamescope sees. |
| Slint does not take the app ID | `Error: app id: <reason>`, `app_id=none`, and Shuriken runs on (FR-9). |
| The compositor gives the window a new scale after it opens, as Hyprland did (1.5 after 1) | The layout follows (`rules/ui.md`, RULE-006). The `window` line, written after it, has the new scale (FR-11). |
| The `window` line says `before=0x0` | The window had not had its first size yet when the fit ran. With nothing in the window's layout to size it, Slint asks for no first size, and winit opens the window at its default of 800×600 logical pixels until the fit or the default size sizes it. Nothing is wrong. |
| A compositor rule names the window by its class, such as a Hyprland `windowrule` for `class:io.github.marc0der.Shuriken` | It applies, as to any app. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Settled window | On the owner's laptop, the window is tiled at the size Hyprland's layout gives by the time the `window` line is written, and the line says so: `after` equal to that size in physical pixels, `fit=no` and `fullscreen=no`. |
| NFR-2 | Gaming Mode unchanged | On the Legion Go 2 in Gaming Mode, the report's `platform`, `display` and `window` lines hold the values they held with 0.3.0, but for the keys this spec adds, and 001 NFR-1 to NFR-4 hold for a 1080p file. |

## UI tests

These tests use the harness, profiles, test library and states of 003, 005, 006, 007, 012, 015,
018, 019 and 022, unchanged. Layer B adds no step.

| ID | Layer | Test |
| --- | --- | --- |
| UT-33 | A | Every Layer A render, of every state at every profile, also checks that the window states no minimum and no maximum size (FR-1). A failure names the profile, the state and the limits. It fails on the code before this spec (`rules/ui-testing.md`, RULE-201). |
| UT-34 | A | No pixel hash changes at any profile (FR-2), and `cargo xtask ui-diff` against the commit before the change lists no changed, added or removed state. |
| UT-35 | B | `cargo xtask ui-check` passes, and its session report's `window` line, inside Gamescope, has `fit=yes`, `min_size=none`, `max_size=none` and `app_id=io.github.marc0der.Shuriken`, besides the keys 003 ST-2 checks. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/platform.md`:**
  - Add a Must Have rule, RULE-011: 'The window states no minimum or maximum size: no element of
    `AppWindow` adds a size limit (`specs/023-desktop-window.md`, FR-1). *Why:* Slint merges the
    layout constraints of every child of the window that binds neither `x` nor `y` into the
    window's minimum and maximum size. Children sized from `Theme`, which scales with the
    window's height, then limit the window by its own height, and Hyprland shrank 0.3.0's window
    to 20×6. Gamescope does not enforce the limits, so only a desktop compositor shows the fault.'
  - Add a Should Have rule, RULE-108: 'Give the window the app ID `io.github.marc0der.Shuriken`
    before it is created, in and out of the Flatpak. *Why:* without it, a compositor cannot
    match the window to its desktop entry and icon, and window rules cannot name it.'
  - RULE-005 becomes: 'Inside Gamescope, after the window exists, size it to the monitor's
    physical size, then ask for fullscreen. Never rely on the fullscreen request alone. *Why:*
    Gamescope's Wayland server ignores it, and the window is upscaled and blurry.'
  - Add a Should Have rule, RULE-109: 'On a desktop compositor, never ask for fullscreen and never
    size the window to its monitor: ask once for two thirds of the monitor's size, and leave
    fullscreen to the compositor's own key (`specs/023-desktop-window.md`, FR-3 to FR-5). *Why:*
    outside Gaming Mode, Shuriken is a window among others, and opening fullscreen there is
    jarring.'
  - RULE-102's list 'screen and window size, decoding mode' becomes 'screen and window size, the
    window's size limits, whether it is fullscreen, its app ID, decoding mode'.
  - Decision Framework, *When facing edge cases:* add 'New desktop compositor: check the window's
    class, fullscreen state and size with the compositor's own tool, such as
    `hyprctl clients -j`, as well as the report.'
  - Quality Gates, *Testing requirements:* add 'On a desktop compositor, the compositor's own
    listing shows the window as a normal window, neither fullscreen nor floating on a tiling
    compositor, with the app ID `io.github.marc0der.Shuriken`.'
  - TL;DR, *Critical Rules:* add 'Must state no size limits for the window'.
  - Core Principle 4, 'only the session report from a real GPU decides whether an integration
    works', becomes 'the session report from a real GPU, and on a desktop the compositor's own
    listing, decide whether an integration works'.
- **`rules/diagnostics.md`, RULE-003:** 'screen size, window size before and after fitting, the
  window's scale factor,' becomes 'screen size, window size before and after fitting, the
  window's scale factor when the size after fitting is read, its size limits, whether it is
  fullscreen, its app ID,'.
- **`rules/ui-testing.md`:** add a Must Have rule, RULE-009: 'Every Layer A render also checks
  that the window states no minimum or maximum size (`specs/023-desktop-window.md`, UT-33).
  *Why:* Layer A's off-screen window and Gamescope both ignore the limits, so nothing else sees
  them before a desktop compositor does.'
- **`rules/testing.md`, RULE-005:** 'hardware decoding, Gamescope behaviour or frame timing'
  becomes 'hardware decoding, Gamescope or desktop compositor behaviour, or frame timing'.
- **`docs/legion-go-2.md`, section 4:** the bullet '`window:` has `after` equal to `screen`.'
  becomes '`window:` has `after` equal to `screen`, `min_size=none max_size=none`, and
  `app_id=io.github.marc0der.Shuriken`.'
- **`README.md`, Install:** before the paragraph 'How to add Shuriken to Steam…', add 'On a
  desktop, Shuriken opens as a normal window, at two thirds of its monitor where the desktop lets
  it choose, and the desktop's own fullscreen key makes it fullscreen. In Steam Gaming Mode it
  opens fullscreen. Its window's app ID is `io.github.marc0der.Shuriken`, which window rules can
  match.'

## Acceptance criteria

The suite proves the size limits Slint derives, the report's keys, the app ID Shuriken hands
Slint, and when Shuriken asks for fullscreen and which size. Only a compositor shows what it does
with them, so fullscreen, the window's size and its class are proven on the owner's laptop and
on the device (`rules/testing.md`, RULE-005).

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-33 to UT-35 pass.
- When the change touches `ui/`, `cargo xtask ui-evidence` gives the screenshots of 005, 006,
  007 and 012 at every profile, each as before, opened and recorded as `rules/ui-testing.md`,
  RULE-002 and RULE-003 require.
- The `window` line's fields are tested: `min_size` and `max_size` as `none` and as `<w>x<h>`,
  `fullscreen` as `yes` and `no`, `app_id` as the app ID and as `none`, all after `test_redraw` in
  FR-10's order; and `scale` is the scale handed in when the line is written, not the one at the
  fit (FR-11).
- What Shuriken does with the window is tested for Gamescope detected or not, with
  `SHURIKEN_NO_FIT` unset, empty or set: inside Gamescope, the fit to the screen and a
  fullscreen request; outside it, the default size and no fullscreen request (FR-3, FR-6, FR-7).
- The default size is two thirds of the monitor in each direction, rounded down, for a 2880×1800,
  a 1920×1080, a 3840×2160 and an odd-sized monitor (FR-4).
- A test reads Shuriken's sources and fails when one holds a call that takes the window out of
  fullscreen, or a fullscreen request outside the Gamescope path (FR-3, FR-5).
- The app ID Shuriken hands Slint equals the manifest's `id` and the names of the desktop entry
  and the metainfo in `flatpak/`; and a window made off screen through the same start-up path
  has Slint holding that app ID before it shows (FR-8).

**On the owner's laptop** (NixOS, Hyprland 0.57.2, eDP-1 2880×1800 at scale 1.5), with a build
of this change both from `nix-shell` and as the Flatpak, a bundle from `cargo xtask flatpak` or
CI installed with `flatpak install --user` and run with
`flatpak run io.github.marc0der.Shuriken ~/Videos/Demo`:

- `hyprctl clients -j` lists the window with `"class"` and `"initialClass"` both
  `io.github.marc0der.Shuriken`, `"title": "Shuriken"`, `"xwayland": false`,
  `"floating": false` and `"fullscreen": 0`, at the size Hyprland's layout gives.
- The report says `display: type=wayland`, and its `window` line has `screen=2880x1800`, `fit=no`,
  `scale=1.5`, `min_size=none`, `max_size=none`, `fullscreen=no` and
  `app_id=io.github.marc0der.Shuriken` (NFR-1).
- With `WAYLAND_DEBUG=1` (for the Flatpak, `flatpak run --env=WAYLAND_DEBUG=1`), the trace shows
  `xdg_toplevel.set_app_id("io.github.marc0der.Shuriken")` before the window's first commit, no
  `set_max_size` other than `(0, 0)`, no `set_min_size` above `(2, 1)`, winit's own floor, and
  no `set_fullscreen`.
- Hyprland's `fullscreen` dispatcher (Super+F) puts the window into fullscreen, `"fullscreen": 2`
  at `"size": [1920, 1200]`, and the layout follows; pressed again, it takes the window out and
  Hyprland tiles it again.
- Floated with Hyprland's float dispatcher, the window keeps a usable size, and the layout
  follows when it is resized by hand.
- From `nix-shell` with `WAYLAND_DISPLAY` unset, so that it runs on Xwayland, `hyprctl clients -j`
  shows `"xwayland": true`, the same class and `"fullscreen": 0`, and the report says
  `display: type=x11` and `fullscreen=no`.

**On a device** (verified by the owner from the session report, `rules/platform.md`, Quality
Gates)

- Legion Go 2, Steam Gaming Mode, the Flatpak from CI or the `devel` branch, started from its
  Steam shortcut as `docs/legion-go-2.md` says: the window shows and takes input as with 0.3.0.
  The report says `platform: gamescope=yes`, `display: type=x11`, and its `window` line has
  `after` equal to `screen`, `fit=yes`, `min_size=none`, `max_size=none`, `fullscreen=yes` and
  `app_id=io.github.marc0der.Shuriken`. A 1080p HEVC file plays with `hwdec=vaapi` within 001
  NFR-1 to NFR-4 (NFR-2).

## Decisions

- **The fault behind the blip.** Slint 1.19.1 builds the layout constraints of an element that
  is not a layout from every child that binds neither `x` nor `y`, merging their layout
  information: the largest minimum and the smallest maximum win. For the window, its winit
  backend hands those constraints to the windowing system as the window's minimum and maximum
  size. `AppWindow`'s six hidden measures, the info panel's heading and one of its rows and the
  bottom panel's four hint rows (006 FR-22, 012 FR-5), bind neither, so their sizes became the
  window's limits. Their sizes come from `Theme`, which scales with the window's height
  (`rules/design.md`, RULE-002), so the limit shrank with the window. On the owner's laptop on 23
  Dec 2026 it settled at a height of 6 logical pixels, with the minimum and maximum height
  equal: the trace showed `set_min_size(16, 6)` and `set_max_size(16777215, 6)`. Hyprland floated
  the window as one of fixed size, and Slint held the fit's size (`rules/platform.md`, RULE-005)
  to the limit, which the report showed as `after=30x9`, 20×6 at scale 1.5. In an experiment the
  same day, with `x` and `y` bound on the six measures, the trace showed no limits
  (`set_min_size(2, 1)`, which is winit's own floor, and `set_max_size(0, 0)`), Hyprland tiled
  the window at 941×566, and the report said `after=1412x849`.
- **What else could add a limit.** Checked in Slint 1.19.1's compiler and in the code it generated
  for `AppWindow`, 23 Dec 2026. The window's layout information merges the six measures and
  three `if` elements, and nothing else that can vary: the focus scope and the browse screen add
  nothing that limits it, and every overlay binds `x` and `y`. The three `if` elements, the quit
  dialog, Layer A's stand-in video and the video's touch area, bind neither, and edition 1.19,
  which `build.rs` sets, merges such elements too. Each adds constant information with no limit,
  because none holds a layout of its own, and their `width: root.width` and
  `height: root.height` do not enter the merge, so they never pin the window to its own size. A
  later change could still add a limit through any child that binds neither `x` nor `y`, so
  UT-33 checks every state rather than this list.
- **No limits at all.** The layout scales to any window (`rules/ui.md`, RULE-006), so Shuriken
  needs no minimum. A minimum would be a choice about how small a window is still useful, with
  nothing yet to base it on.
- **Why nothing caught it.** The measures came in with commit `cd9c2c2` ('feat(ui): measure
  overlay sizes in AppWindow', 12 Dec 2026), before 0.1.0, on Slint 1.19.1, which no release has
  changed. Gamescope does not enforce size limits, and on X11 winit reports fullscreen as soon as
  it is asked for, after which Slint stops applying the limits at all; so the Legion Go 2 fitted
  the window to its screen in every release. Layer A's off-screen window ignores the limits, and
  Layer B runs in Gamescope. Only a desktop compositor that enforces them shows the fault, so
  UT-33 reads the limits themselves.
- **Reading the limits in Layer A.** Assumption: Layer A reads them as Slint's winit backend
  derives them, from the layout information of the window's root, through `i-slint-core` as it
  reads the element tree (003, Decisions, 'Element tree from Slint's item tree'), or from the layout
  constraints Slint hands a window adapter with the window's properties
  (`slint::platform::WindowProperties::layout_constraints`). The plan picks one.
- **Reading the limits and the app ID for the report.** Assumption: the shipped binary reads both
  from Slint as Layer A reads the limits, through `i-slint-core`: the limits from the layout
  information of the window's root, with the function Slint's winit backend derives them with,
  and the app ID from the one Slint holds for the window. Slint's public API hands the limits
  only to a window adapter, which the winit backend owns, and has no getter for the app ID. So
  `i-slint-core`, a dev-dependency since 003, becomes a dependency of the app, at the version
  Slint itself is built on: no crate joins the build, and `Cargo.lock` does not change. Layer A
  (UT-33) and the report (FR-10) then read the limits through the same code. Rejected: reading
  `min-width` and its like in `.slint`, which would repeat in Shuriken Slint's rule for when a
  limit counts as none.
- **A normal window on the desktop.** The owner's decision of 24 Dec 2026, after trying a build
  of this spec that kept fullscreen on the desktop, with `cargo xtask demo` on Hyprland: opening
  fullscreen there was jarring, for a window among others. Shuriken is played from a couch in
  Gaming Mode, where Gamescope makes it the only window, and fullscreen stays there (FR-6). On a
  desktop, the desktop decides, as for any app, and its fullscreen key gives fullscreen to whoever
  wants it (FR-5). This is why the spec amends 001 FR-8 and NFR-5, which asked for fullscreen on
  the desktop too, and which no release met on a Wayland desktop. Gamescope detection (009 FR-10)
  tells the two apart, so Steam's Desktop Mode is a desktop. Rejected: a key of Shuriken's own
  for fullscreen. It adds a control, a hint and a setting, and on Wayland it would meet the
  withdrawn request (Decisions, 'Slint withdraws a fullscreen request').
- **The default size.** The window's layout scales to any size and gives the window no preferred
  size, so without one winit opens it at its default of 800×600 logical pixels, small on a TV and
  large on a handheld. Two thirds of the monitor keeps its aspect ratio, leaves room for other
  windows and suits a laptop and a TV alike. Rejected: a fixed size, which is small on a large
  monitor and too big for a small one; and remembering the last size, which needs state per
  monitor and is out of scope. Assumption: the monitor is known only once the winit window
  exists, so the default size is asked for when the fit would run, on the first tick. A floating
  compositor may then show the window at its first size for a frame, and keep that size's
  top-left corner. The plan may ask for it earlier if Slint allows it.
- **Desktop and Gaming Mode in the suite.** No test can watch a compositor, so the suite proves
  FR-3 to FR-7 from the code: the decision of what Shuriken does with the window has a test for
  each case, the default size has its arithmetic tested, and a test reads Shuriken's sources for
  fullscreen calls outside the Gamescope path.
- **Slint withdraws a fullscreen request.** Read in i-slint-backend-winit 1.19.1 and winit
  0.30.13 on 23 Dec 2026. Slint's winit backend, on every resize, copies winit's fullscreen state
  into the window's `full-screen` property. On Wayland, winit reports the state of the
  compositor's last configure, which comes only after the compositor has handled the request. A
  resize that reaches Slint in between turns the property back to `false`, and Slint then asks
  winit to leave fullscreen. The owner's trace showed `set_fullscreen` and then
  `unset_fullscreen` 0.1 ms later. On X11, winit reports the state it asked for at once, so the
  request holds there, and in Gamescope the fit does the work (`rules/platform.md`, RULE-005).
  With fullscreen left to the compositor on a desktop, Shuriken no longer meets the fault: a
  change the user makes reaches winit as a configure, and Slint follows it. Two spikes on the
  owner's laptop on 23 Dec 2026 found a way round it, asking winit directly, which an earlier
  draft of this spec chose; they are in the spec's history, at commit `8e1de62`. The cause is
  fixed in Slint on `marc0der/slint`, branch `winit-keep-pending-fullscreen`, to be offered
  upstream, where slint-ui/slint#11267 reports a related fault.
- **No new switch.** The default size and the desktop window are what Shuriken is for there, not
  workarounds, so they get no switch of their own (`rules/platform.md`, RULE-103):
  `SHURIKEN_NO_FIT` already turns off Shuriken's sizing (FR-7). The size limits were a fault in
  Shuriken's own window, and the app ID is what every desktop app gives its windows; neither gets
  a switch. The report's `min_size`, `max_size` and `app_id` show both, also on the Legion Go 2,
  where Gamescope would hide a regression.
- **The app ID, in the Flatpak too.** Flatpak tags the sandbox's Wayland connection with the app
  ID through its security context, but Hyprland names a window by the app ID of its toplevel,
  and showed `"class": ""`. Slint passes the app ID to winit when it creates the window: on
  Wayland as the toplevel's app ID, on X11 as `WM_CLASS`. Slint needs its platform before it
  takes the app ID, and the window takes it only at creation, so it is given between choosing
  the backend and showing the window. Devel builds share the app ID (014).
- **The X11 instance name.** Slint gives winit the app ID as the class of `WM_CLASS` and an empty
  string as the instance. Without an app ID, winit uses the program's name, `shuriken`, for both.
  Desktops match the class to the desktop entry; a window manager rule on the instance would see
  an empty string. Accepted: setting the instance would mean setting winit's window attributes
  past Slint.
- **Gamescope and the new class.** Inside Gamescope on X11, the class changes from `shuriken` to
  the app ID. Assumption: Gamescope chooses the window to show by Steam's own window properties
  and its focus rules, not by the class. The device check of the acceptance criteria confirms it.
- **`scale` when the line is written.** Shuriken fits the window on its first tick. On a Wayland
  desktop the compositor tells the window its scale after that: Hyprland sent
  `preferred_scale(180)`, 1.5, after its first configure. So 0.3.0's report put `scale=1` beside
  an `after` measured at 1.5, and the logical size could not be read from the line. Inside
  Gamescope, the scale is known before the fit, from `Xft.dpi` in Layer B and from the panel on a
  device, so Layer B's ST-2 check and Gaming Mode reports read as before. Reports from before this
  spec hold the scale at the fit.
- **Limits in logical pixels.** The `window` line's other sizes are physical. Slint keeps the
  limits in logical pixels, and a Wayland compositor receives them so, which a `WAYLAND_DEBUG`
  trace shows after Slint rounds them to whole physical pixels and winit back to whole logical
  pixels, so a side can differ from the report by one pixel. A side with no limit is 16777215,
  Slint's stand-in for none, which a physical value would only obscure.
- **`fullscreen` reads the windowing system.** On Wayland it is the compositor's last configure,
  a granted state. On X11 it is what winit asked for, so only the compositor's own listing proves
  fullscreen there.
