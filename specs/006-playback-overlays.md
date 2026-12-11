---
id: "006"
title: "Playback Overlays"
status: draft
created: 2026-12-08
amends: ["001", "002", "003", "005"]
---

# 006: Playback Overlays

Dec 8, 2026 · @Marco Vermeulen

## Summary

Playback gets an on-screen display that matches the browse screen. Pausing shows the episode, its
tracks, a scrubber and the controls in a panel over the video; the info panel becomes a tidy table
of label and value rows; and the Back button joins the same look. After five minutes paused without
input, the paused overlays step aside so the OSD's fixed shapes do not burn into an OLED screen; the
paused frame, and the info panel when open, are not protected.

It uses the series, season and episode labels of `specs/004-library-grouping.md` and the hint
look of `specs/005-browse-screen.md`, which must both be implemented first. Back from playback
returns to the browse screen as 005 FR-10 describes.

The look follows `rules/design.md` and the tokens in `ui/theme.slint`.
`docs/design/playback-paused.png` and `docs/design/playback-info.png` show it; where a picture and
this spec disagree, this spec wins.

This spec overrides:

- `specs/001-steel-thread.md`: it amends FR-11 with the OSD that shows while paused (FR-1 to FR-9)
  and with the idle hide (FR-15), and FR-16 amends FR-9, FR-12, FR-14 and FR-16: the first input
  after the idle hide only wakes the OSD. It amends FR-14: a tap on the paused glyph resumes and
  never starts a double tap (FR-3). It replaces FR-15's layout of the info panel and moves the file
  name from the panel's first line to its last row (FR-10, FR-11). It amends FR-19: playback lines
  carry two more keys, `avg_ui_render_ms` and `max_ui_render_ms` (NFR-1).
- `specs/002-track-selection.md`: it amends FR-11; the Audio and Subtitles lines become rows of
  the table (FR-11), and their values also feed the track chips (FR-6).
- `specs/003-ui-test-harness.md`: it amends FR-3, adding a playable clip to the test library, and
  NFR-1, raising the `cargo xtask ui-check` budget (NFR-4); it amends FR-2, as one file is a
  playable clip, and replaces its out-of-scope item 'Playback, video frames and mpv output in
  screenshots'.
- `specs/005-browse-screen.md`: it replaces NFR-3 (NFR-3), and adds steps after those of its UI
  tests (UI tests).

The controls during playback are otherwise unchanged.

## Scope

**In scope**

- The paused OSD: Back button, paused glyph and the bottom panel.
- The paused glyph as a touch button that resumes.
- Hiding the paused OSD after five minutes without input.
- Observing playback position and duration from mpv.
- The info panel as label and value rows, with its heading and hints.
- Moving the playback parts of `ui/app.slint` onto `Theme` (`rules/design.md`, RULE-001).
- A playable clip in the test library, and UI tests for the overlays.

**Out of scope**

- Any change to the controls during playback beyond FR-3 and FR-16, or to when the info panel and
  Back button show (`rules/ui.md`, RULE-004 and RULE-005).
- Switching tracks from the OSD (a later spec).
- Seeking by dragging or tapping the scrubber (a later spec).
- An OSD while playing; the screen shows only the video unless paused or asked
  (`rules/ui.md`, Core Principles).
