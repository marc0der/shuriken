---
id: "029"
title: "Screen Awake"
status: implemented
created: 2026-12-28
amends: ["009"]
---

# 029: Screen Awake

Dec 28, 2026 · @Marco Vermeulen

## Summary

A whole episode plays without input, and the device decides that nobody is there. In Steam Gaming
Mode on a Steam Deck or a Legion Go 2, Steam dims the screen after the time set under its Display
and Power settings, then turns it off or puts the device to sleep. On a desktop, the screen locker
or idle daemon does the same. Today Shuriken never asks the system to stay awake, and mpv's own
screensaver handling does not reach Shuriken's window.

From now on, while a video plays, Shuriken asks the system not to dim the screen, blank it or
sleep for idleness. It asks the freedesktop screensaver service, or the desktop portal when the
screensaver service does not grant it. It withdraws the request as soon as the video stops
playing: on a pause, when playback ends or is left, and on quit. A paused frame can dim and sleep
as any idle screen does, which also keeps a forgotten pause from burning into an OLED panel (006,
Decisions, 'Idle hide for OLED'). The session report records each request and its release, and
`SHURIKEN_NO_INHIBIT` turns the feature off, for comparison.

The Flatpak gains one permission, to reach the screensaver service. This amends FR-3 of
`specs/009-flatpak-package.md`, whose list of permissions it extends (FR-9 here).

It needs no other spec implemented first.

## Scope

**In scope**

- When Shuriken keeps the screen awake, and when it lets go (FR-1 to FR-4).
- Which services it asks, and in which order (FR-5 to FR-7).
- The switch that turns it off (FR-8).
- The Flatpak permission (FR-9).
- The session report's `inhibit` line and errors (FR-10, FR-11).

**Out of scope**

- Keeping the device from suspending when the user asks it to: the power button, a closed lid
  or Steam's own Sleep menu entry still suspend at once. Shuriken asks only that idleness does not
  dim, blank or suspend.
- Keeping the screen awake while paused, on the home screen or on the series page. Paused, the
  idle hide of 006 FR-15 still runs, and the system's own idle timer runs beside it.
- Any setting in Shuriken for how long the screen stays on, and any change to Steam's or the
  desktop's idle settings.
