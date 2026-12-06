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

**Out of scope**

- Posters, metadata, series grouping or episode parsing: the list shows files only.
- Choosing a folder from inside the app, or remembering it between runs.
- Watch progress, resume or "continue watching".
- Choosing audio or subtitle tracks: the file's default tracks are used.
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
| FR-2 | Library | Scan the folder and its subfolders for video files with the extensions MKV, MP4, M4V, AVI, MOV, WebM, TS, M2TS and WMV, matched case-insensitively. |
| FR-3 | Library | Scan on a background thread; the window opens before the scan finishes. |
| FR-4 | Library | Show the files as a list sorted by path, each with its file name, its folder relative to the media folder, and its size. |
| FR-5 | Browse | Exactly one row has focus, and moving the focus scrolls it into view. |
| FR-6 | Browse | Move the focus one row, or one page, with the controls in `rules/ui.md`, RULE-002. The left stick auto-repeats as in `rules/ui.md`, RULE-102. |
| FR-7 | Browse | Start playback of the focused file, or of a tapped file. |
| FR-8 | Playback | Play fullscreen at the screen's native resolution, with hardware decoding where the device supports it. |
| FR-9 | Playback | Pause and resume; seek 10 s back or forward; seek 60 s back or forward. |
| FR-10 | Playback | Use the audio and subtitle tracks the file marks as default. |
| FR-11 | Playback | The on-screen Back button shows only while playback is paused. |
| FR-12 | Playback | Back stops playback and returns to the list, with the played file still focused. |
| FR-13 | Playback | When a file ends, playback stops and the list returns with the next file focused. After the last file, the focus stays on it. |
| FR-14 | Info panel | The info panel is hidden when playback starts, and Y or a tap on the video toggles it. |
| FR-15 | Info panel | The panel shows the title, hardware decoding status, video format, frame rate, dropped frames, CPU use, display type and last input. |
| FR-16 | Input | Map every control in `rules/ui.md`, RULE-002 to an action, including Snapshot (writes a report line on demand) and Quit. |
| FR-17 | Input | Detect gamepads at launch and when they are connected or removed while running. |
| FR-18 | Gamescope | Inside Gamescope, connect as a Wayland app and size the window to the screen (`rules/platform.md`, RULE-004 and RULE-005). |
| FR-19 | Diagnostics | Write the session report and player log described in `rules/diagnostics.md`. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| No folder argument | Exit before opening a window, printing the usage line to stderr. |
| Folder does not exist or cannot be read | Exit before opening a window, printing the path and the reason to stderr. |
| Folder holds no video files | Show the empty list with a message saying no videos were found in the folder. |
| Unreadable subfolder during the scan | Skip it, record it in the report and keep scanning. |
| File fails to play | Return to the list, show a short error message and record it in the report. |
| No gamepad connected | Run normally with touch and keyboard. |

## Non-functional requirements

Each target is met on a real device and checked from the session report
(`rules/platform.md`, Quality Gates), never from the test suite.

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Smooth playback | 0 dropped, mistimed or delayed frames on 1080p HEVC at 59.94 fps |
| NFR-2 | Efficiency | Zero-copy hardware decoding (`hwdec=vaapi`), under 20% of one CPU core during playback |
| NFR-3 | Input responsiveness | Input handled at least 100 times a second during playback |
| NFR-4 | Render cost | Under 2 ms per video frame on the UI thread |
| NFR-5 | Display | Fullscreen at native resolution and sharp, on the desktop and in Gamescope |
| NFR-6 | Startup | The list is usable within about 1 second of launch |
| NFR-7 | Reliability | Video shows on every launch |

## Target environments

| Environment | Session |
| --- | --- |
| Lenovo Legion Go 2 (primary) | Bazzite, Steam Gaming Mode (Gamescope), AMD GPU |
| Development machine | NixOS, Hyprland (Wayland), Intel GPU, on the desktop and in nested Gamescope |

## Acceptance criteria

**Automated** (`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`)

- Every action has a test through `App::handle` covering its effect in the list and during playback.
- Library scanning is tested against fixture folders: nested folders, mixed-case extensions, non-video files, an empty folder.
- Info panel and Back button visibility are tested through `App::handle`.
- The report's line format and the CPU meter's 0.5 s window are tested.
- Each case in Errors and edge cases that lives in the testable core has a test.

**On a device** (verified by the owner from the session report)

- Every NFR target above is met, on the desktop and inside Gamescope.
- The user flow works end to end with a gamepad, with touch and with a keyboard.
