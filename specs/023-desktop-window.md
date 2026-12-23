---
id: "023"
title: "Desktop Window"
status: draft
created: 2026-12-23
amends: ["003"]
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
  itself (Decisions, 'Why the request withdraws itself').
- The window gives no app ID, so the compositor cannot match it to its desktop entry or icon, and
  window rules cannot name it.

The session report hid part of it: its `window` line said `scale=1` for a window that was
drawing at 1.5. Gaming Mode never showed the first two faults: Gamescope does not enforce size
limits, and on X11, where Shuriken runs there, the fullscreen request holds and Slint stops
applying the limits once the window has asked for it. Every release since 0.1.0 has all three.

From now on the window states no size limits, keeps the fullscreen it asks for on a Wayland
desktop, and is named `io.github.marc0der.Shuriken`, as its package is. The `window` line records
all three, and its scale is the one the window has. Gaming Mode sees nothing new but the app ID
and the report's keys.

This amends FR-18 of `specs/003-ui-test-harness.md`: the `window` line's `scale` is the window's
scale factor when the line is written, not when the window was fitted (FR-11 here). It builds on
FR-8 and NFR-5 of `specs/001-steel-thread.md`, which ask for fullscreen on the desktop as well as
in Gamescope, and on FR-1 of `specs/009-flatpak-package.md`, whose app ID the window now carries;
it overrides neither.

It needs no other spec implemented first.

## Scope

**In scope**

- The window's size limits, and a Layer A check of them in every state (FR-1, FR-2).
- Fullscreen on a desktop compositor, its switch and its report key (FR-3 to FR-7).
- The window's app ID on Wayland and X11 (FR-8, FR-9).
- The `window` report line: five new keys, and `scale` read when the line is written (FR-10,
  FR-11).

**Out of scope**

- The message when no folder is given and no Videos folder is configured. Without
  `~/.config/user-dirs.dirs`, Shuriken prints only `Error: usage: shuriken <media-folder>`, as
  009's 'No folder argument' rows decided. A clearer message changes the start-up errors, not the
  window, and belongs to a later spec.
- A windowed start, a setting or switch for one, and remembering the window's size or monitor.
  The compositor's own fullscreen key takes the window out of fullscreen.
- Choosing the monitor on a desktop with several.
- Window rules for Hyprland, KWin or any other compositor, shipped with Shuriken.
- `StartupWMClass` in the desktop entry, and the instance part of X11's `WM_CLASS` (Decisions,
  'The X11 instance name').
- A display profile for the owner's laptop. 2880×1800 is 16:10, as legion-go-2 and legion-go are,
  so its layout is already checked (`rules/ui-testing.md`, RULE-102).
- Any change to how the window behaves inside Gamescope, but its app ID (FR-5).
- Any change to Slint. The fix of the cause in Slint's winit backend is offered upstream on its
  own (Decisions, 'Ways to keep fullscreen').

## Terms

- **Size limits:** the minimum and maximum size a window states to the windowing system, which a
  compositor may enforce: a Wayland toplevel's `set_min_size` and `set_max_size`, X11's
  `WM_NORMAL_HINTS`. Slint derives them from the window's layout.
- **Desktop compositor:** a Wayland compositor or X11 window manager other than Gamescope, such
  as Hyprland or KWin.
- **App ID:** the name a window gives the windowing system for the app it belongs to: a Wayland
  toplevel's app ID, or the class part of an X11 window's `WM_CLASS`. Compositors match it to
  desktop entries, for the window's name and icon, and window rules match it.
- **Fullscreen fix:** whatever keeps the fullscreen request of FR-3 and FR-4 from being
  withdrawn, on Wayland outside Gamescope (FR-5).

## Functional requirements

### Size limits

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Size limits | The window states no minimum and no maximum size, in every state of every screen and at every size: the compositor may give it any size, and the layout follows the size it gets (`rules/ui.md`, RULE-006). No element of the window, shown, hidden or never drawn, adds a limit, so the limits never depend on the window's own size, on `Theme` or on what the window shows. |
| FR-2 | No visible change | Every screen looks as it does today, at every profile. The overlays keep the sizes and places the hidden measures give them (006 FR-17 to FR-22, 012 FR-5), and no pixel hash changes. |

### Fullscreen

