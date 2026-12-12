---
id: "006"
title: "Playback Overlays"
status: implemented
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

The overlays keep a visible gap from the edge of the picture, not only from the window's edge.
When a video does not fill the screen, as with 16:9 on the Legion Go 2's 16:10 screen, mpv draws
black bars, and a gap measured from the window alone would hide in a bar. To make room, the info
panel leaves out its heading while the bottom panel, which shows the same heading, is on screen.
The track chips say what they are: the audio chip carries a speaker icon and the subtitle chip a
subtitles icon.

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

- The paused OSD: Back button, paused glyph and the bottom panel, with icons in the track chips.
- The paused glyph as a touch button that resumes.
- Hiding the paused OSD after five minutes without input.
- Observing playback position and duration from mpv.
- Observing where mpv draws the picture, and placing the Back button, the bottom panel and the
  info panel with its hints inside the picture, or clear of its edge.
- The info panel as label and value rows, with its heading and hints, and without the heading
  while the bottom panel shows.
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
- Zooming or cropping the video to fill the screen.
- Moving the browse screen's layout.

## Terms

- **Picture:** the rectangle of the window where mpv draws the video, or the cover art of a file
  that has one. Before mpv reports it, and while it draws nothing, the picture is the whole window.
- **Bar:** the part of the window between a picture edge and the window edge beyond it. It is
  empty when the picture reaches that window edge.
