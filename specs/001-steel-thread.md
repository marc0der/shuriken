# Shuriken PRD

Dec 6, 2026 · @Marco Vermeulen

## Summary

Shuriken is an opinionated, gamepad- and touch-first media library for Linux handhelds and TV PCs. It plays a local folder of series and films in Steam Gaming Mode, with no server and no setup. It is built for anime first and works for any series.

A proof of concept (POC) built on 6 December 2026 proved the core stack on real hardware: hardware-decoded 1080p HEVC at 59.94 fps with zero dropped frames, about 12% of one CPU core, instant gamepad response, and a sharp fullscreen UI inside Gamescope.

The POC is the current state of Shuriken. It is tested on a NixOS development machine, on the desktop and inside Gamescope, but not yet on the Legion Go 2.

## Problem and context

No Linux media player today plays a local library on a handheld with a gamepad, under Steam Gaming Mode, in a modern streaming-service style, without a server.

**Current setup and its pain points**

- Jellyfin on a Lenovo Legion Go 2 running Bazzite, media on a local SSD.
- The Jellyfin client's UI is poor with a gamepad and with touch.
- Jellyfin needs a server running on the same handheld just to play files that sit on its own SSD.
- Kodi was tried before and rejected: too many options, add-ons, hacks and tricks. It is not opinionated and does not work well out of the box.

**What the market offers (checked December 2026)**

| Option | Why it does not fit |
| --- | --- |
| Jellyfin Media Player, Plex HTPC | Need a media server |
| Kodi (even with a modern skin such as Arctic Fuse 3) | Highly configurable instead of opinionated; weak touch support since its touch skin was dropped in v21 |
| Deck Video Player (mpv-based, built for Game Mode) | Folder browser only: no posters, no metadata; self-described beta |
| Desktop players (VLC, Haruna, Celluloid and others) | Built for mouse and keyboard, not a 10-foot library |

The gap is a player that combines a console-grade library experience with local files and zero setup.

## Goals and non-goals

**Goals**

- Play a local media library from a handheld or TV PC, fully controlled by gamepad, touch or keyboard.
- Run natively in Steam Gaming Mode (Gamescope) as a non-Steam game, fullscreen and sharp.
- Work out of the box: point it at a folder and watch. No server, no add-ons, no tuning.
- Smooth, efficient playback: hardware decoding, no dropped frames, low battery drain.
- Anime first: Japanese audio and English subtitles, as flagged in the files.

**Non-goals**

- Streaming from or serving to other devices (no server, no network shares in scope).
- Plugins, add-ons, skins or deep configuration.
- Music, photos, live TV or online streaming services.
- Mouse-first desktop media player use.
- Public release for now: Shuriken is for personal use until decided otherwise. The source is MIT-licensed so it can go public later.

## Users, devices and environment

The user is one person watching their own collection, mostly anime, from a couch or in bed, with a controller or the handheld's own controls.

| Device | Role | OS and session | Status |
| --- | --- | --- | --- |
| Lenovo Legion Go 2 | Primary target | Bazzite, Steam Gaming Mode (Gamescope), AMD GPU | Not yet tested |
| Other handhelds (Steam Deck, ROG Ally and similar) | Supported targets | SteamOS or Bazzite, Gaming Mode | Not yet tested |
| Desktop or TV PC with a controller | Supported target | Any Linux desktop, or Gamescope | Tested on NixOS (development machine) |
| Development machine "xenomorph" | Build and test | NixOS, Hyprland (Wayland), Intel GPU | POC fully tested here |

**Media**

- Files on a local SSD, organised as one folder per series (for example `Gantz/srt/remux/Gantz - S02E22.mkv`).
- Typical file: Matroska (MKV), 1080p HEVC at 59.94 fps, Japanese and English audio, English subtitles, default tracks flagged in the file.

**Inputs**

- Gamepad: the handheld's built-in controls, or an external controller (tested with an Xbox Series Controller).
- Touchscreen: the handheld's screen.
- Keyboard: for desktop use and testing.

## Product principles

Shuriken makes the decisions so the user does not have to.

1. **Opinionated over configurable.** One layout, sensible defaults, almost nothing to configure.
2. **Works out of the box.** Launch, point at a folder, watch. No server, no account, no add-ons.
3. **Controller first, touch equal.** Every action reachable by gamepad; touch works everywhere it makes sense; keyboard for desktop use.
4. **Console-grade feel.** Instant input response, no stutter, sharp at the screen's native resolution.
5. **Efficient by default.** Hardware decoding and low CPU use, because a handheld runs on battery.
6. **Anime first, not anime only.** Defaults suit anime (Japanese audio, English subtitles); everything works for any series or film.
7. **Measured, not assumed.** Performance claims are backed by the built-in diagnostic report.

## Functional requirements

