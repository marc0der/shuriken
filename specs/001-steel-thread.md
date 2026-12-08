---
id: "001"
title: "Steel Thread"
status: implemented
created: 2026-12-06
---

# 001: Steel Thread

Dec 6, 2026 · @Marco Vermeulen

## Summary

The steel thread is the thinnest version of Shuriken that works end to end: launch it with a
folder, choose a video from a list, and watch it fullscreen with hardware decoding, controlled
by gamepad, touch or keyboard, on the desktop and inside Steam Gaming Mode (Gamescope).

It proves the whole stack (Rust, Slint, libmpv, gilrs) in one path, and every later feature
builds on it.

## Scope

**In scope**

- Launching with a media folder and listing the video files in it.
- Browsing the list and starting playback.
- Fullscreen playback with pause, seek and return to the list.
- An info panel with playback details.
- Gamepad, touch and keyboard input, all mapped to the same actions.
- Running inside Gamescope as a Wayland app, sized to the screen.
- A session report and player log for every run.
- One documented way to build and run a development build on the Legion Go 2 under Bazzite (for
  example in a Fedora distrobox with the libmpv development files), used for the on-device
  acceptance.

**Out of scope**

- Posters, metadata, series grouping or episode parsing: the list shows files only.
- Choosing a folder from inside the app, or remembering it between runs.
- Watch progress, resume or "continue watching".
- Choosing audio or subtitle tracks: the file's default tracks are used. Replaced by
  `specs/002-track-selection.md`.
- Settings of any kind.
- Packaging for Bazzite or SteamOS.

## User flow

1. The user launches `shuriken <media-folder>`.
2. The list of video files appears, with the first file focused.
3. The user moves the focus to a file and presses A, presses Enter or taps it.
4. The video plays fullscreen. The user pauses, seeks and toggles the info panel.
5. The user presses B and is back in the list, with the same file focused.
6. The user presses Start and Shuriken quits.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Launch | The media folder is the first command-line argument. |
| FR-2 | Library | Scan the folder and its subfolders for video files with the extensions MKV, MP4, M4V, AVI, MOV, WebM, TS, M2TS and WMV, matched case-insensitively. Follow symbolic links, but visit each real folder only once. Skip files and folders whose names start with a dot. |
| FR-3 | Library | Scan on a background thread. The window opens before the scan finishes and shows 'Scanning <folder>…' with no row focused. The scan hands over one complete, sorted list, and then the first row is focused. The 'no videos were found' message shows only after a finished scan finds no files. |
| FR-4 | Library | Show the files as a list sorted by path, folder by folder, ignoring case, and comparing runs of digits by their numeric value (so `Frieren - 9.mkv` comes before `Frieren - 10.mkv`), each with its file name, its folder relative to the media folder, and its size. |
| FR-5 | Browse | When the list has rows, exactly one row has focus, and moving the focus scrolls it into view. Dragging the list scrolls it without moving the focus. When a drag ends with the focused row off screen, the focus moves to the visible row nearest the middle of the list. |
| FR-6 | Browse | Move the focus one row, or one page (the number of fully visible rows, sent from the UI to the core when the window size changes), with the controls in `rules/ui.md`, RULE-002. The left stick auto-repeats as in `rules/ui.md`, RULE-102. The focus stops at the first and last row and never wraps. |
| FR-7 | Browse | Start playback of the focused file, or of a tapped file. |
| FR-8 | Playback | Play fullscreen at the screen's native resolution, with hardware decoding where the device supports it. |
| FR-9 | Playback | Pause and resume; seek 10 s back or forward; seek 60 s back or forward. |
| FR-10 | Playback | Use the audio and subtitle tracks the file marks as default. Replaced by `specs/002-track-selection.md`. |
| FR-11 | Playback | The on-screen Back button shows only while playback is paused. |
| FR-12 | Playback | Back stops playback and returns to the list, with the played file still focused. |
| FR-13 | Playback | When a file ends, playback stops and the list returns with the next file focused. After the last file, the focus stays on it. |
| FR-14 | Info panel | The info panel is hidden when playback starts, and Y or a tap on the video toggles it. A tap toggles the panel at once. A second tap within 300 ms undoes that toggle and pauses or resumes instead, so a double tap leaves the panel as it was. |
| FR-15 | Info panel | The panel shows the title, hardware decoding status, video format, frame rate, dropped frames, CPU use, display type and last input. |
| FR-16 | Input | Map every control in `rules/ui.md`, RULE-002 to an action, including Snapshot (writes a report line on demand) and Quit. |
| FR-17 | Input | Detect gamepads at launch and when they are connected or removed while running. |
| FR-18 | Gamescope | Inside Gamescope, connect as a Wayland app and size the window to the screen (`rules/platform.md`, RULE-004 and RULE-005). |
| FR-19 | Diagnostics | Write the session report and player log described in `rules/diagnostics.md`. Playback lines use exactly these keys: `codec`, `resolution`, `pixfmt`, `hwdec`, `fps`, `dropped(vo)`, `dropped(decoder)`, `mistimed`, `delayed`, `cpu`, `ui_ticks/s`, `renders/s`, `avg_render_ms`, `last_input` and `gamepad`. Every token after the label is `key=value`. A value that contains a space is written in double quotes. |