- **Overlay frame:** the rectangle whose edges the Back button, the bottom panel and the info panel
  sit on (FR-18 to FR-21).

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Paused OSD | While paused, three overlays show over the video, each a solid `Theme.overlay` fill (`rules/design.md`, RULE-004): the Back button, the paused glyph and the bottom panel. They appear at once on pause and disappear at once on resume, with no animation. Text on the overlays is `text` unless a requirement names another token; hint labels are `text-on-overlay`. |
| FR-2 | Back button | The Back button sits in the overlay frame's top left corner: a pill `back-height` tall holding a left chevron and "Back" in body. It still shows only while paused (001 FR-11), and a tap on it still goes back. |
| FR-3 | Paused glyph | A circle `paused-glyph-size` across, centred on the screen, holding a play icon in `text`. A tap on it resumes playback. The tap never reaches the video: it does not toggle the info panel, and it never counts as the first tap of a double tap (001 FR-14), and a tap on the video within 300 ms of a tap on the glyph is ignored: it neither toggles the info panel nor starts a double tap, so two quick taps at the glyph resume, playback stays playing and the info panel stays as it was. It takes no gamepad or keyboard focus; A, Enter and Space resume as before. |
| FR-4 | Bottom panel | A panel along the overlay frame's bottom edge, from its left edge to its right edge, `panel-radius` corners. Its first line holds the heading on the left and the track chips on the right; its second line the scrubber; its third the hints. A tap on the bottom panel does nothing: it neither toggles the info panel nor pauses or resumes, but it is input for FR-15 and starts the 5 minutes again. |
| FR-5 | Heading | The series and season in caption and `text-on-overlay` (`Frieren · Season 1`), above the episode's title (004 FR-5) in the title role. A season named `Episodes` of a series with one season shows the series name alone. When the series name equals the episode's title, the first line is left out. |
| FR-6 | Track chips | One chip for audio, showing the audio row's language alone (`Japanese`), and one for subtitles, showing the subtitles row (`English · Full Subtitles`), both from the values of 002 FR-11. No subtitle chip when no subtitles play or when the Subtitles row has no known value; in the chip, as for audio, a missing tag or `und` counts as no language, so a `und` track titled 'Signs & Songs' shows 'Signs & Songs' and one with no title shows no chip; no audio chip when the audio track has no language tag or the tag `und`. Chips are `chip-height` tall, `overlay-chip` filled, caption text, each starting with its icon (FR-24). A chip, icon included, is at most a third of the panel's inner width, and longer text elides; the icon never elides. The heading takes the rest of the row. |
| FR-7 | Scrubber | The position on the left and the remaining time, with a leading minus sign (`−14:38`), on the right, both in caption strong with a fixed width. Between them, a rail `rail-height` tall in `track`, filled with `text` up to the position, and a knob `knob-size` across at the position. Both times use `h:mm:ss` when the duration is 3600 s or more, and `m:ss` otherwise; with the duration unknown, the position uses `h:mm:ss` from 3600 s. Times are whole seconds: the position rounded down, and the remaining time the duration rounded down minus that position. |
| FR-8 | Position | Position and duration come from mpv's `time-pos` and `duration`, observed like the other playback properties, never read with a waiting call (001 Decisions, "mpv calls on the UI thread"). While the duration is unknown, the rail, knob and remaining time are hidden and the position shows alone. While the OSD shows, it always shows the latest position, duration and tracks: a seek while paused moves the knob and both times as soon as mpv reports the new position, and the chips appear as soon as the tracks are known. |
| FR-9 | Hints | A Resume, ◀ ▶ 10 s, ▲ ▼ 60 s, Y Info (Y Hide while the info panel shows), B Back. The glyphs and labels look exactly like the browse screen's hints (005 FR-12): the same glyph shapes, sizes and fills, and the same label size and weight; labels are `text-on-overlay` (FR-1, `rules/design.md`, RULE-106). |
| FR-10 | Info panel | The info panel sits in the overlay frame's top right corner, `info-panel-width` of the window's width wide, with `panel-radius` corners. It holds the heading of FR-5, a `divider` line, then one row per value: label on the left in caption and `text-on-overlay`, value right-aligned in caption strong and `text`. While the bottom panel shows, the heading and divider are left out (FR-23). |
| FR-11 | Info rows | The rows are today's panel lines, in today's order and with today's labels and values, except Title, which the heading replaces: Hardware decoding, Video format, Frame rate, Audio, Subtitles, Dropped frames, CPU, Display, Last input, then File, the file name with its extension. The ten rows take no more height than the mockup's nine, so FR-13 still holds. A value too long for its row is elided; labels never elide. The core hands the UI a list of label and value pairs, not one block of text, and still refreshes it every second while the panel shows. |
| FR-12 | Info hints | Below the panel, right-aligned: Y Hide, X Snapshot, each glyph and label on its own small `overlay` pill, with glyphs and labels as in FR-9. |
| FR-13 | Together | The info panel and the paused OSD can show at once; the info panel draws above the bottom panel. The info panel and its hints never overlap the bottom panel at any display profile and with any picture, and at least `info-hints-gap` lies between the hints and the bottom panel. |
| FR-14 | Subtitles | While the bottom panel shows, subtitles that mpv places at the bottom of the picture are drawn above the panel's top edge; subtitles the file positions itself, such as signs, keep their place and may be covered, and the file's subtitle styling never changes. Lifted subtitles return to their usual place when the bottom panel hides, on resume or when idle (FR-15). Overlays draw over subtitles: where the paused glyph, the info panel or its hints meet a lifted subtitle, they cover it. |
| FR-15 | Idle hide | After 5 minutes paused without input, the Back button, the paused glyph and the bottom panel hide, and the paused video frame stays. The info panel and its hints do not hide: if they show, they stay. Input is what can trigger an action: a gamepad button press, a key press, a tap, or a stick pushed past the dead zone of `rules/ui.md`, RULE-102. Pointer motion and stick movement inside the dead zone are not input. Every input while paused starts the 5 minutes again. |
| FR-16 | Wake | While the paused OSD is hidden by FR-15, the first input brings it back and does nothing else: A does not resume, B does not go back, a seek does not seek, Y does not toggle the info panel, X takes no snapshot, and a tap does not reach what it lands on. The next input acts as usual. |
| FR-17 | Picture | Shuriken knows the picture's place from mpv, observed like the other playback properties and never read with a waiting call (FR-8). When the picture changes, the overlays move with the next report, at once and with no animation. |
| FR-18 | Frame | Each edge of the overlay frame lies `picture-inset` inside the picture's edge on that side, or `overlay-inset` inside the window's edge on that side, whichever is further from the window's edge. `picture-inset` is a new token, 20 px at the reference, half of `overlay-inset`. Where the picture reaches the window's edge, the frame's edge lies `overlay-inset` inside it. |
| FR-19 | Fit, vertical | When the info stack and the bottom panel do not fit between the frame's top and bottom, the frame's top and bottom lie `overlay-inset` inside the window's instead. The info stack is the info panel without its heading (FR-23), its hints and `info-hints-gap` between them. They fit when the stack, `info-hints-gap` and the bottom panel add up to no more than the distance between the frame's top and bottom. |
| FR-20 | Fit, horizontal | When the bottom panel's hints do not fit whole (FR-9) between the frame's left and right less the panel's padding, the frame's left and right lie `overlay-inset` inside the window's instead. |
| FR-21 | Clearance | Where FR-19 or FR-20 places an edge by the window and an overlay's edge on that side would lie less than `picture-inset` from the picture's edge, inside or outside it, the overlay moves towards the window's edge until its edge lies `picture-inset` outside the picture's edge. No overlay edge ever lies less than `picture-inset` from a picture edge that is not a window edge. The paused glyph is not an overlay of the frame: it stays centred on the screen (FR-3). |
| FR-22 | Stable frame | The frame depends on the picture and the window only, never on which overlays show. Pausing, resuming, Y and the idle hide (FR-15) never move the Back button, the bottom panel or the info panel. |
| FR-23 | Info heading | While the bottom panel shows, the info panel leaves out its heading and the divider below it (FR-10), and its first row sits where the heading was. When the bottom panel hides, on resume or at the idle hide (FR-15), the heading and divider come back above the rows and the panel's top stays where it was. |
| FR-24 | Chip icons | Each track chip starts with an icon, then `icon-gap`, then its text as FR-6 gives it. The audio chip shows a speaker: a speaker with two sound waves. The subtitle chip shows a subtitles icon: a rounded rectangle with two short lines of text along its bottom. Each icon is `chip-icon-size` tall, a new token of 16 px at the reference, in `text`, stroked `icon-stroke` where it is stroked, and drawn as `Path` elements (`rules/design.md`, RULE-105). When FR-6 shows no chip, no icon shows either. |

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
| Picture not yet reported since Shuriken started (the first file is loading) | The picture is the window: the overlays sit `overlay-inset` from the window's edges. They move as soon as mpv reports the picture (FR-17). |
| A file with no video and no cover art | The picture is the window. |
| 16:9 video on a 16:9 screen | The picture fills the window: the overlays sit `overlay-inset` from the window's edges. |
| 16:9 video on a 16:10 screen | The bars are `overlay-inset` tall: the frame's top and bottom lie `picture-inset` inside the picture, its left and right `overlay-inset` inside the window. |
| 4:3 video on a 16:10 or 16:9 screen | The frame's top and bottom lie `overlay-inset` inside the window, its left and right `picture-inset` inside the picture. |
| A 1.85:1 film on a 16:10 screen | The bars are a little wider than `overlay-inset`: the frame's top and bottom lie `picture-inset` inside the picture, and both panels still fit (FR-19). |
| A wide film (2.39:1) | Too short for the stack (FR-19): the frame's top and bottom lie `overlay-inset` inside the window. The bars are wider than `overlay-inset` plus `picture-inset`, so the overlays cross the picture's edges, well clear of them. |
| Portrait video | Too narrow for the hints (FR-20): the frame's left and right lie `overlay-inset` inside the window, with the clearance of FR-21. |
| The picture changes while the overlays show | The overlays move with the next report (FR-17). |
| Subtitles lifted above the bottom panel (FR-14) | They follow the bottom panel's top edge wherever it sits. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Render cost | Two new report keys, `avg_ui_render_ms` and `max_ui_render_ms`, time Slint's drawing of its own items after mpv's render in each frame. With the info panel showing during 1080p playback, and with the paused OSD showing while seeking 10 s once a second, `avg_ui_render_ms` stays under 2 and `max_ui_render_ms` under 8 in every 15 s line after the first. Both keys follow `max_render_ms`, in that order, at the end of every playback line. |
| NFR-2 | Responsiveness | Observing `time-pos` and the picture's place keeps `ui_ticks/s` at 100 or more (001 NFR-3). |
| NFR-3 | UI evidence | Replaces 005 NFR-3: `cargo xtask ui-evidence` finishes all 10 profiles, with this spec's steps, within 5 minutes. |
| NFR-4 | UI check | Amends 003 NFR-1: `cargo xtask ui-check` takes under 45 s on a warm build, the clip's encoding included. Layer A still adds under 5 s to `cargo test`. |

