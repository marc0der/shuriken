---
id: "005"
title: "Playback Overlays"
status: draft
created: 2026-12-08
amends: ["001", "002"]
---

# 005: Playback Overlays

Dec 8, 2026 · @Marco Vermeulen

## Summary

Playback gets an on-screen display that matches the browse screen. Pausing shows the episode,
its tracks, a scrubber and the controls in a panel over the video; the info panel becomes a
tidy table of label and value rows; and the Back button joins the same look.

It uses the series, season and episode labels of `specs/003-library-grouping.md`, which must be
implemented first. It does not depend on `specs/004-browse-screen.md`; the two can land in either
order.

The look follows `rules/design.md` and the tokens in `ui/theme.slint`.
`docs/design/playback-paused.png` and `docs/design/playback-info.png` show it; where a picture and
this spec disagree, this spec wins.

It adds the OSD to 001 FR-11 (what shows while paused) and changes how the info panel of 001 FR-15
and 002 FR-11 is laid out, and moves the file name from its first line to its last row. The controls
during playback are unchanged.

## Scope

**In scope**

- The paused OSD: Back button, paused glyph and the bottom panel.
- Observing playback position and duration from mpv.
- The info panel as label and value rows, with its heading and hints.
- Moving the playback parts of `ui/app.slint` onto `Theme` (`rules/design.md`, RULE-001).

**Out of scope**

- Any change to the controls during playback, or to when the info panel and Back button show
  (`rules/ui.md`, RULE-004 and RULE-005).
- Switching tracks from the OSD (a later spec).
- Seeking by dragging or tapping the scrubber.
- An OSD while playing; the screen shows only the video unless paused or asked
  (`rules/ui.md`, Core Principles).
- Chapter marks, thumbnails on the scrubber, or a clock.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Paused OSD | While paused, three overlays show over the video, each a solid `Theme.overlay` fill (`rules/design.md`, RULE-004): the Back button, the paused glyph and the bottom panel. They appear at once on pause and disappear at once on resume. Text on the overlays is `text` unless a requirement names another token; hint labels are `text-on-overlay`. A controller glyph is an `overlay-chip` circle with its letter in caption strong and `text`. |
| FR-2 | Back button | The Back button sits top left, `overlay-inset` from the edges: a pill `back-height` tall holding a left chevron and "Back" in body. It still shows only while paused (001 FR-11), and a tap on it still goes back. |
| FR-3 | Paused glyph | A circle `paused-glyph-size` across, centred on the screen, holding a play icon in `text`. It is not a button. |
| FR-4 | Bottom panel | A panel along the bottom, `overlay-inset` from the left, right and bottom edges, `panel-radius` corners. Its first line holds the heading on the left and the track chips on the right; its second line the scrubber; its third the hints. A tap on the bottom panel does nothing: it neither toggles the info panel nor pauses or resumes. |
| FR-5 | Heading | The series and season in caption and `text-on-overlay` (`Frieren · Season 1`), above the episode's title (003 FR-5) in the title role. A season named `Episodes` of a series with one season shows the series name alone. When the series name equals the episode's title, the first line is left out. |
| FR-6 | Track chips | One chip for audio, showing the audio row's language alone (`Japanese`), and one for subtitles, showing the subtitles row (`English · Full Subtitles`), both from the values of 002 FR-11. No subtitle chip when no subtitles play or when the Subtitles row has no known value; no audio chip when the audio track has no language tag or the tag `und`. Chips are `chip-height` tall, `overlay-chip` filled, caption text. A chip is at most a third of the panel's inner width, and longer text elides; the heading takes the rest of the row. |
| FR-7 | Scrubber | The position on the left and the remaining time, with a leading minus sign (`−14:38`), on the right, both in caption strong with a fixed width. Between them, a rail `rail-height` tall in `track`, filled with `text` up to the position, and a knob `knob-size` across at the position. Both times use `h:mm:ss` when the duration is 3600 s or more, and `m:ss` otherwise; with the duration unknown, the position uses `h:mm:ss` from 3600 s. Times are whole seconds: the position rounded down, and the remaining time the duration rounded down minus that position. |
| FR-8 | Position | Position and duration come from mpv's `time-pos` and `duration`, observed like the other playback properties, never read with a waiting call (001 Decisions, "mpv calls on the UI thread"). While the duration is unknown, the rail, knob and remaining time are hidden and the position shows alone. While the OSD shows, it always shows the latest position, duration and tracks: a seek while paused moves the knob and both times as soon as mpv reports the new position, and the chips appear as soon as the tracks are known. |
| FR-9 | Hints | A Resume, ◀ ▶ 10 s, ▲ ▼ 60 s, Y Info (Y Hide while the info panel shows), B Back (`rules/design.md`, RULE-104). |
| FR-10 | Info panel | The info panel sits top right, `overlay-inset` from the edges, `info-panel-width` of the window's width wide, with `panel-radius` corners. It holds the heading of FR-5, a `divider` line, then one row per value: label on the left in caption and `text-on-overlay`, value right-aligned in caption strong and `text`. |
| FR-11 | Info rows | The rows are today's panel lines, in today's order and with today's labels and values, except Title, which the heading replaces: Hardware decoding, Video format, Frame rate, Audio, Subtitles, Dropped frames, CPU, Display, Last input, then File, the file name with its extension. The ten rows take no more height than the mockup's nine, so FR-13 still holds. A value too long for its row is elided. The core hands the UI a list of label and value pairs, not one block of text, and still refreshes it every second while the panel shows. |
| FR-12 | Info hints | Below the panel, right-aligned: Y Hide, X Snapshot, each glyph and label on its own small `overlay` pill. |
| FR-13 | Together | The info panel and the paused OSD can show at once; the info panel draws above the bottom panel and never overlaps it at the three reference sizes. |
| FR-14 | Subtitles | While the bottom panel shows, any subtitle on screen is drawn above the panel's top edge, and it returns to its usual place on resume. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| Duration unknown (a stream, or before the file has loaded) | FR-8: position alone. |
| Position unknown | `0:00`. |
| A file of an hour or more | `h:mm:ss` for both times; the fixed width fits `−9:59:59`. |
| No tracks known yet | No chips. |
| Position below 0 or past the duration (`duration` is an estimate) | Both times, the rail and the knob use the position clamped between 0 and the duration, so the remaining time never shows less than `−0:00`. |
| A very long episode title | Elided on one line; the type never shrinks. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Render cost | Two new report keys, `avg_ui_render_ms` and `max_ui_render_ms`, time Slint's drawing of its own items after mpv's render in each frame. With the info panel showing during 1080p playback, and with the paused OSD showing while seeking 10 s once a second, they stay under 2 and 8. |
| NFR-2 | Responsiveness | Observing `time-pos` keeps `ui_ticks/s` at 100 or more (001 NFR-3). |