Everything below works today, as proven in the POC. Two small UI changes made after testing are marked *changed*.

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Library | Scan one media folder (given at launch) and its subfolders for video files (MKV, MP4, M4V, AVI, MOV, WebM, TS, M2TS, WMV). |
| FR-2 | Library | Show the files as a list sorted by path, each with its name, folder and size. |
| FR-3 | Browse | Move through the list with d-pad, left stick (with auto-repeat), arrow keys or touch scrolling. LB / RB jump a page. The selected row always stays in view. |
| FR-4 | Browse | Start playback with A, Enter, or a tap on a file. |
| FR-5 | Playback | Play fullscreen, at the screen's native resolution, with hardware decoding when the device supports it. |
| FR-6 | Playback | Pause and resume with A, Space or a double tap. Seek 10 s with left / right, 60 s with up / down. |
| FR-7 | Playback | Return to the list with B, Esc or the on-screen Back button. Quit with Start or q. |
| FR-8 | Playback | *Changed:* the on-screen Back button shows only while paused. |
| FR-9 | Tracks | Use the audio and subtitle tracks the file marks as default. |
| FR-10 | Info panel | *Changed:* the info panel is hidden by default; Y or a tap on the video toggles it. It shows the title, hardware decoding status, video format, frame rate, dropped frames, CPU use, display type and last input. |
| FR-11 | Input | Detect gamepads at launch and when plugged in or removed during use. |
| FR-12 | Gamescope | Inside Gamescope, connect as a Wayland app and size the window to the screen automatically (see Key learnings). |
| FR-13 | Diagnostics | Write a plain-text report and a player log for every session: environment, display type, screen size, gamepads, and every 15 s during playback the decoding mode, dropped frames, CPU use and UI responsiveness. |

## Non-functional requirements

Each target below was met by the POC on the development machine; the Legion Go 2 must meet the same targets.

| ID | Quality | Target | POC result (Intel, inside Gamescope) |
| --- | --- | --- | --- |
| NFR-1 | Smooth playback | 0 dropped, mistimed or delayed frames on 1080p HEVC at 59.94 fps | 0 / 0 / 0 |
| NFR-2 | Efficiency | Zero-copy hardware decoding (frames stay on the GPU); under 20% of one CPU core during playback | `vaapi` zero-copy; 11–13% |
| NFR-3 | Input responsiveness | Gamepad and touch handled at least 100 times a second during playback | 120–124 times a second |
| NFR-4 | Render cost | Under 2 ms per video frame on the UI thread | 0.36–0.46 ms |
| NFR-5 | Display | Fullscreen at native resolution, sharp, in Gamescope and on the desktop | 1920×1200, sharp |
| NFR-6 | Startup | Usable list within about 1 second of launch | List shown about 1 s after launch |
| NFR-7 | Reliability | Video shows on every launch | Never black across all on-device runs |
| NFR-8 | Packaging | Installs on Bazzite / SteamOS without changing the read-only system; launches as a non-Steam game | Not yet built |
| NFR-9 | Licence | Shuriken's own code MIT; bundled GPL components (mpv, FFmpeg) honoured | MIT licence in repo |

## Proof of concept

The POC answered one question: can a small custom app deliver smooth, hardware-decoded, gamepad-driven playback inside Gamescope? Yes, after three fixes found during testing.

**What was built**

- A throwaway file-list UI, a fullscreen player and a toggleable info panel.
- Input from gamepad, touch and keyboard, all routed to the same actions.
- A diagnostic report written every session, so every result below is measured, not eyeballed.
- Code in `~/src/oss/shuriken`, built from a Nix development shell on the NixOS machine.

**Test runs** (1080p HEVC anime episodes at 59.94 fps, Intel GPU)

| Run | Where | Decoding | CPU (one core) | Dropped frames | Outcome |
| --- | --- | --- | --- | --- | --- |
| A | Desktop window (Hyprland, Wayland) | Zero-copy (`vaapi`) | 11–15% | 0 | Pass; touch and keyboard tested |
| B1 | Gamescope, app on X11 (default) | Copy-back (`vaapi-copy`) | 32–37% | 0 | Plays, but twice the CPU |
| B2 | Gamescope, app forced to Wayland | Zero-copy (`vaapi`) | about 14% | 0 | Efficient, but window stuck at 1280×800 and blurry |
| B3 | Gamescope, automatic Wayland + screen fit | Zero-copy (`vaapi`) | 11–13% | 0 | Pass: sharp at 1920×1200, gamepad instant |

All runs picked the file's default tracks correctly (Japanese audio, English subtitles). No run showed black video on real hardware.

## Key learnings and workarounds

Three problems would each have made Shuriken feel broken on a handheld; all three are solved in the POC and must stay solved.

| # | Symptom | Cause | Fix in the POC |
| --- | --- | --- | --- |
| 1 | Gamepad checked only about 24 times a second during playback | By default the video player pauses inside each frame draw to pace the video, blocking the UI for about 32 ms of every 41 ms frame | Run the player in "advanced control" mode and never let it wait while drawing. Result: 120+ input checks a second, 0.4 ms per frame |
| 2 | Inside Gamescope, CPU use more than doubled (32–37% vs 14%) | Gamescope runs a Wayland server but does not advertise it, so apps fall back to X11. On X11 the UI toolkit (Slint) picks an older OpenGL interface (GLX); zero-copy hardware decoding needs the newer one (EGL), so decoding fell back to copying every frame through main memory | When Gamescope is detected, connect to its Wayland server automatically. Kodi's developer wiki uses the same trick. `SHURIKEN_X11=1` restores the old path for comparison |
| 3 | After fix 2, the UI was oversized and blurry | Gamescope's Wayland server ignores an app's fullscreen request, so the window stayed at its default 1280×800 and was upscaled to the 1920×1200 screen | Read the screen size at startup and size the window to it |