## UI tests

These tests use the harness, profiles and test library of `specs/003-ui-test-harness.md` and the
step-taking of `specs/005-browse-screen.md` (its override of 003 FR-15), unchanged except where
this section overrides them.

### Override of 003 FR-3: a playable clip

The test library generator makes the file `葬送のフリーレン/葬送のフリーレン 第01話 冒険の終わり.mkv`
a playable clip instead of an empty sparse file:

- At least 60 s long, so no step reaches its end; small 16:9 video, any codec mpv decodes in
  software. Its picture is still, with one video frame every 10 s or less often, so Shuriken draws
  nothing between frames and the buffer wait of `rules/ui-testing.md`, RULE-008 also works during
  `play` and `resume`.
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

Layer A draws these states through the testable core. A flat fill stands in for the video and
covers only the picture; the bars are black, as mpv draws them. Unless a state names another
picture, the picture fills the window. Each picture is centred in the window and as wide or as
tall as the window allows.

| State | What it shows |
| --- | --- |
| `paused` | The paused OSD for 葬送のフリーレン's first episode: heading, both chips, the scrubber at 0:30 of 24:00. |
| `paused-info` | `paused` with the info panel showing, without its heading (FR-13, FR-23). |
| `info` | Playing, the info panel showing, no paused OSD. |
| `paused-no-duration` | The paused OSD with the duration unknown: the position alone, no chips. |
| `paused-long` | The paused OSD for a long title and both chips at their widest, with a duration over an hour. |
| `paused-idle` | `paused-info` after FR-15: only the info panel, with its heading back, and its hints. |
| `paused-letterbox` | `paused` with a 16:9 picture: bars above and below at the 16:10 profiles, the overlays `picture-inset` inside the picture's top and bottom. |
| `paused-info-letterbox` | `paused-info` with a 16:9 picture: the info panel without its heading, above the bottom panel (FR-13, FR-19, FR-23). |
| `info-letterbox` | Playing, the info panel showing with its heading, a 16:9 picture. |
| `paused-info-flat` | `paused-info` with a 1.85:1 picture: at every profile, both panels fit (FR-19), so the frame's top and bottom lie where FR-18 places them: by the picture at the 16:10 profiles. |
| `paused-info-scope` | `paused-info` with a 2.39:1 picture: the frame's top and bottom are placed by the window (FR-19). |
| `paused-info-pillarbox` | `paused-info` with a 4:3 picture: bars left and right, the overlays `picture-inset` inside the picture's left and right. |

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