| ID | Area | Requirement |
| --- | --- | --- |
| FR-3 | Fullscreen | On a desktop compositor that grants fullscreen, Shuriken's window is fullscreen from launch, covering the monitor the compositor opened it on, with nothing for the user to do. This is 001 FR-8 and NFR-5 on the desktop. |
| FR-4 | No withdrawal | Shuriken never withdraws its own request for fullscreen, and never takes the window out of fullscreen: only the user or the compositor does. A user who leaves fullscreen stays out of it for the session, and a compositor that does not grant it keeps the window where it put it. |
| FR-5 | Where | The fullscreen fix applies on Wayland outside Gamescope alone. On X11, winit reports fullscreen as soon as it is asked for, and the single request Shuriken makes today holds. Inside Gamescope, Shuriken sizes the window to the screen and asks for fullscreen as 0.3.0 does (`rules/platform.md`, RULE-005; 009 FR-10). |
| FR-6 | Switch | `SHURIKEN_NO_FULLSCREEN_FIX`, set to a non-empty value, turns the fullscreen fix off for comparison, and FR-3 and FR-4 with it (`rules/platform.md`, RULE-103): Shuriken asks for fullscreen once, after the fit, as 0.3.0 does. An empty value counts as unset, as for `SHURIKEN_X11`. |
| FR-7 | Fit switch | `SHURIKEN_NO_FIT` keeps its meaning (001, Decisions, 'Window fit switch'): it turns off the sizing alone. Fullscreen is still asked for, and kept by FR-3 and FR-4. |

### App ID

| ID | Area | Requirement |
| --- | --- | --- |
| FR-8 | App ID | The window's app ID is `io.github.marc0der.Shuriken`, the app ID of 009 FR-1, in and out of the Flatpak, for release and devel builds alike: on Wayland the toplevel's app ID, on X11 the class of `WM_CLASS`. The window has it from its creation, so the compositor knows it before the window's first frame. |
| FR-9 | App ID error | When Slint does not take the app ID, Shuriken writes `Error: app id: <reason>` to stderr and the report, and runs on without it (`rules/diagnostics.md`, RULE-005). |

### Report

| ID | Area | Requirement |
| --- | --- | --- |
| FR-10 | Report: window | The `window` line keeps its keys (`rules/diagnostics.md`, RULE-002) and gains five, after `test_redraw`, in this order. `min_size` and `max_size`: the size limits Slint derives from the window's layout when the line is written, whether or not it states them to the windowing system at that moment, each `<w>x<h>` in logical pixels with up to two decimals, trailing zeros dropped as for `scale`, or `none`. `fullscreen`: `yes` when the windowing system reports the window fullscreen when the line is written, else `no`. `fullscreen_fix`: `yes` when the fix applies to the session (FR-5) and `SHURIKEN_NO_FULLSCREEN_FIX` is not set, else `no`. `app_id`: the app ID Slint took, or `none`. |
| FR-11 | Report: scale | Amends 003 FR-18: `scale` is the window's scale factor when the line is written, at the moment `after` is read, so `after` divided by `scale` is the window's logical size. Its format, and `unknown`, stay as 003 FR-18 says. |