- Asking any service other than the two of FR-5 and FR-6 (Decisions, 'Two services, in this
  order').

## Terms

- **Playing:** a file is open on the playback screen and not paused. A file that is still loading,
  before its first frame, counts as playing once its playback has begun, as do seeks, chapter moves
  and replays while not paused.
- **Hold:** Shuriken's request that the system not act on idleness, from the moment it is granted
  until Shuriken withdraws it or Shuriken's process ends.
- **Screensaver service:** the freedesktop screensaver service, `org.freedesktop.ScreenSaver`, on
  the user's session bus. KDE Plasma, GNOME, Xfce and hypridle provide it, and Steam in Gaming Mode
  is taken to (Decisions, 'Two services, in this order').
- **Desktop portal:** the freedesktop desktop portal's inhibit service, which a Flatpak reaches
  without a permission of its own.

## Functional requirements

### When

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Hold | When playing begins, by starting a file from the home screen, the series page or a hint, or by resuming a paused file, Shuriken takes a hold. |
| FR-2 | Release | When playing stops, Shuriken releases its hold: on a pause, when the file ends and Shuriken returns to the browse screen, on Back, when the file fails to play, and on quit. |
| FR-3 | One hold | Shuriken holds at most one hold at a time, and never releases one it does not hold. A move straight from one file to the next, as the `Next Episode` hint makes (019 FR-15), keeps the hold it has: no release and no new hold between the two files. |
| FR-4 | Responsive | Asking for a hold and releasing it never delay a frame or an input (`rules/platform.md`, RULE-001). A service that is slow to answer, or never answers, delays only the hold itself. A release asked for while its hold is still being asked for releases that hold as soon as it is granted, so the screen is never left held after playing stops. |

### Services

| ID | Area | Requirement |
| --- | --- | --- |
| FR-5 | Screensaver first | Shuriken asks the screensaver service first, naming itself `Shuriken` with the reason `Playing video`, which is what a desktop's power applet shows beside the hold. |
| FR-6 | Portal second | When the screensaver service is absent or does not grant the hold, Shuriken asks the desktop portal, with the same reason, against idleness only, never against suspend. |
| FR-7 | Each hold anew | Each hold asks both services in that order again, so a service that appears during the session is used from the next hold on. A release always goes to the service that granted its hold. A hold that neither grants is not asked again until playing next begins. |
| FR-8 | Switch | When `SHURIKEN_NO_INHIBIT` is set to a non-empty value, Shuriken never takes a hold. An empty value counts as unset, as for `SHURIKEN_X11` (009 FR-10). |
| FR-9 | Flatpak | Amends 009 FR-3: the sandbox also gets `--talk-name=org.freedesktop.ScreenSaver`, so the screensaver service reaches the host. The desktop portal needs no permission. No other permission changes. |

### Report

| ID | Area | Requirement |
| --- | --- | --- |
| FR-10 | Report: inhibit | Each hold, release and failure records one `inhibit` line with two keys, both present on every line: `action` of `held`, `released`, `failed` or `off`, and `via` of `screensaver`, `portal` or `none`. `held` names the service that granted the hold and `released` the one that held it. `failed` (neither service granted it) and `off` (FR-8, written where a hold would have been asked for) say `via=none`. |
| FR-11 | Errors | When neither service grants a hold, Shuriken writes `Error: inhibit: <reason>` to stderr and the report, where the reason holds what each service it asked answered, and plays on (`rules/diagnostics.md`, RULE-005). A release that fails writes `Error: inhibit: release: <reason>` and is not tried again; it still records its `action=released` line (Decisions, 'A failed release'). Neither ever stops playback or shows anything on screen. |

In Gaming Mode on the Legion Go 2, a file played for a while, paused and resumed, then left with B,
gives

```text
21:04:12 UTC  inhibit: action=held via=screensaver
21:31:40 UTC  inhibit: action=released via=screensaver
21:33:02 UTC  inhibit: action=held via=screensaver
21:52:17 UTC  inhibit: action=released via=screensaver
```

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| No session bus | Each hold fails: `action=failed via=none` and an `Error: inhibit:` line naming the missing bus (FR-11). Playback is unaffected. |
| Neither service exists, as on a bare window manager with no idle daemon | As above: `failed`, an error line, and nothing dims the screen anyway. |
| The desktop portal runs but cannot inhibit, as may be so in Gaming Mode | It does not grant the hold, so the hold fails when the screensaver service failed too (FR-11). |
| The user pauses and resumes many times | One hold and one release each time, each with its `inhibit` line (FR-1, FR-2). |
| The paused OSD's idle hide (006 FR-15) | Nothing changes: there is no hold while paused. |
| A pause lasts longer than the system's idle time | The system dims the screen, blanks it or sleeps, as it would on the home screen. On resume, Shuriken takes a new hold. |
| The device suspends with the power button while a video plays | It suspends. Playback keeps its state as today, and Shuriken keeps its hold; whether the system honours it after the device wakes is the system's own (Decisions, 'After suspend'). |
| Shuriken crashes or is killed while holding | The service drops the hold when Shuriken's process ends (Decisions, 'A crash releases'). |
| Quit while holding | Shuriken releases the hold before it exits, and quitting never waits more than 1 s for the release. |
| The window is closed while a video plays | As quit: Shuriken releases the hold before it exits, within the same 1 s. |
| `SHURIKEN_NO_INHIBIT` set | No hold is ever asked for; `action=off via=none` where one would have been (FR-8, FR-10). |
| Layer B (`cargo xtask ui-check`, `cargo xtask ui-evidence`) | It runs Shuriken with `SHURIKEN_NO_INHIBIT=1`, so a test run never holds the developer's own desktop awake. |
| A release asked for before its hold is granted, such as a pause at once after the start | The hold is released as soon as it is granted (FR-4), and the report records both, in order. |
| A service never answers a request for a hold | Shuriken waits for the answer without a time limit: it records nothing, and later holds and releases wait behind that request. Playback and input go on, and quit still exits within 1 s (FR-4; Decisions, 'No time limit on an answer'). |
| The desktop portal answers with a request, and its backend then fails to inhibit | Shuriken records `held via=portal`, and the screen still dims (Decisions, 'What counts as granted'). |
| A desktop whose screen locker provides the screensaver service but ignores its holds | Shuriken records `held`, and the screen still dims. The report cannot tell; only the screen can (`rules/testing.md`, RULE-005). |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Gaming Mode | On the Legion Go 2 in Gaming Mode on battery, with Steam's dim and sleep times at their shortest, a file played for 10 minutes and for at least twice the sleep time without input keeps the screen on at full brightness throughout, and the report has `inhibit: action=held via=screensaver`. Paused, the screen dims after Steam's dim time. |
| NFR-2 | Unchanged playback | 001 NFR-1 to NFR-4 hold for a 1080p file, with holds and releases taken on every pause and resume. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/platform.md`:**
  - RULE-102's list 'its app ID, decoding mode' becomes 'its app ID, whether the screen is kept
    awake and through which service, decoding mode'.
  - RULE-107 becomes: 'The Flatpak's permissions are those of `specs/009-flatpak-package.md`,
    FR-3, with `--talk-name=org.freedesktop.ScreenSaver` (`specs/029-screen-awake.md`, FR-9); a
    new one needs its reason recorded in a spec. `tests/flatpak.rs` pins them.'
  - Add a Should Have rule, RULE-110: 'While a video plays, and only then, keep the screen awake
    through the freedesktop screensaver service, or the desktop portal when that does not grant it
    (`specs/029-screen-awake.md`, FR-1 to FR-7). `SHURIKEN_NO_INHIBIT` turns it off. *Why:* Steam
    dims and sleeps the device after its idle time even while a film plays, and mpv's own
    screensaver handling does not reach Shuriken's window.'
  - Quality Gates, *Testing requirements:* add 'With Steam's dim time at its shortest, a video
    plays past it without the screen dimming, and a paused one dims.'
- **`rules/diagnostics.md`:** add a Must Have rule, RULE-013: 'Each idle hold, release and
  failure records one `inhibit` line (`action`, `via`), with both keys on every line
  (`specs/029-screen-awake.md`, FR-10).'
- **`rules/testing.md`, RULE-005:** 'Gamescope or desktop compositor behaviour, or frame timing'
  becomes 'Gamescope or desktop compositor behaviour, whether the screen stays awake, or frame
  timing'.
- **`rules/architecture.md`, RULE-001:** '`platform`: Gamescope detection, display connection,
  window sizing' becomes '`platform`: Gamescope detection, display connection, window sizing,
  keeping the screen awake'.
- **`docs/legion-go-2.md`, section 4:** after the `window:` bullet, add '`inhibit:` says
  `action=held via=screensaver` when a video starts, and `action=released` on pause and on leaving
  it. While a video plays, the screen does not dim.'
- **`README.md`, What it does:** after 'Plays smoothly.', add the bullet '**Keeps the screen
  on.** While a video plays, the screen does not dim or sleep, in Gaming Mode and on a desktop.
  Paused, it dims as usual.'

## Acceptance criteria

The suite proves when Shuriken takes and releases a hold, which service it asks, what it records,
and the Flatpak permission. Whether the system honours the hold is proven only on a device and a
desktop (`rules/testing.md`, RULE-005).

**Automated** (the full verification command)

- A hold is wanted from a start and a resume, and not after a pause, Back, the end of a file, a
  failed file or quit; it is kept throughout a move to the next episode by the hint, with no
  release in between (FR-1 to FR-3).
- With stand-in services: the screensaver service is asked first, the portal when the screensaver
  service is absent or refuses, `failed` when both refuse, each hold asks both again, and each
  release goes to the service that held (FR-5 to FR-7).
- With a stand-in service that answers late: a release asked for before its hold is granted
  releases that hold once it is, and input and frames go on meanwhile (FR-4).
- The `inhibit` line for each `action` and `via`, and the error lines for a failed hold and a
  failed release (FR-10, FR-11).
- `SHURIKEN_NO_INHIBIT` unset, empty and set (FR-8).
- `tests/flatpak.rs`: the manifest's `finish-args` are exactly 009 FR-3's list and
  `--talk-name=org.freedesktop.ScreenSaver` (FR-9).
- Layer B's session report has `inhibit: action=off via=none` once its first file plays.

**On the owner's laptop** (NixOS, Hyprland, with hypridle running), from `nix-shell` and as the
Flatpak:

- `dbus-monitor --session "interface='org.freedesktop.ScreenSaver'"` shows the hold asked for when
  a video starts and released on pause. While the video plays, hypridle's listeners do not fire
  past their timeout; paused, they fire.
- The report has `inhibit: action=held via=screensaver` and, on pause, `action=released
  via=screensaver`.
- With `SHURIKEN_NO_INHIBIT=1`, hypridle's listeners fire while the video plays, and the report
  has `action=off`.

**On a device** (verified by the owner from the session report and the screen,
`rules/platform.md`, Quality Gates)

- Legion Go 2, Steam Gaming Mode, the Flatpak from CI or the `devel` branch: NFR-1 and NFR-2
  hold. The report names the service that granted the hold; if it is `portal`, or `failed`,
  record which and why in the progress log.
- The same with `SHURIKEN_NO_INHIBIT=1` set in the Steam shortcut's launch options: the screen
  dims after Steam's dim time while the video plays.
- Shuriken quit with a video playing: the screen dims after Steam's dim time in Steam's own
  menus.

## Decisions

- **Only while playing.** The owner's decision of 28 Dec 2026. A held screen is for watching;
  paused, nobody is watching, and a forgotten pause on an OLED panel is what 006's idle hide guards
  against. Rejected: holding through the first 5 minutes of a pause, up to the idle hide, which
  ties the hold to a timer for little gain; and holding on the whole playback screen, which keeps a
  forgotten pause lit until the battery runs out.
- **Two services, in this order.** The owner's decision of 28 Dec 2026. In Gaming Mode, Steam
  decides when to dim and sleep. Assumption: Steam provides the screensaver service in Gaming Mode
  and honours its holds, as it does for a browser playing a video; the device checks confirm it.
  Gaming Mode may have no desktop portal that can inhibit, so the portal alone could miss the place
  that matters most. On a desktop, every common environment provides the screensaver service, and
  the portal adds those that provide only the portal. Rejected: other ways to keep a screen awake,
  which Steam is not known to honour in Gaming Mode, and which add nothing on desktops these two
  already cover.
- **A switch.** The owner's decision of 28 Dec 2026. Holding the screen is a feature, not a
  workaround, but it acts on the system, and only a device shows whether it works. The switch lets
  the owner compare with and without it on one build (`rules/platform.md`, RULE-103), and keeps
  Layer B from holding the developer's desktop awake.
- **A new permission.** A Flatpak reaches only the services its permissions name: without
  `--talk-name=org.freedesktop.ScreenSaver`, the request never reaches Steam or the desktop. The
  permission names that one service and nothing else, and is common among Flathub's video
  players. The desktop portal is reachable without a permission, which is why it is the fallback,
  not the only path.
- **What counts as granted.** Decided while planning, 1 Jan 2027. The screensaver service grants
  a hold when it answers the request with a cookie, and the portal when it answers with a request
  handle. An error answer does not grant, and neither does a service that is not there. Shuriken
  does not wait for the response the portal sends on that request afterwards. Assumption: a portal
  that cannot inhibit answers the request itself with an error, as it does when no backend provides
  its inhibit service. A portal whose backend fails after the handle is given is recorded as
  `held`, as a screen locker that ignores its holds is. Rejected: waiting for the portal's
  response, which adds a second wait and a time limit to every portal hold, for a fault the screen
  shows anyway.
- **The standard path.** Decided while planning, 1 Jan 2027. Shuriken asks the screensaver service
  at the object path the freedesktop idle inhibition specification names,
  `/org/freedesktop/ScreenSaver`. Assumption: Steam in Gaming Mode answers there, as KDE Plasma,
  GNOME and hypridle do. If the device check shows that Steam does not answer there, a later spec
  adds the older path `/ScreenSaver`.
- **A failed release.** Decided while planning, 1 Jan 2027. A release that fails still records
  `action=released via=<service>`, beside its error line (FR-11). The line says that Shuriken let
  go of the hold and no longer counts it as its own, so each `held` line keeps its `released`
  line; the error line says that the service did not confirm it. Rejected: no `inhibit` line,
  which leaves a `held` line that nothing closes, and `action=failed`, which FR-10 keeps for a
  hold that neither service granted.
- **No time limit on an answer.** Decided while planning, 1 Jan 2027. Shuriken waits for a
  service's answer to a request for a hold as long as it takes, off the thread that draws and
  takes input (FR-4). A service that answered after a time limit would have granted a hold that
  Shuriken no longer knows and cannot release, which FR-4 forbids. The cost is that a service
  which never answers blocks every later hold of the session; the screen then dims as it did
  before this spec. Only quit is limited, to 1 s, and the system drops the hold when the process
  ends ('A crash releases').
- **No retry within a hold.** A hold that fails is not asked for again until playing next begins
  (FR-7). The services are there before Shuriken starts, or they are not there at all; retrying on
  a timer would add noise to the report for no gain.
- **A crash releases.** Assumption: as KDE, GNOME and hypridle do, Steam drops a hold when the
  process that took it ends, so a crash never leaves the device awake. The device check after quit
  covers the clean path; a crash is not checked.
- **After suspend.** Shuriken does not take a new hold after the device wakes. Assumption: a hold
  outlives a suspend. If the device check shows the screen dimming after a wake while a video
  plays, a later spec takes the hold again on wake.
