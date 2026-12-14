---
id: "008"
title: "Gamepad Discovery"
status: draft
created: 2026-12-13
amends: ["001"]
---

# 008: Gamepad Discovery

Dec 13, 2026 · @Marco Vermeulen

## Summary

Shuriken picks up a gamepad that is connected, removed or reconnected while it runs, wherever it
runs: on the host, in a Flatpak, or in a container such as the distrobox of `docs/legion-go-2.md`.
It finds gamepads by watching the input device folder itself instead of waiting for udev to
announce them, and it takes input only from devices that really are gamepads, so a touchscreen or
touchpad never steers the focus. The session report says how gamepads are found and which devices
were not gamepads.

On the Legion Go 2 in Steam Gaming Mode, a Bluetooth or USB pad that powered down and came back
was shown by Steam but ignored by Shuriken until a restart. This spec fixes that without any
setting in the launch script.

This amends FR-17 of `specs/001-steel-thread.md`: gamepads are still detected at launch and when
connected or removed while running, now in every environment of FR-1 below, and only devices that
pass the gamepad test of FR-4 give input; the report still lists and counts every device gilrs
opens (FR-6, FR-7).

## Scope

**In scope**

- How Shuriken finds gamepads at launch and while running (FR-1 to FR-3).
- Telling gamepads apart from other input devices that look like them (FR-4 and FR-5).
- The report lines that record both (FR-6 and FR-7).
- A switch that brings back udev discovery for comparison (FR-2).

**Out of scope**

- A Flatpak, Snap or AppImage package, and any manifest permission they need (see Decisions,
  Environments).
- A change to gilrs. Asking gilrs to detect Podman and toolbox containers itself is a separate,
  upstream matter (see Decisions).
- Touch input, which still comes through the window and is unchanged.
- Remapping buttons, rumble, battery level, or choosing between several connected pads other than
  by the existing rule: the last one connected or used is the active one.