On the owner's laptop, the `window` line then ends
`after=2880x1800 fit=yes scale=1.5 test_redraw=no min_size=none max_size=none fullscreen=yes fullscreen_fix=yes app_id=io.github.marc0der.Shuriken`,
where 0.3.0's ended `after=30x9 fit=yes scale=1 test_redraw=no`.

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| The compositor does not grant fullscreen, such as Hyprland with a `suppressevent fullscreen` rule for the window's class | The window stays where the compositor puts it, tiled or floating, at the size it gives, and the layout follows. Shuriken stops asking (FR-4), and the report says `fullscreen=no`. |
| The user leaves fullscreen with the compositor's key | The window takes the size the compositor gives it, with no limits from Shuriken (FR-1), and stays out of fullscreen for the session (FR-4). |
| The user makes the window very small | The layout scales down with it, as `Theme` scales with the window's height. Below the smallest display profile the layout is not checked. |
| Two monitors | Fullscreen on the monitor the compositor opened the window on. The `window` line's `screen` is the monitor winit reports for the window when the fit runs, as before; when winit reports none yet, as on Wayland before the compositor has placed the window, it is the first monitor winit lists. So with several monitors, `screen` and `after` can differ. |
| `SHURIKEN_NO_FULLSCREEN_FIX` set on Hyprland | The request is withdrawn as in 0.3.0, and Hyprland tiles the window at the size its layout gives. The window is neither floating nor tiny, because FR-1 holds without the fix. The report says `fullscreen=no fullscreen_fix=no`. |
| `SHURIKEN_NO_FIT` set | No sizing to the monitor, `fit=no`; fullscreen is still asked for and kept (FR-7). |
| An X11 desktop, or Xwayland on a Wayland desktop | Fullscreen with one request, as today, and `fullscreen_fix=no`. The class of `WM_CLASS` is the app ID (FR-8). winit on X11 reports fullscreen as soon as it is asked for, so `fullscreen=yes` there means asked for, not granted. |
| Inside Gamescope, on X11 (the default) or on Wayland with `SHURIKEN_WAYLAND` | Fitted to the screen and asked for fullscreen as in 0.3.0 (FR-5), with `fullscreen_fix=no`. The app ID is the only change Gamescope sees. |
| Slint does not take the app ID | `Error: app id: <reason>`, `app_id=none`, and Shuriken runs on (FR-9). |
| The compositor gives the window a new scale after it opens, as Hyprland did (1.5 after 1) | The layout follows (`rules/ui.md`, RULE-006). The `window` line, written after it, has the new scale (FR-11). |
| The `window` line says `before=0x0` | The window had not had its first size yet when the fit ran. With nothing in the window's layout to size it, Slint asks for no first size, and winit opens the window at its default of 800×600 logical pixels until fullscreen or the fit sizes it. Nothing is wrong. |
| A compositor rule names the window by its class, such as a Hyprland `windowrule` for `class:io.github.marc0der.Shuriken` | It applies, as to any app. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Settled window | On the owner's laptop, the window is fullscreen at the monitor's size by the time the `window` line is written, and the line says so: `after` equal to `screen`, and `fullscreen=yes`. |
| NFR-2 | Gaming Mode unchanged | On the Legion Go 2 in Gaming Mode, the report's `platform`, `display` and `window` lines hold the values they held with 0.3.0, but for the keys this spec adds, and 001 NFR-1 to NFR-4 hold for a 1080p file. |
| NFR-3 | Responsiveness | The fullscreen fix does no work on the UI thread once it has stopped asking (FR-4), and `ui_ticks/s` stays at 100 or more (001 NFR-3). |

## UI tests

These tests use the harness, profiles, test library and states of 003, 005, 006, 007, 012, 015,
018, 019 and 022, unchanged. Layer B adds no step.

| ID | Layer | Test |
| --- | --- | --- |
| UT-33 | A | Every Layer A render, of every state at every profile, also checks that the window states no minimum and no maximum size (FR-1). A failure names the profile, the state and the limits. It fails on the code before this spec (`rules/ui-testing.md`, RULE-201). |
| UT-34 | A | No pixel hash changes at any profile (FR-2), and `cargo xtask ui-diff` against the commit before the change lists no changed, added or removed state. |
| UT-35 | B | `cargo xtask ui-check` passes, and its session report's `window` line has `min_size=none`, `max_size=none`, `fullscreen_fix=no` and `app_id=io.github.marc0der.Shuriken`, besides the keys 003 ST-2 checks. |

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
  - Add a Should Have rule, RULE-109: 'On Wayland outside Gamescope, ask winit for fullscreen
    directly, not through `slint::Window::set_fullscreen`, so that the request holds until the
    compositor answers it; `SHURIKEN_NO_FULLSCREEN_FIX` turns this off (RULE-103). *Why:* Slint's winit backend copies winit's fullscreen state into the window
    on every resize, and on Wayland winit reports fullscreen only once the compositor confirms
    it, so a resize in between withdraws the request.'
  - RULE-102's list 'screen and window size, decoding mode' becomes 'screen and window size, the
    window's size limits, whether it is fullscreen, its app ID, decoding mode'.
  - Decision Framework, *When facing edge cases:* add 'New desktop compositor: check the window's
    class, fullscreen state and size with the compositor's own tool, such as
    `hyprctl clients -j`, as well as the report.'
  - Quality Gates, *Testing requirements:* add 'On a desktop compositor, the compositor's own
    listing shows the window fullscreen, at the monitor's size, with the app ID
    `io.github.marc0der.Shuriken`.'
  - TL;DR, *Critical Rules:* add 'Must state no size limits for the window'.
  - Core Principle 4, 'only the session report from a real GPU decides whether an integration
    works', becomes 'the session report from a real GPU, and on a desktop the compositor's own
    listing, decide whether an integration works'.
