# Diagnostics

How Shuriken records what happened in each session, so that every claim about performance and platform behaviour can be checked from a file instead of by eye.

## Context

*Applies to:* the `diag` module, the info panel, error handling, and any code that makes a platform decision
*Level:* Operational
*Audience:* Developers and coding agents

## Core Principles

1. *Measured, not assumed:* problems are found and confirmed from the session report, not by eye.
2. *Stable to compare:* reports from different runs and devices must line up key for key.
3. *Invisible to the viewer:* diagnostics never cost playback smoothness and never stop the app.

## Rules

### Must Have (Critical)

- *RULE-001:* Every run writes `session-report.txt` and `mpv.log` to `$XDG_DATA_HOME/shuriken/` (default `~/.local/share/shuriken/`), replacing the previous run's files.
- *RULE-002:* Each report line is `HH:MM:SS UTC  <label>: key=value key=value ...`. Existing keys are never renamed or removed; new information adds new keys. A value that holds a space is written in double quotes, and a double quote inside a value is written as `'` (`specs/027-chapter-seeks.md`, FR-22).
- *RULE-003:* At startup the report records: app version (a devel bundle's app version is its devel version, `specs/014-devel-channel.md`, FR-9), environment (`XDG_SESSION_TYPE`, `XDG_CURRENT_DESKTOP`, `WAYLAND_DISPLAY`, `DISPLAY`, `GAMESCOPE_WAYLAND_DISPLAY`, `FLATPAK_ID`), Gamescope detection, whether Wayland was requested, and the Wayland switch, display type, whether the native display was passed to mpv, whether the swap interval was turned off, screen size, window size before and after fitting, the window's scale factor when the size after fitting is read, its size limits, whether it is fullscreen, its app ID, and connected gamepads, with the discovery gilrs uses and each device's kind (`specs/008-gamepad-discovery.md`, FR-5 and FR-6).
- *RULE-004:* During playback the report records a line every 15 s and one on stop, with: `codec`, resolution, pixel format, `hwdec`, `fps`, `dropped(vo)`, `dropped(decoder)`, `mistimed`, `delayed`, `cpu` (percent of one core), `ui_ticks/s`, `renders/s`, `avg_render_ms`, last input, gamepad name, and `avg_ui_render_ms` and `max_ui_render_ms` (the time Slint draws its own items after mpv's render).
- *RULE-005:* Every handled error goes to stderr, starting with `Error:`, and to the report.
- *RULE-006:* Diagnostics never block or stop the app. Writing the report must not run on a path that delays a frame; a failure to write is reported once on stderr and then ignored.
- *RULE-007:* When a file's tracks are known, the report records one `tracks` line: the rule that chose them (`japanese` or `defaults`) and the audio and subtitle tracks playing, with every key present on every line (`specs/002-track-selection.md`, FR-9 and FR-10).
- *RULE-008:* The report records a `progress` line once the progress store is read (`entries`, `load_ms`, `status` of `ok`, `missing` or `unreadable`), when an episode stops (`watched`, `unfinished`, `position`, `duration`) and when a card is marked (`mark` of `watched` or `unwatched`), with every key present on every line of its kind and `unknown` for a position or duration mpv never reported (`specs/007-watch-progress.md`, FR-19 to FR-21).
- *RULE-009:* The report records a second `player` line once `player.json` is read, after the line of mpv's options: `volume` (the kept level, 0 to 100) and `status` of `ok`, `missing` or `unreadable` (`specs/012-natural-controls.md`, FR-18).
- *RULE-010:* When a file's segments are worked out, the report records one `segments` line: `chapters` (the count), `recap`, `intro`, `credits` (the inner credits, joined with `,`), each `<start>-<end>` in whole seconds, `end` (whole seconds) and `end_source` of `chapters`, `watched-point`, `inner-credits` or `none`, with `none` for a segment the file lacks. Each press, dismissal, show and hide of a skip hint records one `hint` line: `kind` of `recap`, `intro`, `credits`, `next` or `leave`, `action` of `pressed`, `dismissed`, `shown` or `hidden`, and `start`, `end` and `position`, each in seconds with two decimals. Every key is present on every line of its kind (`specs/019-skip-hints.md`, FR-20 and FR-21).
- *RULE-011:* When a scan finishes, before the `startup` line, the report records one `library` line (`roots`, `shelves`, `series` and `films`, the count of film series) and then one `shelf` line per shelf, in shelf order (`name`, `kind` of `series` or `films`, and `items`), with every key present on every line of its kind. A name holding a space is written in double quotes (`specs/025-library-shelves.md`, FR-17).
- *RULE-012:* Each start and end of a replay records one `replay` line (`action`, `reason`, `sub`, `mark`, `position`), and each chapter move one `chapter` line (`direction`, `moved`, `index`, `title`, `from`, `to`), with every key present on every line of its kind (`specs/027-chapter-seeks.md`, FR-17 to FR-19).
- *RULE-013:* Each idle hold, release and failure records one `inhibit` line (`action`, `via`), with both keys on every line (`specs/029-screen-awake.md`, FR-10).

### Should Have (Important)

- *RULE-101:* The info panel shows values from the same measurement as the report, never a separate calculation.
- *RULE-102:* Debug probes (extra GL reads, per-frame logging) stay behind an environment variable such as `SHURIKEN_PROBE`, off by default.
- *RULE-103:* Measure CPU from `/proc/self/stat` over windows of at least 0.5 s; a shorter window returns the previous value.

### Could Have (Preferred)

- *RULE-201:* Keep the report plain text, readable without tools. No JSON.

## Patterns & Anti-Patterns

### ✅ Do This

```text
22:36:09 UTC  auto: codec=H.265 resolution=1920x1080 pixfmt=vaapi hwdec=vaapi fps=59.94 dropped(vo)=0 ... ui_ticks/s=122 renders/s=60.2 avg_render_ms=0.36
```

### ❌ Don't Do This

```text
Playback looks fine, decoding OK          <- not comparable, not checkable
22:36:09 UTC  auto: hw=vaapi drops=0      <- renamed keys break comparison with earlier reports
```

## Decision Framework

*When rules conflict:*
1. Playback smoothness wins over more detail in the report.
2. A stable format wins over a prettier one.

*When facing edge cases:*
- New subsystem: decide which of its decisions would explain a bad session, and report those at startup.
- A value that cannot be measured on a platform is written as `unknown`, never left out.

## Exceptions & Waivers

*Valid reasons for exceptions:*
- Tests may redirect the report with `XDG_DATA_HOME` and assert on its lines.

*Process for exceptions:*
1. Note any format change in the progress log, with the keys added.

## Quality Gates

- *Automated checks:* tests for the line format and for the CPU meter's 0.5 s window.
- *Code review focus:* renamed keys; platform decisions with no report line; report writes inside the render path.
- *Testing requirements:* every device test is judged from the report (see `rules/platform.md`).

## Related Rules

- rules/platform.md - the thresholds the report is checked against
- rules/rust.md - errors that must reach the report

---

## TL;DR

*Key Principles:*
- Every session leaves a report that proves what happened.
- The format stays stable so runs can be compared.
- Diagnostics never hurt playback.

*Critical Rules:*
- Must write `session-report.txt` and `mpv.log` every run
- Must never rename or drop a report key
- Must log every platform decision and every handled error

*Quick Decision Guide:*
When in doubt: if it could explain a bad session, put it in the report.
