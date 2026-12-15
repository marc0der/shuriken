---
id: "008"
title: "Gamepad Discovery"
status: implemented
created: 2026-12-13
amends: ["001"]
---

# 008: Gamepad Discovery

Dec 13, 2026 · @Marco Vermeulen

## Summary

Shuriken takes input only from devices that really are gamepads, so a touchscreen or touchpad
never steers the focus, and the session report says how gamepads are found and which devices were
not gamepads.

How gamepads are found stays with gilrs. On the host, and from an AppImage, gilrs listens to udev.
Inside a Flatpak, where udev's notifications do not reach, gilrs watches `/dev/input` itself, and
that also offers it touchscreens and touchpads; the gamepad test of FR-3 is what keeps them out.
The development setup of `docs/legion-go-2.md`, a rootless distrobox, has the Flatpak's problem
without its fix: there, a pad that powered down and came back was shown by Steam but ignored by
Shuriken until a restart. Its launch script asks gilrs to watch `/dev/input`, as a Flatpak does.

This amends FR-17 of `specs/001-steel-thread.md`: gamepads are still detected at launch and when
connected or removed while running, and only devices that pass the gamepad test of FR-3 give
input; the report still lists and counts every device gilrs opens (FR-5, FR-6).

## Scope

**In scope**

- What Shuriken does when gilrs reports a device: the gamepad test, and ignoring other devices
  (FR-3 and FR-4).
- Hotplug as gilrs reports it, including Steam replacing its virtual pad (FR-2).
- The report lines that record how gamepads are found and each device's kind (FR-5 and FR-6).
- The development launch script's discovery setting (Changes to other documents).

**Out of scope**

- Choosing the discovery inside Shuriken. Shuriken never sets or clears gilrs's setting (see
  Decisions, 'Leave discovery to gilrs').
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
- **Discovery:** how gilrs learns which input devices exist and when one appears or goes away:
  `udev` by udev's notifications, which only offer devices udev classes as joysticks, or
  `dev-input` by watching the input folder, which offers every device with a button and two axes.
- **Gamepad test:** the check of FR-3 that decides whether a device is a gamepad.
- **Steam's ignore list:** the vendor and product ids in `SDL_GAMECONTROLLER_IGNORE_DEVICES`, which
  Steam sets for the physical pads it reads through Steam Input. Shuriken already takes no input
  from a pad on that list.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Discovery | Shuriken leaves the discovery to gilrs: `dev-input` when `/.flatpak-info` exists or `GILRS_DISABLE_UDEV` is in the environment with any value, an empty one included; `udev` otherwise. Shuriken never sets, changes or removes `GILRS_DISABLE_UDEV`. |