- **`rules/diagnostics.md`, RULE-003:** 'screen size, window size before and after fitting, the
  window's scale factor,' becomes 'screen size, window size before and after fitting, the
  window's scale factor when the size after fitting is read, its size limits, whether it is
  fullscreen and whether the fullscreen fix is on, its app ID,'.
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
  desktop, Shuriken opens fullscreen on its monitor, and the desktop's own fullscreen key takes it
  out. Its window's app ID is `io.github.marc0der.Shuriken`, which window rules can match.'

## Acceptance criteria

The suite proves the size limits Slint derives, the report's keys and the app ID Shuriken hands
Slint. Only a compositor shows what it does with them, so fullscreen, the window's size and its
class are proven on the owner's laptop and on the device (`rules/testing.md`, RULE-005).

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-33 to UT-35 pass.
- When the change touches `ui/`, `cargo xtask ui-evidence` gives the screenshots of 005, 006,
  007 and 012 at every profile, each as before, opened and recorded as `rules/ui-testing.md`,
  RULE-002 and RULE-003 require.
- The `window` line's fields are tested: `min_size` and `max_size` as `none` and as `<w>x<h>`,
  `fullscreen` as `yes` and `no`, `app_id` as the app ID and as `none`, all after `test_redraw` in
  FR-10's order; and `scale` is the scale handed in when the line is written, not the one at the
  fit (FR-11).
- `fullscreen_fix` has a test for every combination of the display type (`wayland`, `x11`,
  `unknown`), Gamescope detected or not, and `SHURIKEN_NO_FULLSCREEN_FIX` unset, empty or set
  (FR-5, FR-6).
- The decision whether the fix applies is tested for every combination of FR-5 and FR-6, and
  Shuriken never asks to leave fullscreen (FR-4).
- The app ID Shuriken hands Slint equals the manifest's `id` and the names of the desktop entry
  and the metainfo in `flatpak/`; and a window made off screen through the same start-up path
  has Slint holding that app ID before it shows (FR-8).

**On the owner's laptop** (NixOS, Hyprland 0.57.2, eDP-1 2880×1800 at scale 1.5), with a build
of this change both from `nix-shell` and as the Flatpak, a bundle from `cargo xtask flatpak` or
CI installed with `flatpak install --user` and run with
`flatpak run io.github.marc0der.Shuriken ~/Videos/Demo`:

- `hyprctl clients -j` lists the window with `"class"` and `"initialClass"` both
  `io.github.marc0der.Shuriken`, `"title": "Shuriken"`, `"xwayland": false`,
  `"floating": false`, `"fullscreen": 2` (fullscreen, not 1, maximised) and
  `"size": [1920, 1200]`.
- The report says `display: type=wayland`, and its `window` line has `screen=2880x1800`,
  `after=2880x1800`, `scale=1.5`, `min_size=none`, `max_size=none`, `fullscreen=yes`,
  `fullscreen_fix=yes` and `app_id=io.github.marc0der.Shuriken` (NFR-1).
- With `WAYLAND_DEBUG=1` (for the Flatpak, `flatpak run --env=WAYLAND_DEBUG=1`), the trace shows
  `xdg_toplevel.set_app_id("io.github.marc0der.Shuriken")` before the window's first commit, no
  `set_max_size` other than `(0, 0)`, no `set_min_size` above `(2, 1)`, winit's own floor, and
  no `unset_fullscreen` before the user leaves fullscreen.
- Hyprland's `fullscreen` dispatcher takes the window out of fullscreen. It tiles, the layout
  follows its new size, and it stays out of fullscreen.
- With `SHURIKEN_NO_FULLSCREEN_FIX=1`, the window is tiled, with `"floating": false`, at the size
  Hyprland's layout gives it, and the report says `fullscreen_fix=no`.