- Chapter marks, thumbnails on the scrubber, or a clock.
- Overscan and TV safe areas (a later spec; it concerns the browse screen too).
- Hints that follow the last input device (a later spec; it concerns the browse screen too).

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Paused OSD | While paused, three overlays show over the video, each a solid `Theme.overlay` fill (`rules/design.md`, RULE-004): the Back button, the paused glyph and the bottom panel. They appear at once on pause and disappear at once on resume, with no animation. Text on the overlays is `text` unless a requirement names another token; hint labels are `text-on-overlay`. |
| FR-2 | Back button | The Back button sits top left, `overlay-inset` from the edges: a pill `back-height` tall holding a left chevron and "Back" in body. It still shows only while paused (001 FR-11), and a tap on it still goes back. |
| FR-3 | Paused glyph | A circle `paused-glyph-size` across, centred on the screen, holding a play icon in `text`. A tap on it resumes playback. The tap never reaches the video: it does not toggle the info panel, and it never counts as the first tap of a double tap (001 FR-14), and a tap on the video within 300 ms of a tap on the glyph is ignored: it neither toggles the info panel nor starts a double tap, so two quick taps at the glyph resume, playback stays playing and the info panel stays as it was. It takes no gamepad or keyboard focus; A, Enter and Space resume as before. |
| FR-4 | Bottom panel | A panel along the bottom, `overlay-inset` from the left, right and bottom edges, `panel-radius` corners. Its first line holds the heading on the left and the track chips on the right; its second line the scrubber; its third the hints. A tap on the bottom panel does nothing: it neither toggles the info panel nor pauses or resumes, but it is input for FR-15 and starts the 5 minutes again. |
| FR-5 | Heading | The series and season in caption and `text-on-overlay` (`Frieren · Season 1`), above the episode's title (004 FR-5) in the title role. A season named `Episodes` of a series with one season shows the series name alone. When the series name equals the episode's title, the first line is left out. |
| FR-6 | Track chips | One chip for audio, showing the audio row's language alone (`Japanese`), and one for subtitles, showing the subtitles row (`English · Full Subtitles`), both from the values of 002 FR-11. No subtitle chip when no subtitles play or when the Subtitles row has no known value; in the chip, as for audio, a missing tag or `und` counts as no language, so a `und` track titled 'Signs & Songs' shows 'Signs & Songs' and one with no title shows no chip; no audio chip when the audio track has no language tag or the tag `und`. Chips are `chip-height` tall, `overlay-chip` filled, caption text. A chip is at most a third of the panel's inner width, and longer text elides; the heading takes the rest of the row. |
| FR-7 | Scrubber | The position on the left and the remaining time, with a leading minus sign (`−14:38`), on the right, both in caption strong with a fixed width. Between them, a rail `rail-height` tall in `track`, filled with `text` up to the position, and a knob `knob-size` across at the position. Both times use `h:mm:ss` when the duration is 3600 s or more, and `m:ss` otherwise; with the duration unknown, the position uses `h:mm:ss` from 3600 s. Times are whole seconds: the position rounded down, and the remaining time the duration rounded down minus that position. |
| FR-8 | Position | Position and duration come from mpv's `time-pos` and `duration`, observed like the other playback properties, never read with a waiting call (001 Decisions, "mpv calls on the UI thread"). While the duration is unknown, the rail, knob and remaining time are hidden and the position shows alone. While the OSD shows, it always shows the latest position, duration and tracks: a seek while paused moves the knob and both times as soon as mpv reports the new position, and the chips appear as soon as the tracks are known. |
| FR-9 | Hints | A Resume, ◀ ▶ 10 s, ▲ ▼ 60 s, Y Info (Y Hide while the info panel shows), B Back. The glyphs and labels look exactly like the browse screen's hints (005 FR-12): the same glyph shapes, sizes and fills, and the same label size and weight; labels are `text-on-overlay` (FR-1, `rules/design.md`, RULE-106). |
| FR-10 | Info panel | The info panel sits top right, `overlay-inset` from the edges, `info-panel-width` of the window's width wide, with `panel-radius` corners. It holds the heading of FR-5, a `divider` line, then one row per value: label on the left in caption and `text-on-overlay`, value right-aligned in caption strong and `text`. |
| FR-11 | Info rows | The rows are today's panel lines, in today's order and with today's labels and values, except Title, which the heading replaces: Hardware decoding, Video format, Frame rate, Audio, Subtitles, Dropped frames, CPU, Display, Last input, then File, the file name with its extension. The ten rows take no more height than the mockup's nine, so FR-13 still holds. A value too long for its row is elided; labels never elide. The core hands the UI a list of label and value pairs, not one block of text, and still refreshes it every second while the panel shows. |
| FR-12 | Info hints | Below the panel, right-aligned: Y Hide, X Snapshot, each glyph and label on its own small `overlay` pill, with glyphs and labels as in FR-9. |
| FR-13 | Together | The info panel and the paused OSD can show at once; the info panel draws above the bottom panel and never overlaps it at any display profile. |
| FR-14 | Subtitles | While the bottom panel shows, subtitles that mpv places at the bottom of the picture are drawn above the panel's top edge; subtitles the file positions itself, such as signs, keep their place and may be covered, and the file's subtitle styling never changes. Lifted subtitles return to their usual place when the bottom panel hides, on resume or when idle (FR-15). Overlays draw over subtitles: where the paused glyph, the info panel or its hints meet a lifted subtitle, they cover it. |
| FR-15 | Idle hide | After 5 minutes paused without input, the Back button, the paused glyph and the bottom panel hide, and the paused video frame stays. The info panel and its hints do not hide: if they show, they stay. Input is what can trigger an action: a gamepad button press, a key press, a tap, or a stick pushed past the dead zone of `rules/ui.md`, RULE-102. Pointer motion and stick movement inside the dead zone are not input. Every input while paused starts the 5 minutes again. |
| FR-16 | Wake | While the paused OSD is hidden by FR-15, the first input brings it back and does nothing else: A does not resume, B does not go back, a seek does not seek, Y does not toggle the info panel, X takes no snapshot, and a tap does not reach what it lands on. The next input acts as usual. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| Duration unknown (a stream, or before the file has loaded) | FR-8: position alone. |
| Position unknown | The position counts as 0 for every rule of FR-7: `0:00`, or `0:00:00` when the duration is 3600 s or more, with the whole duration as the remaining time. |
| A file of an hour or more | `h:mm:ss` for both times; the fixed width fits `−9:59:59`. |
| No tracks known yet | No chips. |
| Position below 0 or past the duration (`duration` is an estimate) | Both times, the rail and the knob use the position clamped between 0 and the duration, so the remaining time never shows less than `−0:00`. |
| A very long episode title | Elided on one line; the type never shrinks. |
| Paused OSD hidden by FR-15, user presses A | The OSD comes back and playback stays paused; a second A resumes. |
| Paused OSD hidden by FR-15, user taps where the glyph was | The OSD comes back and playback stays paused; a second tap on the glyph resumes. |
| Info panel showing when FR-15 hides the paused OSD | The info panel stays and keeps refreshing every second. |
| Playback resumes another way while the OSD is hidden (none exists today) | The idle state ends; on the next pause the OSD shows at once. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Render cost | Two new report keys, `avg_ui_render_ms` and `max_ui_render_ms`, time Slint's drawing of its own items after mpv's render in each frame. With the info panel showing during 1080p playback, and with the paused OSD showing while seeking 10 s once a second, `avg_ui_render_ms` stays under 2 and `max_ui_render_ms` under 8 in every 15 s line after the first. Both keys follow `max_render_ms`, in that order, at the end of every playback line. |
| NFR-2 | Responsiveness | Observing `time-pos` keeps `ui_ticks/s` at 100 or more (001 NFR-3). |
| NFR-3 | UI evidence | Replaces 005 NFR-3: `cargo xtask ui-evidence` finishes all 10 profiles, with this spec's steps, within 5 minutes. |
| NFR-4 | UI check | Amends 003 NFR-1: `cargo xtask ui-check` takes under 45 s on a warm build, the clip's encoding included. Layer A still adds under 5 s to `cargo test`. |