## Changes to other documents

Made in the same change as the implementation:

- **`specs/001-steel-thread.md`:** note on FR-11 and FR-15 that `specs/005-playback-overlays.md`
  sets their look.
- **`specs/002-track-selection.md`:** note on FR-11 that `specs/005-playback-overlays.md` sets the
  look of the Audio and Subtitles rows.
- **`specs/001-steel-thread.md` FR-19 and `rules/diagnostics.md`, RULE-004:** add the keys
  `avg_ui_render_ms` and `max_ui_render_ms` (NFR-1).
- **`rules/design.md`:** narrow the `ui/app.slint` waiver to the browse screen, or remove it if
  `specs/004-browse-screen.md` is already implemented.

## Acceptance criteria

**Automated** (`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`)

- The heading of FR-5, including the one-season `Episodes` case, is tested from core state.
- The chips of FR-6 are tested from the same track values as 002's tests, including no subtitles
  and an unknown language.
- Time formatting is tested for under a minute, under an hour, over an hour, an unknown duration,
  and a position past the duration.
- The info rows of FR-11 are tested from the same inputs as today's panel text, in order.
- `time-pos` and `duration` are among the observed properties (the existing observation tests).
- OSD visibility follows pause and resume through `App::handle`.
- After a seek while paused, the OSD's times follow the next observed `time-pos`, and chips appear
  when the tracks arrive during a pause.
**Checks**

- The three `rules/design.md` Quality Gates commands print no line from the playback overlays;
  before 004 lands, every line they print is in the browse list or its error banner.

**On a device** (verified by the owner)

- The overlays match the mockups at 1280×800 and match them scaled by `Theme.scale` at 1920×1200. At
  1920×1080 every element shows without overlap or clipping, and nothing elides that does not elide
  at 1280×800. With the info panel and the paused OSD both showing, the info panel and its hints
  stay clear of the bottom panel at all three sizes (FR-13).
- A subtitle on screen at the moment of pausing stays readable above the bottom panel at the
  three reference sizes.
- NFR-1 and NFR-2 hold in the session report.

## Decisions

- **Solid overlays.** No blur: femtovg cannot draw one, and a 78 % fill reads over any frame
  (`rules/design.md`, RULE-004).
- **Remaining time, not duration.** The right-hand time counts down, as on Apple TV; the total
  length is not shown; it is the sum of the two times.
- **Observed position.** `time-pos` changes often; observing it keeps the UI thread free of
  waiting calls, at the cost of one more observed property.
