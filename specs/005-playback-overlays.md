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

It adds the OSD to 001 FR-11 (what shows while paused) and changes how the info panel of 001
FR-15 and 002 FR-11 is laid out, not what it shows. The controls during playback are unchanged.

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
| FR-1 | Paused OSD | While paused, three overlays show over the video, each a solid `Theme.overlay` fill (`rules/design.md`, RULE-004): the Back button, the paused glyph and the bottom panel. They appear at once on pause and disappear at once on resume. |
| FR-2 | Back button | The Back button sits top left, `overlay-inset` from the edges: a pill `back-height` tall holding a left chevron and "Back" in body. It still shows only while paused (001 FR-11), and a tap on it still goes back. |
| FR-3 | Paused glyph | A circle `paused-glyph-size` across, centred on the screen, holding a play icon in `text`. It is not a button. |
| FR-4 | Bottom panel | A panel along the bottom, `overlay-inset` from the left, right and bottom edges, `panel-radius` corners. Its first line holds the heading on the left and the track chips on the right; its second line the scrubber; its third the hints. |
| FR-5 | Heading | The series and season in caption and `text-on-overlay` (`Frieren · Season 1`), above the episode's title (003 FR-5) in the title role. A season named `Episodes` of a series with one season shows the series name alone. |
| FR-6 | Track chips | One chip for audio, showing the audio row's language alone (`Japanese`), and one for subtitles, showing the subtitles row (`English · Full Subtitles`), both from the values of 002 FR-11. No subtitle chip when no subtitles play; no audio chip when the language is not known. Chips are `chip-height` tall, `overlay-chip` filled, caption text. |
| FR-7 | Scrubber | The position on the left and the remaining time, with a leading minus sign (`−14:38`), on the right, both in caption strong with a fixed width. Between them, a rail `rail-height` tall in `track`, filled with `text` up to the position, and a knob `knob-size` across at the position. Times are `m:ss` under an hour and `h:mm:ss` from an hour. |
| FR-8 | Position | Position and duration come from mpv's `time-pos` and `duration`, observed like the other playback properties, never read with a waiting call (001 Decisions, "mpv calls on the UI thread"). While the duration is unknown, the rail, knob and remaining time are hidden and the position shows alone. |
| FR-9 | Hints | A Resume, ◀ ▶ 10 s, ▲ ▼ 60 s, Y Info, B Back (`rules/design.md`, RULE-104). |
| FR-10 | Info panel | The info panel sits top right, `overlay-inset` from the edges, `info-panel-width` of the window's width wide, with `panel-radius` corners. It holds the heading of FR-5, a `divider` line, then one row per value: label on the left in caption and `text-on-overlay`, value right-aligned in caption strong and `text`. |
| FR-11 | Info rows | The rows are today's panel lines, in today's order and with today's labels and values, except Title, which the heading replaces: Hardware decoding, Video format, Frame rate, Audio, Subtitles, Dropped frames, CPU, Display, Last input. A value too long for its row is elided. The core hands the UI a list of label and value pairs, not one block of text, and still refreshes it every second while the panel shows. |
| FR-12 | Info hints | Below the panel, right-aligned: Y Hide, X Snapshot, each glyph and label on its own small `overlay` pill. |
| FR-13 | Together | The info panel and the paused OSD can show at once; the info panel draws above the bottom panel and never overlaps it at the three reference sizes. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| Duration unknown (a stream, or before the file has loaded) | FR-8: position alone. |
| Position unknown | `0:00`. |
| A file over an hour | `h:mm:ss` for both times; the fixed width fits `−9:59:59`. |
| No tracks known yet | No chips. |
| A very long episode title | Elided on one line; the type never shrinks. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Render cost | With the OSD or the info panel showing during 1080p playback, `avg_render_ms` stays under 2 and `max_render_ms` under 8 (001 NFR-4). |
| NFR-2 | Responsiveness | Observing `time-pos` keeps `ui_ticks/s` at 100 or more (001 NFR-3). |

## Changes to other documents

Made in the same change as the implementation:

- **`specs/001-steel-thread.md`:** note on FR-11 and FR-15 that `specs/005-playback-overlays.md`
  sets their look.
- **`specs/002-track-selection.md`:** note on FR-11 that `specs/005-playback-overlays.md` sets the
  look of the Audio and Subtitles rows.
- **`rules/design.md`:** narrow the `ui/app.slint` waiver to the browse screen, or remove it if
  `specs/004-browse-screen.md` is already implemented.

## Acceptance criteria

**Automated** (`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`)

- The heading of FR-5, including the one-season `Episodes` case, is tested from core state.
- The chips of FR-6 are tested from the same track values as 002's tests, including no subtitles
  and an unknown language.
- Time formatting is tested for under a minute, under an hour, over an hour, and an unknown
  duration.
- The info rows of FR-11 are tested from the same inputs as today's panel text, in order.
- `time-pos` and `duration` are among the observed properties (the existing observation tests).
- OSD visibility follows pause and resume through `App::handle`.
- `rules/design.md`'s Quality Gates checks pass for every playback part of `ui/app.slint`.

**On a device** (verified by the owner)

- The overlays match `docs/design/playback-paused.png` and `docs/design/playback-info.png` at
  1280×800, and keep the same proportions at 1920×1080 and 1920×1200.
- NFR-1 and NFR-2 hold in the session report.

## Decisions

- **Solid overlays.** No blur: femtovg cannot draw one, and a 78 % fill reads over any frame
  (`rules/design.md`, RULE-004).
- **Remaining time, not duration.** The right-hand time counts down, as on Apple TV; the info
  panel still has the details for anyone who wants them.
- **Observed position.** `time-pos` changes often; observing it keeps the UI thread free of
  waiting calls, at the cost of one more observed property.