### Controls by screen

| Control | In the list | During playback |
| --- | --- | --- |
| D-pad / arrows Up, Down | Move one row | Seek 60 s forward / back |
| D-pad / arrows Left, Right | No effect | Seek 10 s back / forward |
| Left stick | Move one row | No effect |
| LB / RB, Page Up / Page Down | Move one page | No effect |
| A, Enter, Space | Play the focused file | Pause / resume |
| Y, y | No effect | Toggle the info panel |
| X, x | Snapshot | Snapshot |
| B, Esc, Backspace | No effect | Back |
| Start, q | Quit | Quit |
| Tap | Play the tapped file | Toggle the info panel |
| Double tap | No effect | Pause / resume |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| No folder argument | Print `Error: <path>: <reason>` (or the usage line) to stderr, write the same line to a new session report and an empty `mpv.log`, then exit without opening a window. |
| Folder does not exist or cannot be read | Print `Error: <path>: <reason>` (or the usage line) to stderr, write the same line to a new session report and an empty `mpv.log`, then exit without opening a window. |
| Folder holds no video files | Show the empty list with a message saying no videos were found in the folder. |
| Unreadable subfolder during the scan | Skip it, record it in the report and keep scanning. |
| File fails to play | Return to the list, show a short error message and record it in the report. |
| No gamepad connected | Run normally with touch and keyboard. |

## Non-functional requirements

Each target is met on a real device and checked from the session report
(`rules/platform.md`, Quality Gates), never from the test suite.

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Smooth playback | 0 `dropped(vo)` and 0 `dropped(decoder)` on 1080p HEVC at 59.94 fps. Judder is not measured in this spec: under mpv's default `video-sync=audio`, `mistimed` reads `unknown` and `delayed` reads 0. |
| NFR-2 | Efficiency | Zero-copy hardware decoding (`hwdec=vaapi`), under 20% of one CPU core during playback |
| NFR-3 | Input responsiveness | `ui_ticks/s` of at least 100, where a tick is one run of the event-loop timer that polls gamepads and mpv |
| NFR-4 | Render cost | `avg_render_ms` under 2, and a new key `max_render_ms` under 8 in every 15 s line after the first |
| NFR-5 | Display | Fullscreen at native resolution and sharp, on the desktop and in Gamescope |
| NFR-6 | Startup | A `startup` report line has `list_ready_ms` under 1000, measured from process start to the first frame that shows the finished scan of a 500-file folder. |
| NFR-7 | Reliability | In 20 launches in a row, each playing a reference clip whose first frame is not black, with `SHURIKEN_PROBE=1`, every report has a `first_frame: black=no` line, taken from a readback of that frame. |

## Target environments

| Environment | Session |
| --- | --- |
| Lenovo Legion Go 2 (primary) | Bazzite, Steam Gaming Mode (Gamescope), AMD GPU |
| Development machine | NixOS, Hyprland (Wayland), Intel GPU, on the desktop and in nested Gamescope |

## Acceptance criteria

**Automated** (`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`)

- Every action has a test through `App::handle` covering its effect in the list and during playback, as given in
  Controls by screen.
- Library scanning is tested against fixture folders: nested folders, mixed-case extensions, non-video files, an empty folder, a linked folder, a link loop and a hidden folder.
- Info panel and Back button visibility are tested through `App::handle`.
- The report's line format and the CPU meter's 0.5 s window are tested.
- Each case in Errors and edge cases that lives in the testable core has a test.
- The unreadable-subfolder test injects the error through the scanner's directory-reading function (a fake that returns `PermissionDenied`), not through file permissions.