- From `nix-shell` with `WAYLAND_DISPLAY` unset, so that it runs on Xwayland, `hyprctl clients -j`
  shows `"xwayland": true`, the same class and `"fullscreen": 2`, and the report says
  `display: type=x11` and `fullscreen_fix=no`.

**On a device** (verified by the owner from the session report, `rules/platform.md`, Quality
Gates)

- Legion Go 2, Steam Gaming Mode, the Flatpak from CI or the `devel` branch, started from its
  Steam shortcut as `docs/legion-go-2.md` says: the window shows and takes input as with 0.3.0.
  The report says `platform: gamescope=yes`, `display: type=x11`, and its `window` line has
  `after` equal to `screen`, `fit=yes`, `min_size=none`, `max_size=none`, `fullscreen_fix=no` and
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
- **FR-4 in the suite.** Assumption: no test can watch a compositor, so the suite proves FR-4 from
  the code. The decision of FR-5 and FR-6 has two outcomes, and each asks for fullscreen; and a
  test reads Shuriken's sources and fails when one holds a call that takes the window out of
  fullscreen.
- **Fullscreen on the desktop too.** 001 FR-8 and NFR-5 ask for fullscreen on the desktop, and
  Shuriken has no window controls of its own: it is played from a couch with a gamepad. The
  compositor's own fullscreen key takes it out, and FR-4 leaves it out.
- **Why the request withdraws itself.** Read in i-slint-backend-winit 1.19.1 and winit 0.30.13
  on 23 Dec 2026. Slint's winit backend, on every resize, copies winit's fullscreen state into
  the window's `full-screen` property, as winit has no event for a change of state. On Wayland,
  winit reports the state of the compositor's last configure, which comes only after the
  compositor has handled the request. A resize that reaches Slint in between turns the property
  back to `false`, and Slint then asks winit to leave fullscreen, which sends `unset_fullscreen`.
  The owner's trace shows `set_fullscreen` and then `unset_fullscreen` 0.1 ms later, before the
  compositor sent any configure after the request. On X11, winit reports the state it asked for
  at once, so the request holds there.