**Further learnings**

- **Hardware decoding needs the display connection.** The player must be handed the app's native display; without it, it cannot use zero-copy decoding.
- **Default tracks come from the files.** Correct Japanese audio and English subtitles came from flags set in the remuxed files, not from Shuriken. Files without flags are not handled yet.
- **A software-only test machine is misleading.** In the GPU-less cloud workspace, about half of all runs showed black video even though frames were drawn. Lost redraws, window resizing, graphics state and graphics errors were all ruled out; the cause was never found. It never happened on real hardware, so it is treated as a quirk of software rendering, not a product bug.
- **Test on real hardware early.** Hardware decoding, Gamescope behaviour and the black-video question could only be settled on the device.
- **Built-in diagnostics paid for themselves.** Each problem above was found and confirmed from the session report, not by eye. Keep the report in every build.

## Development and test setup

Development happens on the NixOS machine; the Legion Go 2 is the target device.

**Development machine (NixOS)**

- Source lives in `~/src/oss/shuriken`.
- A Nix development shell (`shell.nix`) provides the video player library, the display libraries, Gamescope and the `vainfo` decoder check. Rust comes from rustup and must be 1.96 or newer (set by the UI toolkit's dependencies).
- On NixOS, apps built in the shell find the system graphics drivers by themselves. On any other Linux with Nix, a wrapper (nixGL) would be needed, and that would muddy hardware-decoding tests.
- `shell.nix` must be created by hand: the remote file tool refuses to write it, because Nix runs it as code.

**Test procedure**

1. Check the hardware decoder: `nix-shell --run vainfo` should list the GPU driver and H.264 / HEVC profiles.
2. Build a release build inside `nix-shell`.
3. Desktop test: run the app in a window, play an episode for about 30 s, try every input.
4. Gamescope test: run the app inside a nested Gamescope at the screen's resolution, with a gamepad plugged in before launch, and repeat.
5. Point each run's reports at its own folder (`XDG_DATA_HOME=$PWD/reports/<test>`), so the report and player log land in the project and can be compared.

**Target device (Legion Go 2, Bazzite)**

- Not yet tested on the device.
- Bazzite's system is read-only and has no Nix, so the NixOS setup above does not carry over.
- Steam Gaming Mode runs Gamescope, which the app's Gamescope handling is built for.

## Decisions and alternatives

Every decision below was made on 6 December 2026; the POC has validated the technical ones.

| Decision | Choice | Alternatives considered | Reason |
| --- | --- | --- | --- |
| Build or adopt | Build Shuriken | Kodi + Arctic Fuse 3; Jellyfin; Deck Video Player | None is opinionated, server-free and library-style at once (see Problem and context) |
| Playback engine | mpv, embedded as a library | Writing a player | mpv already handles decoding, subtitles, track flags and hardware decoding |
| Language | Rust | C++ with Qt/QML (first proposal; work started, then dropped) | Owner's preference; memory safety |
| UI toolkit | Slint | Qt/QML via Rust bindings | Native Rust, declarative, touch and animation support; less proven with mpv than Qt, a risk the POC retired |
| Gamepad input | Read controllers directly (gilrs) | Rely on Steam Input keyboard mappings | Works without per-game Steam layouts and outside Steam |
| Dev environment | Nix shell on NixOS | Flatpak from day one; Fedora distrobox | Fastest edit-build-test loop; NixOS reaches GPU drivers without wrappers |
| Licence | MIT for Shuriken's own code | GPL-3.0 | Owner's choice. Bundled mpv and FFmpeg are GPL, so a shipped Flatpak as a whole follows GPL terms; Slint is used under its open-source terms with Shuriken's own files staying MIT |
| Distribution | Personal use for now | Flathub; GitHub releases | Decide on a public release later |

## Risks and open questions

The biggest risk is that the POC has not yet run on the primary target device.

**Risks**

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Legion Go 2 (AMD GPU, Bazzite, Steam's own Gamescope session) behaves differently from the Intel NixOS machine | Any of the three fixed problems could reappear in a new form | Test in real Gaming Mode, using the same diagnostic report |
| Steam Gaming Mode launches apps differently from a nested Gamescope | Automatic Wayland switch or screen fit may not trigger | Report logs Gamescope detection, display type and screen size |
| Frames may show slightly early or late now that the player never waits while drawing | Visible judder | Report tracks mistimed and delayed frames; 0 so far. If they rise, schedule each frame by its target time |
| Black-video quirk seen only in the software-rendering environment | Could be a real bug that hardware hides | Watch the report's frame counts on every device; reopen if it ever appears |
| Touch inside Gamescope untested | Taps could be ignored or misplaced in Gaming Mode | Include touch in the Legion Go 2 test |