**On a device** (verified by the owner from the session report)

- Every NFR target above is met, on the desktop and inside Gamescope.
- The user flow works end to end with a gamepad and with a keyboard. With touch, steps 2 to 5 work, except seeking.

## Decisions

Planning settled these open points. Each one states the assumption it rests on.

- **Error lines.** Every handled error prints `Error: <text>` to stderr and writes an `error` line to the
  report with one key, `message`, holding `<text>`. This keeps the `key=value` form of
  `rules/diagnostics.md`, RULE-002. Without an argument, `<text>` is `usage: shuriken <media-folder>`. For
  a missing or unreadable folder, it is `<path>: <reason>`. Both cases exit with status 1 before any
  window opens.
- **Playback line keys.** The 15 s lines (label `auto`), the stop line (label `stop`) and the Snapshot
  line (label `snapshot`) carry the FR-19 keys in FR-19 order, then `max_render_ms`. Assumption: "exactly
  these keys" in FR-19 fixes the key names, and NFR-4 adds one key.
- **List scrolling.** The core owns the scroll position as the index of the first visible row, and a
  drag scrolls the list by whole rows. A row is on screen when it is fully visible. When a drag ends with
  the focused row not fully visible, the focus moves to the middle fully visible row. Assumption: Slint's
  `Flickable` reports no drag end, so the core recognises taps and drags from pointer positions.
- **List messages.** An empty scan shows `No videos were found in <folder>`. A file that fails to play
  shows `Could not play <name>: <reason>` with the list, until the next playback starts.
- **Scan hand-over.** The scan thread sends its result over a channel, and the 8 ms event-loop timer
  takes it on its next tick. The result reaches the UI thread through the Slint event loop
  (`rules/architecture.md`, RULE-103), on the same path as gamepad and mpv events.
- **mpv calls on the UI thread.** With `MPV_RENDER_PARAM_ADVANCED_CONTROL`, the UI thread is mpv's render
  thread, and it must never wait for the mpv core (libmpv `render.h`, section Threading). It calls only
  the functions that `render.h` marks safe on a render thread: asynchronous commands,
  `mpv_observe_property` and `mpv_wait_event` with a zero timeout. Playback values come from observed
  properties, never from `mpv_get_property`. Amended by `specs/002-track-selection.md`.
- **Failed commands.** A player command that mpv rejects, such as a seek while the file still loads,
  writes an `error` line, and playback continues. Only a file that fails to load or play returns to the
  list with an error message. Assumption: mpv reports a failed command with `MPV_ERROR_COMMAND` and a
  failed file with another error code, while libmpv2 returns both as `Error::Raw`.
- **CPU value.** A background thread samples `/proc/self/stat` every second, so no file is read on the UI
  thread. Report lines and the info panel show the latest sample, so `cpu` covers the last second, not
  the whole 15 s.
- **First-frame probe.** With `SHURIKEN_PROBE=1`, Shuriken reads back the whole first frame that mpv
  renders after its `playback-restart` event for a file. The frame is black when no pixel has a red,
  green or blue value above 16.
- **Window fit switch.** `SHURIKEN_NO_FIT` turns off sizing the window to the monitor, and the `window`
  report line says `fit=yes` or `fit=no` (`rules/platform.md`, RULE-103).
- **X11 swap interval.** On X11, Slint's EGL context swaps with an interval of 1, so every swap
  waits for the vertical blank on the UI thread, and `ui_ticks/s` falls to the refresh rate (60 in
  nested Gamescope on the development machine, 7 Dec 2026). When the window's display is X11 and
  its OpenGL context is EGL, Shuriken sets the swap interval to 0 once, when the rendering context
  is set up (`rules/platform.md`, RULE-009). `SHURIKEN_VSYNC` keeps Slint's interval, and the
  `display` report line says `vsync_off=yes` or `vsync_off=no` (`rules/platform.md`, RULE-103).
  Assumption: Slint draws only when mpv or the UI asks for a frame, so `renders/s` stays at the
  video's frame rate, and Gamescope composites the window, so no tearing shows unless Gamescope's
  own tearing option is on.