| FR-2 | Hotplug | A gamepad connected while Shuriken runs gives a `connected` line and becomes the active gamepad, as before. One that goes away gives a `removed` line. This includes Steam replacing its virtual pad: Steam removes its `Steam Virtual Gamepad` when the physical pad drops out and creates a new one when it comes back, and Shuriken gives `removed` and then `connected` for it and takes input from the new one. Several devices appearing at once, such as a pad and the virtual pad Steam makes for it, each give their own `connected` line. With `dev-input` discovery, a device is picked up when its file appears, or once the user may read and write it. |
| FR-3 | Gamepad test | A device is a gamepad only when gilrs maps one of its buttons to `South`, from an SDL mapping or from the driver's `BTN_SOUTH`. A device without one is of kind `other`: touchscreens, touchpads, and any other device that only has a button and two axes. The test applies with either discovery, and also to a device on Steam's ignore list. |
| FR-4 | Other devices | A device of kind `other` gives no action, never becomes the active gamepad, and its axes never move the focus or seek. The `gamepad` key of playback lines therefore never names it. It is still recorded in the report (FR-6). |
| FR-5 | Report: discovery | The `gamepads` line at startup gains `discovery=dev-input` or `discovery=udev`, the discovery gilrs uses, by FR-1's test. Its `count` still counts every device listed on the `gamepad` lines below it, of either kind. |
| FR-6 | Report: kind | Every `gamepad` line (`present`, `connected` and `removed`) gains `kind=gamepad` or `kind=other`, by FR-3. A `removed` line for a device that was never recorded says `kind=unknown`, as its name says `unknown`. The existing keys stay as they are (`rules/diagnostics.md`, RULE-002). |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| With `dev-input` discovery, a device file appears before the user may open it (the permission arrives a moment later) | The device is picked up once the user may read and write it, with one `connected` line. |
| A pad goes idle without dropping its Bluetooth link | Nothing changes: no `removed` or `connected` line, and the pad keeps working. |
| A pad is removed and comes back as a new device file | `removed`, then `connected`; the new device is the active gamepad. |
| A touchscreen or touchpad is touched while a gamepad is active | The focus does not move. The active gamepad stays active. |
| The only devices found are of kind `other` | Shuriken runs as with no gamepad connected (`specs/001-steel-thread.md`, Errors and edge cases); `gamepad=none` on playback lines. |
| A device is on Steam's ignore list | No input from it, as before. While Steam's overlay is on, it hides the device from Shuriken entirely, so it has no line at all (see Decisions). |
| `GILRS_DISABLE_UDEV` holds a value that is not valid Unicode | Gilrs reads it as not set, so the discovery is `udev` unless `/.flatpak-info` exists, and the report says so (see Decisions). |
| `udev` discovery inside a rootless container (the distrobox without its launch script setting) | `discovery=udev`; gamepads present at launch work, and one connected later is not seen. The report's `discovery` key shows why. |
| With `dev-input` discovery, the input folder cannot be watched (no such folder, or the system's watch limit is reached) | The error goes to stderr and the report, as for any gamepad setup error, and Shuriken runs without gamepads. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Hotplug latency | The `connected` line's time is the same second as, or the second after, the `input:` line that names the same device in `journalctl -k -o short-precise --utc`. |
| NFR-2 | Input responsiveness | `specs/001-steel-thread.md` NFR-3 still holds with either discovery: `ui_ticks/s` of at least 100. |

## Changes to other documents

Made in the same change as the implementation, so the documents never disagree with the code on
`main`:

- **`rules/platform.md`:**
  - Add a Must Have rule: take input only from devices gilrs maps a `South` button for. *Why:*
    with `dev-input` discovery, as in every Flatpak, gilrs offers every device with a button and
    two axes. A touchscreen then acts as a left stick held where the finger last was, and the
    focus drifts.
  - Add a Should Have rule: leave the discovery to gilrs; never set `GILRS_DISABLE_UDEV` from
    Shuriken. A launch inside a rootless container sets it in its launch script. *Why:* udev's
    notifications do not reach a rootless container, so a pad that is reconnected or replaced is
    never seen; on the host udev works, and in a Flatpak gilrs already watches `/dev/input`.
- **`rules/diagnostics.md`:** RULE-003's "connected gamepads" becomes "connected gamepads, with the
  discovery gilrs uses and each device's kind (`specs/008-gamepad-discovery.md`, FR-5 and FR-6)".
- **`docs/legion-go-2.md`:**
  - The launch script's `env` gains `GILRS_DISABLE_UDEV=1`, in both the section 5 script and the
    section 7 probe command. A new 'Why' bullet: udev's notifications do not reach the box, so
    without it a pad that powers down and comes back is never seen again; the setting makes gilrs
    watch `/dev/input`, as it does in a Flatpak, so the box also behaves like the Flatpak build.
  - Section 6 adds a check: `gamepads:` says `discovery=dev-input`, the virtual pads say
    `kind=gamepad`, and the touchscreen, `GXTP6933:00 27C6:0133`, says `kind=other`.
  - Explain that the report lists Steam's virtual pads and, while Steam's overlay is on, not the
    physical pad, because the overlay hides the pads on Steam's ignore list from the game; with the
    overlay off, the physical pad is listed with `ignored=yes`.
  - Explain how to test a reconnect without waiting for the pad to time out: switch the pad off
    on its own side while a video plays (on an 8BitDo Pro 2, take the battery out; holding Start
    to switch it off quits Shuriken first), then switch it back on. Warn against ending the link
    from the Go instead, with `bluetoothctl disconnect` or by restarting the Bluetooth or network
    service: Steam then stops passing any pad's input to the game (see Decisions).
  - The `systemd-devel` row's reason becomes "libudev, which gilrs links against".

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- FR-1 and FR-5 have tests for the discovery the report names: nothing set gives `udev`;
  `GILRS_DISABLE_UDEV` set, also to an empty value, gives `dev-input`; `/.flatpak-info` present
  gives `dev-input`. Shuriken's environment is never changed.
- FR-3 has tests without a real device (`rules/testing.md`, RULE-001): a device whose mapping has
  `South` is a gamepad; a device whose mapping has a left stick and no `South`, as a touchscreen's
  or touchpad's has, is `other`.
- FR-2 and FR-4 have tests through the roster of gamepads: a device of kind `other` never becomes
  active and gives no action, and its axes give no stick move. Removing the active virtual pad
  and connecting a new one with the same name makes the new one active.
- FR-5 and FR-6 have tests for every line: `present`, `connected` and `removed` with each kind, a
  `removed` line for a device never recorded, and the `gamepads` line with each discovery.
- Every row of Errors and edge cases that does not need a device has a test.

**On a device** (verified by the owner from the session report, `rules/platform.md`, Quality
Gates)

- Legion Go 2, Steam Gaming Mode, launched by the `docs/legion-go-2.md` recipe, with
  `GILRS_DISABLE_UDEV=1` and no extra `SDL_GAMECONTROLLER_IGNORE_DEVICES` entry (on the development
  Go, remove the touchscreen's entry added while finding this bug):
  - The startup lines say `discovery=dev-input`. The virtual pads say `kind=gamepad` and the
    touchscreen says `kind=other`.
  - With a video playing, switch the pad off on its own side (on an 8BitDo Pro 2, take the battery
    out). The report gains `removed`. Switch it back on: the report gains `connected`, the pad's
    buttons work, and the next playback line says `last_input=gamepad:…`. Never end the link from
    the Go for this test (see Decisions, 'A disconnect from the Go's side stops Steam's input').
  - The same with a USB pad unplugged and plugged back in.
  - Tap and swipe in the browse screen and during playback: the focus moves only as touch moves
    it, and never drifts after the finger lifts.
  - NFR-1 and NFR-2 from the same session.
- The same launch without `GILRS_DISABLE_UDEV=1` says `discovery=udev`, and a reconnected pad is
  not seen. This shows why the recipe sets it.
- A desktop PC or laptop, outside any container, without `GILRS_DISABLE_UDEV`: the report says
  `discovery=udev`, and a pad plugged in and removed mid-episode gives `connected` and `removed`.
- The same PC with `GILRS_DISABLE_UDEV=1`, standing in for a Flatpak, and the user in the `input`
  group so that Shuriken may open them: its touchscreen and touchpad, if it has them, say
  `kind=other`, and touching them moves no focus. Without that access they have no line.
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
- **Leave discovery to gilrs.** Shuriken ships as a Flatpak and an AppImage; the distrobox is for
  development only.
  - In a Flatpak, gilrs already watches `/dev/input`, because it sees `/.flatpak-info`.
  - An AppImage runs on the host, where udev works: on the laptop, gilrs's default discovery saw
    a fake pad come and go. udev also only offers devices it classes as joysticks, so touchscreens
    and touchpads never reach Shuriken there.
  - Making Shuriken force `dev-input` everywhere would help only the distrobox, at the cost of an
    `unsafe` `env::set_var` in `main` and two rule changes, and on the host it would swap udev's
    joystick test for gilrs's cruder one. One line in the development launch script does the same.
    It also makes the box behave like the Flatpak build, so testing in it says more.
  - An earlier draft of this spec forced `dev-input` from Shuriken with a `SHURIKEN_GAMEPAD_UDEV`
    switch to undo it. It was dropped for these reasons (owner, 14 Dec 2026).
- **The A button is the gamepad test, not a list of device ids.**
  - With `dev-input` discovery, gilrs offers any device with a button and two axes. On the Go that
    included the touchscreen (`GXTP6933:00 27C6:0133`, whose only key is the touch button). On the
    laptop it included both the touchscreen (`ELAN901C`) and the touchpad (`ELAN06D4`). All of them
    report a left stick axis and no A button. The fake Xbox pad and Steam's virtual pads have one.
  - A touched screen became the active gamepad, its finger position read as the left stick, and
    the focus moved by itself and kept moving after the finger lifted. A Flatpak given the input
    devices would do the same on any touchscreen device, with no launch script to work around it,
    so this is the fix that matters for the shipped build.
  - Gilrs's own `mapping_source()` cannot tell them apart, since it reports `Driver` for every
    device without an SDL mapping. Gilrs's mapped `South` keeps pads with an SDL mapping but no
    `BTN_SOUTH`, such as a DragonRise USB pad, working as they do today.
  - Adding the touchscreen's id to Steam's ignore list worked on the Go, but it needs an id for
    every model and does nothing outside Steam.
- **Steam's overlay hides the pads on its ignore list.** Steam preloads `gameoverlayrenderer.so`
  into the games it starts, Shuriken included, and that library stops the process from seeing the
  devices on `SDL_GAMECONTROLLER_IGNORE_DEVICES`. That is why the report on the Go never lists the
  physical Pro Controller, only `Steam Virtual Gamepad`s, and why adding the touchscreen's id hid
  it completely instead of marking it `ignored=yes`. Shuriken's own check of the list stays, for
  launches without the overlay. A Flatpak is one: `flatpak run` drops Steam's `LD_PRELOAD`, so in
  the spike build of 14 Dec 2026 the physical pad was listed as `Nintendo Switch Pro Controller`
  with `ignored=yes`, and gave no input.
- **What Steam does when a pad comes back.** It removes the `Steam Virtual Gamepad` it made for the
  pad when the pad drops out, and creates a new one under the same name when the pad comes back,
  so the old device never comes back. A pad that only idles, with its Bluetooth link up, changes
  nothing.
- **A disconnect from the Go's side stops Steam's input.** Found on the Legion Go 2 on 14 Dec
  2026, with the built-in controller and an 8BitDo Pro 2 (in Switch mode, so named
  `Pro Controller`) connected, in both the distrobox and a Flatpak spike build.
  - Restarting the network service, or `bluetoothctl disconnect` from SSH, gave `removed` and then
    `connected` once the pad came back, as FR-2 requires. From then on, no pad reached Shuriken,
    not even the built-in one, which never went away: `evtest` on Steam's virtual pads showed no
    button events while buttons were pressed, though Steam's own menus still answered both pads.
    Shuriken held the right devices open; Steam sent nothing to them.
  - Switching the pad off on its own side, by taking out its battery, gave `removed` and
    `connected`, and input came back within seconds, in both builds.
  - The earlier `bluetoothctl disconnect` test in 'The cause' worked. What differed is not known;
    this time two pads were connected. A pad loses power or sleeps on its own side in real use, so
    the tests here switch the pad off on its side. What Steam does after a host-side disconnect is
    outside Shuriken.
- **Environments.**

  | Environment | Discovery | Hotplug | Evidence |
  | --- | --- | --- | --- |
  | Host, no container | `udev` | Works | Tested on a laptop with a fake pad |
  | AppImage | `udev`: it runs on the host | Expected to work | Not tested |
  | Rootless Podman: distrobox, without the setting | `udev` | Pads connected later are never seen | Tested on the Legion Go 2 |
  | Rootless Podman: distrobox, with `GILRS_DISABLE_UDEV=1` | `dev-input` | Works | Tested on the Legion Go 2 |
  | Rootless Podman: toolbox | As distrobox | Expected as distrobox | Not tested |
  | Flatpak | `dev-input`, chosen by gilrs | Works. The sandbox must be given the input devices (`--device=input`, or `--device=all` on older Flatpak) | Tested on the Legion Go 2 with a spike build given `--device=all` (14 Dec 2026): `discovery=dev-input`, the touchscreen `kind=other`, and a pad switched off and on came back |
  | Snap | Unknown | Unknown: its confinement decides which device files may be opened | Not tested |
  | Containers given single device files | Either | Cannot work | Out of scope |

  The AppImage row is reasoned from gilrs-core 0.6.8's code and the tests above, not run.
- **A `GILRS_DISABLE_UDEV` value that is not valid Unicode counts as not set.** Gilrs-core 0.6.8
  reads the variable with `std::env::var`, which fails on such a value, so gilrs stays on `udev`.
  The `discovery` key says what gilrs does (FR-5), so here it does not follow FR-1's 'any value'.
  Assumed while planning: no launcher is known to set such a value, and a report that names the
  wrong discovery would hide the cause of a missed reconnect (plan, 14 Dec 2026).
- **A `connected` device gilrs can no longer describe is of kind `other`.** If the device is gone
  again before Shuriken reads its `connected` event, gilrs gives no mapping for it, so it cannot
  pass the gamepad test of FR-3. Its line says `name=unknown kind=other`, and it gives no input
  (plan, 14 Dec 2026).
- **Upstream.** Gilrs could detect Podman and toolbox containers as it detects Flatpak. If it does,
  the development launch script's setting becomes redundant, and the `discovery` key must then
  follow gilrs's new test (FR-1).
- **A gilrs detail to watch.** Reading gilrs-core 0.6.8 suggests it hands out one hotplug event
  each time it wakes. A burst could then leave an event waiting until the next device comes or
  goes. It did not happen in any test, including a pad and its virtual pad arriving together. If a
  `connected` line ever comes late on a device, look here first.