- **Ways to keep fullscreen.** The fix is (e), chosen by the spike (Decisions, 'The fullscreen
  spike'). `SHURIKEN_NO_FULLSCREEN_FIX` goes back to `slint::Window::set_fullscreen` (FR-6).
  (a) is rejected: Hyprland does not grant fullscreen in its first configure. (b) is rejected:
  one `unset_fullscreen` still reaches the compositor, against FR-4, and asking after the first
  frame still lost the race once in three runs. (c) works, but not for this spec: the fork goes
  once Shuriken is back on a Slint release, which would take the fix with it. It is offered
  upstream on its own instead. (d) is rejected: it breaks `rules/platform.md`, RULE-005.
  - (a) Ask for fullscreen before the window is created. Slint keeps such a request and hands it
    to winit with the window, and winit on Wayland sends it before the window's first commit and
    waits for the compositor's first configure, which then holds the fullscreen state, before it
    hands the window over. One request, no polling, and no frame of a smaller window. It changes
    the window's first state, so it must stay out of Gamescope (FR-5), and it relies on the
    compositor granting fullscreen in its first configure.
  - (b) Ask again when Slint has withdrawn a request the compositor never answered, within the
    bound of FR-4. It keeps today's order, fit then fullscreen. But one withdrawal still reaches
    the compositor, which may show a smaller window for a moment, and Shuriken must watch the
    window's state on its tick until the compositor answers.
  - (c) Change Slint so that its winit backend adopts winit's fullscreen state only when winit's
    state changes, in Shuriken's Slint fork, and offer it upstream. It fixes the cause, for every
    Slint app. But the fork exists for one EGL change and is meant to go once a Slint release
    carries it; a second change keeps Shuriken on the fork longer and must be carried over to
    every Slint upgrade until upstream takes it.
  - (d) Leave out the fit's size request on a Wayland desktop, whose resize withdrew the request
    in the owner's trace. A change of scale from the compositor, which Hyprland sent right after,
    can still resize the window before the fullscreen configure, so it narrows the race without
    closing it. Not enough on its own.
  - Rejected: setting the window's `full-screen` property in `.slint` instead of asking from Rust.
    In Slint 1.19.1, the call Shuriken makes sets that same property, and Slint's copy of winit's
    state writes over a `.slint` binding as it does over the call.
  - (e) Ask winit for fullscreen directly, through Slint's public `WinitWindowAccessor`, which
    the fit already uses for the monitor size, instead of through `slint::Window`. Slint's
    `full-screen` property stays `false` while the request is pending, so its copy of winit's
    state finds nothing to change and sends nothing. When the compositor grants the request,
    winit reports fullscreen and Slint copies it as `true`. It needs the winit window to exist,
    as the fit does already (`fit_to_monitor` returns `None` until then): a request made before
    is lost. It works on the fork and on a Slint release alike, through public API, and a Slint
    maintainer suggested the same route for setting winit's fullscreen (slint-ui/slint#8944).
  - Chosen: (e). The cause is Slint's, and is open upstream as slint-ui/slint#11267 in another
    form; once a Slint release fixes it, (e) can go back to `slint::Window::set_fullscreen`.
- **The fullscreen spike.** Run on the owner's laptop on 23 Dec 2026 (Hyprland 0.57.2, Wayland,
  eDP-1 2880×1800 at scale 1.5), with throwaway builds of this branch that had the size limits
  of FR-1 removed, read with `WAYLAND_DEBUG=1` and `hyprctl clients -j`:
  - 0.3.0's order, fit then fullscreen: `set_fullscreen`, then `unset_fullscreen` 7 ms later;
    tiled at 941×566.
  - (a), fullscreen asked for before the window is created: `set_fullscreen` goes out before the
    first commit, but Hyprland's first configure is the tiled 950×575, and Slint sends
    `unset_fullscreen` 66 ms later; tiled. The same with `SHURIKEN_NO_FIT`.
  - Fullscreen asked for 1.5 s after start: granted in under 1 ms, 1920×1200, `"fullscreen": 2`,
    with no withdrawal. Hyprland grants a request once the window is mapped.
  - (b)-like, fullscreen asked for once on the turn after the first frame, none at the fit:
    fullscreen in two runs of three. In the third, Hyprland's configure for the scale change
    (941×566, not fullscreen) came between the request and its answer, and Slint withdrew the
    request. Any timing Shuriken picks can lose this race.
  - (c), the fork's sync step adopting winit's fullscreen state only when winit's state changes
    (a field holding the state winit last reported, compared before Slint's own state is set):
    fullscreen at 1920×1200 in five runs of five, one `set_fullscreen` and no
    `unset_fullscreen`, the fit and the order of 0.3.0 unchanged. The old sync, switched back on,
    gave the tiled window again. Leaving fullscreen with the compositor's key (Super+F,
    `hl.dsp.window.fullscreen()`) left the window tiled, and Slint followed with
    `unset_fullscreen` only after Hyprland's configure; pressing it again went back to
    fullscreen. FR-3 and FR-4 hold.
  - (e), the fit asking winit for fullscreen directly, on the unchanged fork: fullscreen at
    1920×1200 in eight runs of eight, one `set_fullscreen` and no `unset_fullscreen`, the fit
    and the order of 0.3.0 unchanged, and Slint's `is_fullscreen()` `true` 4 s in. The same
    build with `slint::Window::set_fullscreen` gave the tiled window. The request was then sent
    on a timer from 0 ms to 400 ms after the window was shown: at 300 ms, Hyprland's configure
    for the scale change (941×566, not fullscreen) came between the request and its answer,
    the race (b) lost, and the window still ended fullscreen with no `unset_fullscreen`. At
    0 ms the winit window did not exist yet and no request was sent. Super+F behaved as with
    (c).
- **The fix on Wayland outside Gamescope only.** The withdrawal needs Wayland's late
  confirmation. Inside Gamescope, the fullscreen request is ignored and the fit does the work
  (`rules/platform.md`, RULE-005), and Gaming Mode on the Legion Go 2, the primary target, works
  today. Keeping the fix out of it keeps its risk off the device.
- **A switch for the fullscreen fix only.** The fix works around Slint, so it gets
  `SHURIKEN_NO_FULLSCREEN_FIX` and `fullscreen_fix` (`rules/platform.md`, RULE-103). The size
  limits were a fault in Shuriken's own window, not a workaround, and the app ID is what every
  desktop app gives its windows; neither gets a switch. The report's `min_size`, `max_size` and
  `app_id` show both, also on the Legion Go 2, where Gamescope would hide a regression.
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