## UI tests

These tests use the harness, profiles and test library of `specs/003-ui-test-harness.md` and the
step-taking of `specs/005-browse-screen.md` (its override of 003 FR-15), unchanged except where
this section overrides them.

### Override of 003 FR-3: a playable clip

The test library generator makes the file `葬送のフリーレン/葬送のフリーレン 第01話 冒険の終わり.mkv`
a playable clip instead of an empty sparse file:

- At least 60 s long, so no step reaches its end; small video, any codec mpv decodes in software.
  Its picture is still, with one video frame every 10 s or less often, so Shuriken draws nothing
  between frames and the buffer wait of `rules/ui-testing.md`, RULE-008 also works during `play`
  and `resume`.
- One audio track tagged `jpn`, and one subtitle track tagged `eng` with the title
  `Full Subtitles`, selected by default, with one cue on screen for the whole clip.
- The file keeps its name, its place in the library and its listed size, so every browse state and
  step of 005 draws as before.

The generator still writes this file as a sparse file of its listed size. A clip step that only
`cargo xtask ui-check` and `cargo xtask ui-evidence` run then rewrites it as the clip, made with
`ffmpeg` and padded to the listed size. `cargo test` never runs the clip step and needs no
`ffmpeg`. The implementation adds `ffmpeg` to `shell.nix`. Both Layer B commands check for it
before anything starts, as they do for Gamescope and `xdotool`, and name `shell.nix` when it is
missing.