The clip is 16:9, so at the 16:10 profiles `pause` and `pause-info` show the overlays inside the
clip's picture, clear of the bars, and `pause-info` shows the info panel without its heading.

### Fit rules

Every layout check of 003 FR-8 runs with these:

- **Must fit whole:** "Back", the hint glyphs and labels, the chip icons, both scrubber times,
  every info label.
- **May end in "…" on one line:** the heading's two lines, the chips, the info values.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-6 | A | Each state above, drawn at every profile of 003, passes every layout check with the fit rules above and matches its reference image at that profile. |
| UT-7 | A | In every `paused-info` state, at every profile, the info panel and its hints do not overlap the bottom panel, and at least `info-hints-gap` lies between them (FR-13). |
| UT-8 | A | The Back button and the paused glyph pass the touch-target check of 005's override of 003 FR-8, at every profile. |
| UT-9 | B | `cargo xtask ui-check` passes with the steps above, under 005 UT-5's conditions. Layer B runs Shuriken with `SHURIKEN_PROBE=1`; when the session report's `first_frame` line says `black=yes`, the profile's run starts again, at most twice, then fails. |
| UT-10 | A | In every state above, at every profile, the Back button, the bottom panel and the info panel with its hints sit where FR-2, FR-4, FR-10 and FR-18 to FR-21 place them, and no overlay edge lies less than `picture-inset` from a picture edge that is not a window edge. |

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

For the owner, outside the change: export `docs/design/playback-paused.png` again with the chip
icons. Until then, this spec wins where the picture disagrees (`docs/design/README.md`).

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-6 to UT-10 pass, and `cargo xtask ui-evidence` gives, at every profile, one screenshot per step
  that shows what its row of the steps table says, opened and recorded as `rules/ui-testing.md`,
  RULE-002 and RULE-003 require. At the 16:10 profiles, `pause` and `pause-info` show the overlays
  inside the picture.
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
- The overlay frame is tested from core state for a picture that fills the window, 16:9, 1.85:1,
  2.39:1, 4:3, portrait, and an unreported picture, at a 16:10 and a 16:9 window, including the
  clearance of FR-21.