- Containers that are given single device files instead of the whole input folder (for example
  Docker's `--device /dev/input/event5`): a device plugged in later never appears inside them.

## Terms

- **Input folder:** `/dev/input`, where the kernel creates a device file for each input device.
- **Discovery:** how Shuriken learns which input devices exist and when one appears or goes away:
  `dev-input` by watching the input folder, `udev` by udev's notifications.
- **Gamepad test:** the check of FR-4 that decides whether a device is a gamepad.
- **Steam's ignore list:** the vendor and product ids in `SDL_GAMECONTROLLER_IGNORE_DEVICES`, which
  Steam sets for the physical pads it reads through Steam Input. Shuriken already takes no input
  from a pad on that list.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Discovery | Shuriken finds gamepads with `dev-input` discovery: it watches the input folder for device files that appear, go away or become readable and writable for the user, and does not depend on udev's notifications. This holds on the host and in a rootless distrobox container, wherever the input folder Shuriken sees is the host's live one. A Flatpak given the input devices and an AppImage are expected to behave the same, but this spec does not verify them (Decisions, Environments). |
| FR-2 | Off switch | When `SHURIKEN_GAMEPAD_UDEV` is set to a non-empty value (an empty value counts as unset, as for `SHURIKEN_X11`), Shuriken leaves discovery to gilrs's default, `udev`, so the two can be compared (`rules/platform.md`, RULE-103). Gilrs still uses `dev-input` inside a Flatpak, and whenever the environment already asks it to (`GILRS_DISABLE_UDEV`). Shuriken never removes that request. |
| FR-3 | Hotplug | A gamepad connected while Shuriken runs gives a `connected` line and becomes the active gamepad, as before. One that goes away gives a `removed` line. This includes Steam replacing its virtual pad: when a physical pad drops out and comes back, Steam removes its `Steam Virtual Gamepad` when the pad drops out and creates a new one when it comes back, and Shuriken gives `removed` and then `connected` for it and takes input from the new one. Several devices appearing at once, such as a pad and the virtual pad Steam makes for it, each give their own `connected` line. |
| FR-4 | Gamepad test | A device is a gamepad only when gilrs maps one of its buttons to `South`, from an SDL mapping or from the driver's `BTN_SOUTH`. A device without one is of kind `other`: touchscreens, touchpads, and any other device that only has a button and two axes. The test also applies to a device on Steam's ignore list. |
| FR-5 | Other devices | A device of kind `other` gives no action, never becomes the active gamepad, and its axes never move the focus or seek. The `gamepad` key of playback lines therefore never names it. It is still recorded in the report (FR-7). |
| FR-6 | Report: discovery | The `gamepads` line at startup gains `discovery=dev-input` or `discovery=udev`, the discovery gilrs uses: `dev-input` when `/.flatpak-info` exists or `GILRS_DISABLE_UDEV` is in the environment with any value, an empty one included, after Shuriken's own switch; `udev` otherwise. Its `count` still counts every device listed on the `gamepad` lines below it, of either kind. |
| FR-7 | Report: kind | Every `gamepad` line (`present`, `connected` and `removed`) gains `kind=gamepad` or `kind=other`, by FR-4. A `removed` line for a device that was never recorded says `kind=unknown`, as its name says `unknown`. The existing keys stay as they are (`rules/diagnostics.md`, RULE-002). |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| A device file appears before the user may open it (the permission arrives a moment later) | The device is picked up once the user may read and write it, with one `connected` line. |
| A pad goes idle without dropping its Bluetooth link | Nothing changes: no `removed` or `connected` line, and the pad keeps working. |
| A pad is removed and comes back as a new device file | `removed`, then `connected`; the new device is the active gamepad. |
| A touchscreen or touchpad is touched while a gamepad is active | The focus does not move. The active gamepad stays active. |
| The only devices found are of kind `other` | Shuriken runs as with no gamepad connected (`specs/001-steel-thread.md`, Errors and edge cases); `gamepad=none` on playback lines. |
| A device is on Steam's ignore list | No input from it, as before. Under Steam, Steam's overlay usually hides it from Shuriken entirely, so it has no line at all (see Decisions). |
| The input folder cannot be watched (no such folder, or the system's watch limit is reached) | The error goes to stderr and the report, as for any gamepad setup error, and Shuriken runs without gamepads. |
| `SHURIKEN_GAMEPAD_UDEV` is set inside a rootless container | `discovery=udev`; gamepads present at launch work and one connected later is not seen. This is the old behaviour, kept for comparison. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Hotplug latency | The `connected` line's time is the same second as, or the second after, the `input:` line that names the same device in `journalctl -k -o short-precise --utc`. |
| NFR-2 | Input responsiveness | `specs/001-steel-thread.md` NFR-3 still holds: `ui_ticks/s` of at least 100 with discovery watching the input folder. |

## Changes to other documents

Made in the same change as the implementation, so the documents never disagree with the code on
`main`:

- **`rules/platform.md`:**
  - Add a Must Have rule: make gilrs find gamepads by watching `/dev/input` (`GILRS_DISABLE_UDEV`)
    unless `SHURIKEN_GAMEPAD_UDEV` is set, as one of the first statements of `main`, before any
    thread exists, with RULE-004. *Why:* in a rootless container, udev's notifications never
    arrive, so a pad that is reconnected or replaced is never seen.
  - Add a Must Have rule: take input only from devices with an A button. *Why:* watching
    `/dev/input` counts every device with a button and two axes as a gamepad. A touchscreen then
    acts as a left stick held where the finger last was, and the focus drifts.
  - In RULE-004, make the "first statement of `main`" wording cover both environment changes.
- **`rules/architecture.md`:** RULE-006: `platform` may call `env::set_var` for the Gamescope
  Wayland switch and the gamepad discovery switch, each first in `main`, before any thread exists.
  RULE-001: `platform`'s concern becomes 'Gamescope detection, display connection, window sizing,
  and the environment gilrs reads when it starts'.
- **`rules/diagnostics.md`:** RULE-003's "connected gamepads" becomes "connected gamepads, with the
  discovery in use and each device's kind (`specs/008-gamepad-discovery.md`, FR-6 and FR-7)".
- **`docs/legion-go-2.md`:**
  - Section 6 adds a check: `gamepads:` says `discovery=dev-input`, the virtual pads say
    `kind=gamepad`, and the touchscreen, `GXTP6933:00 27C6:0133`, says `kind=other`.
  - Explain that the report lists Steam's virtual pads and, while Steam's overlay is on, not the
    physical pad, because the overlay hides the pads on Steam's ignore list from the game; with the
    overlay off, the physical pad is listed with `ignored=yes`.
  - Explain how to test a reconnect without waiting for the pad to time out:
    `bluetoothctl disconnect <address>` from SSH, then the pad's Home button.
  - The `systemd-devel` row's reason becomes "libudev, which gilrs links against".

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- FR-2 has tests for the discovery decision from the environment: nothing set gives `dev-input`;
  `SHURIKEN_GAMEPAD_UDEV` alone gives `udev`; with `GILRS_DISABLE_UDEV` also set, or with
  `/.flatpak-info` present, it gives `dev-input`; `GILRS_DISABLE_UDEV` already set is left alone
  either way.
- FR-4 has tests without a real device (`rules/testing.md`, RULE-001): a device whose mapping
  has `South` is a gamepad; a device whose mapping has a left stick and no `South`, as a
  touchscreen's or touchpad's has, is `other`.
- FR-3 and FR-5 have tests through the roster of gamepads: a device of kind `other` never becomes
  active and gives no action, and its axes give no stick move. Removing the active virtual pad
  and connecting a new one with the same name makes the new one active.
- FR-6 and FR-7 have tests for every line: `present`, `connected` and `removed` with each kind, a
  `removed` line for a device never recorded, and the `gamepads` line with each discovery.
- Every row of Errors and edge cases that does not need a device has a test.

**On a device** (verified by the owner from the session report, `rules/platform.md`, Quality
Gates)

- Legion Go 2, Steam Gaming Mode, launched by the `docs/legion-go-2.md` recipe with no gamepad
  setting in the launch script (on the development Go, remove `GILRS_DISABLE_UDEV=1` and the extra
  `SDL_GAMECONTROLLER_IGNORE_DEVICES` entry added while finding this bug):
  - The startup lines say `discovery=dev-input`. The virtual pads say `kind=gamepad` and the
    touchscreen says `kind=other`.
  - With a video playing, `bluetoothctl disconnect` the pad. The report gains `removed`. Press Home
    on the pad: the report gains `connected`, the pad's buttons work, and the next playback line
    says `last_input=gamepad:…`.
  - The same with a USB pad unplugged and plugged back in.
  - Tap and swipe in the browse screen and during playback: the focus moves only as touch moves
    it, and never drifts after the finger lifts.
  - NFR-1 and NFR-2 from the same session.
- The same launch with `SHURIKEN_GAMEPAD_UDEV=1` in the script says `discovery=udev`, and a
  reconnected pad is not seen. This proves the switch, and that the bug was the discovery.
- A desktop PC or laptop, outside any container: a pad plugged in and removed mid-episode gives
  `connected` and `removed`, and, with the user in the `input` group so that Shuriken may open
  them, its touchscreen and touchpad, if it has them, say `kind=other`; without that access they
  have no line.
- On the desktop PC or laptop, with Steam running and Shuriken started outside Steam, plugging in a
  pad Steam reads gives a `connected` line for the pad and one for its `Steam Virtual Gamepad`,
  each within NFR-1.

## Decisions

- **The cause, as found on the Legion Go 2 (Bazzite, Shuriken in a rootless distrobox).**
  - A session started at 19:19 never logged the Steam virtual pad that appeared at 20:44, or the
    one that went away.
  - Gilrs, inside the box, saw the pads present at launch and then nothing.
  - A one-key test device created from inside the box showed up in `udevadm monitor --udev` on
    the host, and not at all in the same monitor inside the box. udev's notifications do not
    reach the container's user namespace; most likely libudev drops them because their sender,
    the host's root, is not root inside the namespace.
  - With gilrs watching `/dev/input` instead (`GILRS_DISABLE_UDEV=1` in the launch script), a fake
    pad's connects, presses and removals came through twice, with the new virtual pad Steam made
    for it each time. In Gaming Mode, `bluetoothctl disconnect` and the Home button then gave
    `removed` and `connected`, and the pad worked.
- **Always `dev-input`, not only inside containers.** One discovery everywhere is the one we
  tested, on the Go in the box and on a laptop outside any container. Detecting a container means
  guessing from marker files (`/run/.containerenv`, `/run/.toolboxenv`) that not every runtime
  writes. Gilrs already makes the same choice inside a Flatpak. A device whose permission arrives
  after its file is still picked up, because gilrs looks at a device file again when its
  attributes change.
- **Set the variable, not fork gilrs.** Gilrs offers the choice only through
  `GILRS_DISABLE_UDEV`, read when it starts. Setting it first in `main` follows the existing
  Wayland switch (`rules/platform.md`, RULE-004) and needs no fork to maintain.
- **The A button is the gamepad test, not a list of device ids.**
  - Watching `/dev/input` counts any device with a button and two axes as a gamepad. On the Go
    that included the touchscreen (`GXTP6933:00 27C6:0133`, whose only key is the touch button).
    On the laptop it included both the touchscreen (`ELAN901C`) and the touchpad (`ELAN06D4`).
    All of them report a left stick axis and no A button. The fake Xbox pad and Steam's virtual
    pads have one.
  - A touched screen became the active gamepad, its finger position read as the left stick, and
    the focus moved by itself and kept moving after the finger lifted.
  - Gilrs's own `mapping_source()` cannot tell them apart, since it reports `Driver` for every
    device without an SDL mapping.
  - Adding the touchscreen's id to Steam's ignore list worked on the Go, but it needs an id for
    every model and does nothing outside Steam.
- **Steam's overlay hides the pads on its ignore list.** Steam preloads `gameoverlayrenderer.so`
  into the games it starts, Shuriken included, and that library stops the process from seeing the
  devices on `SDL_GAMECONTROLLER_IGNORE_DEVICES`. That is why the report on the Go never lists the
  physical Pro Controller, only `Steam Virtual Gamepad`s, and why adding the touchscreen's id hid
  it completely instead of marking it `ignored=yes`. Shuriken's own check of the list stays, for
  launches without the overlay.
- **What Steam does when a pad comes back.** It removes the `Steam Virtual Gamepad` it made for the
  pad when the pad drops out, and creates a new one under the same name when the pad comes back, so the old device never comes back. A pad that
  only idles, with its Bluetooth link up, changes nothing.
- **Environments.**

  | Environment | `dev-input` discovery | Evidence |
  | --- | --- | --- |
  | Host, no container | Works | Tested on a laptop with a fake pad |
  | Rootless Podman: distrobox | Works; `udev` does not | Tested on the Legion Go 2 |
  | Rootless Podman: toolbox | Expected to work, as distrobox | Not tested |
  | Flatpak | Expected to work. Gilrs already uses it there. The sandbox must be given the input devices (`--device=input`, or `--device=all` on older Flatpak) | Not tested |
  | AppImage | Expected to work: it runs on the host, not in a container | Not tested |
  | Snap | Unknown: its confinement decides which device files may be opened | Not tested |
  | Containers given single device files | Hotplug cannot work | Out of scope |

- **Upstream.** Gilrs could detect Podman and toolbox containers as it detects Flatpak. If it
  does, Shuriken's own switch becomes redundant, and inside such containers
  `SHURIKEN_GAMEPAD_UDEV` can no longer bring back `udev`, as already in a Flatpak (FR-2); the
  `discovery` key must then follow gilrs's new test.
- **A gilrs detail to watch.** Reading gilrs-core 0.6.8 suggests it hands out one hotplug event
  each time it wakes. A burst could then leave an event waiting until the next device comes or
  goes. It did not happen in any test, including a pad and its virtual pad arriving together. If a
  `connected` line ever comes late on a device, look here first.