### States and steps

Layer A draws these states through the testable core, with a flat fill standing in for the video:

| State | What it shows |
| --- | --- |
| `paused` | The paused OSD for 葬送のフリーレン's first episode: heading, both chips, the scrubber at 0:30 of 24:00. |
| `paused-info` | `paused` with the info panel showing (FR-13). |
| `info` | Playing, the info panel showing, no paused OSD. |
| `paused-no-duration` | The paused OSD with the duration unknown: the position alone, no chips. |
| `paused-long` | The paused OSD for a long title and both chips at their widest, with a duration over an hour. |
| `paused-idle` | `paused-info` after FR-15: only the info panel and its hints. |

Layer B's steps, added after 005's in `xtask/ui-steps.txt`:

| Step | Keys | Shows |
| --- | --- | --- |
| `play` | Down Return | 葬送のフリーレン's first episode playing, its subtitle in its usual place, no overlays. |
| `pause` | space | The paused OSD over the clip, the subtitle above the bottom panel (FR-14). |
| `pause-info` | y | The paused OSD and the info panel together. |
| `resume` | space | Playing, the info panel showing, no paused OSD, the subtitle back in its usual place. |

The keys assume the step `to-last-page` ends with 葬送のフリーレン focused, a series with one
season; if the library changes, the keys change with it so that each step still shows what this
table says.

### Fit rules

Every layout check of 003 FR-8 runs with these:

- **Must fit whole:** "Back", the hint glyphs and labels, both scrubber times, every info label.
- **May end in "…" on one line:** the heading's two lines, the chips, the info values.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-6 | A | Each state above, drawn at every profile of 003, passes every layout check with the fit rules above and matches its reference image at that profile. |
| UT-7 | A | In `paused-info`, at every profile, the info panel and its hints do not overlap the bottom panel (FR-13). |
| UT-8 | A | The Back button and the paused glyph pass the touch-target check of 005's override of 003 FR-8, at every profile. |
| UT-9 | B | `cargo xtask ui-check` passes with the steps above, under 005 UT-5's conditions. Layer B runs Shuriken with `SHURIKEN_PROBE=1`; when the session report's `first_frame` line says `black=yes`, the profile's run starts again, at most twice, then fails. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/diagnostics.md`, RULE-004:** add the keys `avg_ui_render_ms` and `max_ui_render_ms`
  (NFR-1).
- **`rules/design.md`:** remove the `ui/app.slint` waiver.
- **`rules/ui.md`, RULE-002:** the touch cell of Play / pause becomes "Tap an episode / double tap
  the video / tap the paused glyph".
- **`README.md`:** the controls table follows RULE-002 (`rules/ui.md`, which requires it).
- **`rules/ui-testing.md`:** where it gives the time budget of `cargo xtask ui-evidence` or
  `cargo xtask ui-check`, use NFR-3 and NFR-4.
- **`rules/ui.md`, RULE-004:** add 'except that the first input after the paused OSD's idle hide
  only brings the OSD back'.
- **`AGENTS.md`:** the Verify section lists `ffmpeg` among the tools `shell.nix` provides for
  `cargo xtask ui-check` and `cargo xtask ui-evidence`.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-6 to UT-9 pass, and `cargo xtask ui-evidence` gives, at every profile, one screenshot per step
  that shows what its row of the steps table says, opened and recorded as `rules/ui-testing.md`,
  RULE-002 and RULE-003 require.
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
- A tap on the paused glyph resumes; two taps on it within 300 ms leave playback playing and the
  info panel as it was.
- Through `App::handle`, with time driven by the test: the paused OSD hides at 5 minutes without
  input and not before; each kind of input in FR-15 restarts the 5 minutes and pointer motion does
  not; each input of FR-16 only wakes the OSD, and the next one acts; the info panel stays through
  the idle hide.
- Layer B checks the clip. The clip step checks its length and its listed size. After `play`, the
  session report's `tracks` line must read
  `rule=japanese audio_lang=jpn sub_lang=eng sub_title="Full Subtitles"`.