- The frame is the same with the paused OSD alone, with the info panel alone, with both, and after
  the idle hide (FR-22).
- Through `App::handle`: with the info panel showing, pausing leaves out its heading, and resuming
  or the idle hide brings it back (FR-23).
- The picture's place is among the observed properties (the existing observation tests), and the
  overlays follow a new report while paused.

**On a device** (verified by the owner)

- The overlays match the mockups at 1280×800 and match them scaled by `Theme.scale` at 1920×1200.
  At 1920×1080 every element shows without overlap or clipping, and nothing elides that does not
  elide at 1280×800.
- A subtitle on screen at the moment of pausing stays readable above the bottom panel, except where
  the paused glyph or the info panel and its hints cover it, and returns to its place on resume and
  on the idle hide.
- Tapping the paused glyph resumes at once, and a double tap on it does not pause again.
- After 5 minutes paused, the paused OSD hides; the first press brings it back without acting.
- On the Legion Go 2, with a 16:9 episode and with a 4:3 one, the Back button, the bottom panel and
  the info panel each show a gap of video between themselves and the edge of the picture, and a
  gap to the edge of the screen, paused with and without the info panel.
- With a wide film, every overlay keeps a visible gap from the screen's edge and from the picture's
  edge.
- The chips read as audio and subtitles at a glance.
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
- **Inset from the picture.** A gap measured from the window disappears into a black bar whenever
  the bar is about as tall as the gap, as with 16:9 on a 16:10 screen. A gap measured from the
  picture shows as video around every overlay, at any aspect ratio.
- **Half the inset inside the picture.** A preview with the full `overlay-inset` inside the
  picture put the overlays 120 px from the Legion Go 2's screen edge with 16:9 video, which felt
  too far (owner, 12 Dec 2026). Half of it, 30 px of video on that screen, reads as a clear gap.
- **Never nearer the window than `overlay-inset`.** Where the picture reaches the window's edge,
  half the inset would halve the gap to the screen, so the frame keeps `overlay-inset` from the
  window's edges as well (FR-18).
- **One heading, not two.** While paused with the info panel open, the heading would show twice.
  Leaving it out of the info panel saves its height, so a 16:9 or 1.85:1 picture on a 16:10 screen
  holds both panels inside the picture.
- **The window for pictures that are too small.** A 2.39:1 film on a 16:10 screen leaves about
  535 px of picture at the reference, which is less than both panels need. Placing the overlays by
  the window then puts them well into the bars. FR-21's clearance keeps any other picture from
  leaving an overlay flush on its edge.
- **A frame that does not move.** The frame is chosen from the picture alone, so Y or the idle hide
  never shifts the Back button or the bottom panel. The cost is that a picture just too short for
  both panels places the paused OSD by the window even when the info panel is hidden.
- **Info panel width from the window.** With a 4:3 picture, `info-panel-width` of the picture would
  elide more values; the width stays a share of the window's.
- **The paused glyph stays put.** mpv centres the picture, so the screen's centre is the picture's.
- **Icons, not labels.** A speaker and a subtitles icon are the convention on Apple TV and YouTube,
  need no translation, and keep the chips short, so long track names elide less than they would
  with a word in front.
- **mpv reports the picture.** Assumption: mpv gives the picture's place as margins inside the
  window (its `osd-dimensions` property, mpv 0.42, 12 Dec 2026), and reports changes to observers.
- **The last picture until the next report.** Assumption: mpv tells an observer about the
  picture's place only when it changes (`mpv_observe_property`, mpv 0.42, 12 Dec 2026), so the
  next episode of a series, with the same picture, brings no report. Shuriken keeps the last
  picture mpv reported from one file to the next; 'not yet reported' means no report since
  Shuriken started.
- **Overlays on a side.** Assumption: for FR-21, the Back button sits on the top and left sides,
  the info panel with its hints on the top and right, and the bottom panel on the bottom, left and
  right. The bottom panel reaches both the left and the right, so each of its side edges moves on
  its own and the panel widens.