- `rules/design.md`'s Quality Gates find no literal in any part of the UI that draws the playback
  overlays.

**On a device** (verified by the owner)

- The overlays match the mockups at 1280×800 and match them scaled by `Theme.scale` at 1920×1200.
  At 1920×1080 every element shows without overlap or clipping, and nothing elides that does not
  elide at 1280×800.
- A subtitle on screen at the moment of pausing stays readable above the bottom panel, except where
  the paused glyph or the info panel and its hints cover it, and returns to its place on resume and
  on the idle hide.
- Tapping the paused glyph resumes at once, and a double tap on it does not pause again.
- After 5 minutes paused, the paused OSD hides; the first press brings it back without acting.
- NFR-1 and NFR-2 hold in the session report.

## Decisions

- **Solid overlays.** No blur: femtovg cannot draw one, and a 78 % fill reads over any frame
  (`rules/design.md`, RULE-004).
- **Instant, not animated.** Pause and resume must feel immediate, and a fade over video costs
  render time against NFR-1. The focus animations of the browse screen (`rules/design.md`,
  RULE-201) do not apply here.
- **Remaining time, not duration.** The right-hand time counts down, as on Apple TV; the total
  length is not shown; it is the sum of the two times.
- **Observed position.** `time-pos` changes often; observing it keeps the UI thread free of
  waiting calls, at the cost of one more observed property.
- **The glyph is a button.** A big ▶ in the middle of the screen invites a tap; making that tap
  open the info panel would surprise every touch user. Elsewhere on the video, taps keep 001
  FR-14's meaning.
- **The knob stays.** The scrubber draws a knob though it cannot be dragged yet: seeking by touch is
  the next spec, and the knob is already where it will need to be.
- **Idle hide for OLED.** A static OSD over a paused frame for hours risks burn-in on OLED
  handhelds (`deck-oled`). Five minutes is long enough to read the OSD and short enough to matter.
  Nothing else in Shuriken detects idle, so the hide does not depend on Steam or the system.
- **The waking input only wakes.** As with a screensaver, the first press after the hide must not
  resume or leave playback by accident; one extra press is the cost.
- **The info panel stays through idle.** Whoever opened it wants it; it updates every second, and
  Y hides it.
- **Gamepad hints only.** Hints show gamepad glyphs, as on the browse screen; keyboard and touch are
  in the README. Hints that follow the last input are a later spec for both screens.
- **A generated clip.** Layer B can show the overlays over real video, and the subtitle lift of
  FR-14, only with a playable file. Generating it with `ffmpeg` keeps binaries out of the
  repository; at about 3 s a step at `legion-go-2` (progress log, 10 Dec 2026), twelve steps take
  about 41 s warm.
- **The clip carries its font.** Its subtitle track is styled in Inter, and Inter is attached to
  the file, so mpv draws the cue without any system font, as Shuriken's own text needs none
  (003 FR-5).
- **Silent audio in Layer B.** A Layer B run keeps its own runtime folder (003 FR-16), where mpv
  finds no audio server, and mpv drops an audio track whose output fails to open, so the `tracks`
  line would read `audio=no`. Layer B makes ALSA's `null` device Shuriken's default output, so the
  clip's audio plays to nowhere and stays selected. Assumption: mpv's ALSA output opens that
  device, as mpv 0.42 does (11 Dec 2026).
- **Input is a mapped press.** A key or button that maps to no action in `rules/ui.md`, RULE-002,
  such as F12 or a trigger, is neither input for FR-15 nor a wake for FR-16. A press that maps to
  an action is both, even where the action does nothing, such as LB during playback. Start, like
  every other input, only wakes a hidden OSD. Assumption: 'what can trigger an action' means a
  press that maps to one, and the core sees only actions (`rules/architecture.md`, RULE-002).
- **Arrow glyphs are text.** The hint glyphs ◀ ▶ and ▲ ▼ are characters Inter draws, in the same
  pill glyph as LB RB (`rules/design.md`, RULE-104), so every hint glyph comes from one component.
  The icons of `rules/design.md`, RULE-105 are the drawn pictures: the play triangle of the paused
  glyph and the chevron of the Back button are `Path` elements.
