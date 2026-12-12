---
id: "007"
title: "Overlay Insets and Chip Icons"
status: draft
created: 2026-12-12
amends: ["006"]
---

# 007: Overlay Insets and Chip Icons

Dec 12, 2026 · @Marco Vermeulen

## Summary

The playback overlays keep a visible gap from the edge of the video. Today they sit
`overlay-inset` from the window's edges. When a video does not fill the screen, as with 16:9 on
the Legion Go 2's 16:10 screen, mpv draws black bars, and on that screen a bar is exactly
`overlay-inset` tall. So the Back button, the bottom panel and the info panel sit flush on the
picture's edge, and the gap hides in the black bar. From now on each overlay edge sits
`picture-inset` inside the picture, or `overlay-inset` from the window's edge, whichever is further
from the window's edge. Only when the overlays cannot fit that way are they placed by the window
alone, and then they still stay clear of the picture's edge. To make room, the info panel leaves
out its heading while the bottom panel, which shows the same heading, is on screen.

The track chips also say what they are: the audio chip carries a speaker icon and the subtitle
chip a subtitles icon. Today two bare languages (`Japanese`, `English`) sit side by side, and
nothing says which is the audio and which the subtitles.

It changes the overlays of `specs/006-playback-overlays.md`, which must be implemented first.
The look follows `rules/design.md` and the tokens in `ui/theme.slint`.

This spec overrides `specs/006-playback-overlays.md`:

- It amends FR-2, FR-4 and FR-10: the Back button, the bottom panel and the info panel sit on the
  edges of the overlay frame (FR-2 to FR-5), not `overlay-inset` from the window's edges.
- It amends FR-10: while the bottom panel shows, the info panel leaves out its heading and divider
  (FR-7).
- It amends FR-13: the info panel and the bottom panel never overlap at any display profile and
  with any picture, and keep a gap between them (FR-8).
- It amends FR-6: each chip starts with an icon (FR-9).
- It amends its UI tests: Layer A's flat fill stands in for the picture only, and the section gains
  states, fit rules and tests (UI tests).

The paused glyph (006 FR-3) stays centred on the screen. Everything else in 006 is unchanged.

## Scope

**In scope**

- Observing where mpv draws the picture.
- Placing the Back button, the bottom panel and the info panel with its hints inside the picture,
  or clear of its edge.
- Leaving out the info panel's heading while the bottom panel shows.
- Icons in the track chips.
- Layer A states for letterboxed and pillarboxed pictures.

**Out of scope**

- The paused glyph's place (006 FR-3).
- Overscan and TV safe areas (still a later spec, as in 006).
- Zooming or cropping the video to fill the screen.
- Moving the browse screen's layout.
- Text labels on the chips, or any other change to what the chips say.

## Terms

- **Picture:** the rectangle of the window where mpv draws the video, or the cover art of a file
  that has one. Before mpv reports it, and while it draws nothing, the picture is the whole window.
- **Bar:** the part of the window between a picture edge and the window edge beyond it. It is
  empty when the picture reaches that window edge.
- **Overlay frame:** the rectangle whose edges the Back button, the bottom panel and the info panel
  sit on.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Picture | Shuriken knows the picture's place from mpv, observed like the other playback properties and never read with a waiting call (006 FR-8). When the picture changes, the overlays move with the next report, at once and with no animation. |
| FR-2 | Frame | Each edge of the overlay frame lies `picture-inset` inside the picture's edge on that side, or `overlay-inset` inside the window's edge on that side, whichever is further from the window's edge. `picture-inset` is a new token, 20 px at the reference, half of `overlay-inset`. Where the picture reaches the window's edge, the frame's edge lies `overlay-inset` inside it, as in 006. |
| FR-3 | Fit, vertical | When the info stack and the bottom panel do not fit between the frame's top and bottom, the frame's top and bottom lie `overlay-inset` inside the window's instead. The info stack is the info panel without its heading (FR-7), its hints and `info-hints-gap` between them. They fit when the stack, `info-hints-gap` and the bottom panel add up to no more than the distance between the frame's top and bottom. |
| FR-4 | Fit, horizontal | When the bottom panel's hints do not fit whole (006 FR-9) between the frame's left and right less the panel's padding, the frame's left and right lie `overlay-inset` inside the window's instead. |
| FR-5 | Placement | The Back button (006 FR-2) sits in the frame's top left corner. The bottom panel (006 FR-4) runs along the frame's bottom edge, from its left edge to its right edge. The info panel (006 FR-10) sits in the frame's top right corner, `info-panel-width` of the window's width wide. Where FR-3 or FR-4 places an edge by the window and an overlay's edge on that side would lie less than `picture-inset` from the picture's edge, inside or outside it, the overlay moves towards the window's edge until its edge lies `picture-inset` outside the picture's edge. No overlay edge ever lies less than `picture-inset` from a picture edge that is not a window edge. |
| FR-6 | Stable frame | The frame depends on the picture and the window only, never on which overlays show. Pausing, resuming, Y and the idle hide (006 FR-15) never move the Back button, the bottom panel or the info panel. |
| FR-7 | Info heading | While the bottom panel shows, the info panel leaves out its heading and the divider below it (006 FR-10), and its first row sits where the heading was. When the bottom panel hides, on resume or at the idle hide (006 FR-15), the heading and divider come back above the rows and the panel's top stays where it was. |
| FR-8 | Together | Amends 006 FR-13: the info panel and its hints never overlap the bottom panel at any display profile and with any picture. At least `info-hints-gap` lies between the hints and the bottom panel. |
| FR-9 | Chip icons | Each track chip starts with an icon, then `icon-gap`, then its text as 006 FR-6 gives it. The audio chip shows a speaker: a speaker with two sound waves. The subtitle chip shows a subtitles icon: a rounded rectangle with two short lines of text along its bottom. Each icon is `chip-icon-size` tall, a new token of 16 px at the reference, in `text`, stroked `icon-stroke` where it is stroked, and drawn as `Path` elements (`rules/design.md`, RULE-105). The icon never elides; the chip's third of the panel's inner width includes it, and only the text elides. When 006 FR-6 shows no chip, no icon shows either. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| Picture not yet reported (the file is loading) | The picture is the window: the overlays sit as in 006. They move as soon as mpv reports the picture (FR-1). |
| A file with no video and no cover art | The picture is the window. |
| 16:9 video on a 16:9 screen | The picture fills the window: the overlays sit `overlay-inset` from the window's edges, as in 006. |
| 16:9 video on a 16:10 screen | The bars are `overlay-inset` tall: the frame's top and bottom lie `picture-inset` inside the picture, its left and right `overlay-inset` inside the window. |
| 4:3 video on a 16:10 or 16:9 screen | The frame's top and bottom lie `overlay-inset` inside the window, its left and right `picture-inset` inside the picture. |
| A 1.85:1 film on a 16:10 screen | The bars are a little wider than `overlay-inset`: the frame's top and bottom lie `picture-inset` inside the picture, and both panels still fit (FR-3). |
| A wide film (2.39:1) | Too short for the stack (FR-3): the frame's top and bottom lie `overlay-inset` inside the window. The bars are wider than `overlay-inset` plus `picture-inset`, so the overlays cross the picture's edges, well clear of them. |
| Portrait video | Too narrow for the hints (FR-4): the frame's left and right lie `overlay-inset` inside the window, with the clearance of FR-5. |
| The picture changes while the overlays show | The overlays move with the next report (FR-1). |
| Subtitles lifted above the bottom panel (006 FR-14) | They follow the bottom panel's top edge wherever it sits. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Responsiveness | Observing the picture's place keeps `ui_ticks/s` at 100 or more (001 NFR-3). |
| NFR-2 | UI check | The states added below keep 006 NFR-4: Layer A still adds under 5 s to `cargo test`. |

## UI tests

These tests use the harness, profiles and test library of `specs/003-ui-test-harness.md` and the
states, steps and fit rules of `specs/006-playback-overlays.md`, unchanged except where this
section overrides them.

### States

In Layer A, the flat fill that stands in for the video covers only the picture, and the bars are
black, as mpv draws them. In 006's states the picture fills the window, so they draw as before
except for FR-7 and FR-9: chips with icons, no info heading in `paused-info`, and the heading
back in `paused-idle`. Their reference images are made again and looked at
(`rules/ui-testing.md`, RULE-005).

Layer A adds these states, each picture centred in the window and as wide or as tall as the window
allows:

| State | What it shows |
| --- | --- |
| `paused-letterbox` | `paused` with a 16:9 picture: bars above and below at the 16:10 profiles, the overlays `picture-inset` inside the picture's top and bottom. |
| `paused-info-letterbox` | `paused-info` with a 16:9 picture: the info panel without its heading, above the bottom panel (FR-3, FR-7, FR-8). |
| `info-letterbox` | Playing, the info panel showing with its heading, a 16:9 picture. |
| `paused-info-flat` | `paused-info` with a 1.85:1 picture: at every profile, both panels fit with the frame's top and bottom placed by the picture. |
| `paused-info-scope` | `paused-info` with a 2.39:1 picture: the frame's top and bottom are placed by the window (FR-3). |
| `paused-info-pillarbox` | `paused-info` with a 4:3 picture: bars left and right, the overlays `picture-inset` inside the picture's left and right. |

Layer B's steps are unchanged. The clip of 006 is 16:9, so at the 16:10 profiles `pause` and
`pause-info` show the overlays inside the clip's picture, clear of the bars, and `pause-info`
shows the info panel without its heading.

### Fit rules

Added to 006's: **Must fit whole:** the chip icons.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-10 | A | Each state above, drawn at every profile of 003, passes every layout check with the fit rules and matches its reference image at that profile. |
| UT-11 | A | In every state of 006 and above, at every profile, the Back button, the bottom panel and the info panel with its hints sit where FR-2 to FR-5 place them, and no overlay edge lies less than `picture-inset` from a picture edge that is not a window edge. |
| UT-12 | A | In every `paused-info` state, at every profile, the info panel and its hints do not overlap the bottom panel, and at least `info-hints-gap` lies between them (FR-8). |

## Changes to other documents

Made in the same change as the implementation:

- **`docs/design/README.md`:** the Paused OSD and Info panel rows name
  `specs/007-overlay-insets-and-chip-icons.md` beside 006.

For the owner, outside the change: export `docs/design/playback-paused.png` again with the chip
icons. Until then, this spec wins where the picture disagrees (`docs/design/README.md`).

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-10 to UT-12 pass, and 006's UT-6 to UT-9 still pass with the remade reference images.
- `cargo xtask ui-evidence` gives, at every profile, the screenshots of 006's steps, opened and
  recorded as `rules/ui-testing.md`, RULE-002 and RULE-003 require. At the 16:10 profiles, `pause`
  and `pause-info` show the overlays inside the picture.
- The overlay frame is tested from core state for a picture that fills the window, 16:9, 1.85:1,
  2.39:1, 4:3, portrait, and an unreported picture, at a 16:10 and a 16:9 window, including the
  clearance of FR-5.
- The frame is the same with the paused OSD alone, with the info panel alone, with both, and after
  the idle hide (FR-6).
- Through `App::handle`: with the info panel showing, pausing leaves out its heading, and resuming
  or the idle hide brings it back (FR-7).
- The picture's place is among the observed properties (the existing observation tests), and the
  overlays follow a new report while paused.

**On a device** (verified by the owner)

- On the Legion Go 2, with a 16:9 episode and with a 4:3 one, the Back button, the bottom panel and
  the info panel each show a gap of video between themselves and the edge of the picture, and a
  gap to the edge of the screen, paused with and without the info panel.
- With a wide film, every overlay keeps a visible gap from the screen's edge and from the picture's
  edge.
- The chips read as audio and subtitles at a glance.
- NFR-1 holds in the session report.

## Decisions

- **Inset from the picture.** A gap measured from the window disappears into a black bar whenever
  the bar is about as tall as the gap, as with 16:9 on a 16:10 screen. A gap measured from the
  picture shows as video around every overlay, at any aspect ratio.
- **Half the inset inside the picture.** A preview with the full `overlay-inset` inside the
  picture put the overlays 120 px from the Legion Go 2's screen edge with 16:9 video, which felt
  too far (owner, 12 Dec 2026). Half of it, 30 px of video on that screen, reads as a clear gap.
- **Never nearer the window than today.** Where the picture reaches the window's edge, half the
  inset would halve the gap to the screen, so the frame keeps `overlay-inset` from the window's
  edges as well (FR-2).
- **One heading, not two.** While paused with the info panel open, the heading showed twice. Leaving
  it out of the info panel saves its height, so a 16:9 or 1.85:1 picture on a 16:10 screen holds
  both panels inside the picture.
- **The window for pictures that are too small.** A 2.39:1 film on a 16:10 screen leaves about
  535 px of picture at the reference, which is less than both panels need. Placing the overlays by
  the window then puts them well into the bars. FR-5's clearance keeps any other picture from
  leaving an overlay flush on its edge.
- **A frame that does not move.** The frame is chosen from the picture alone, so Y or the idle hide
  never shifts the Back button or the bottom panel. The cost is that a picture just too short for
  both panels places the paused OSD by the window even when the info panel is hidden.
- **Info panel width from the window.** With a 4:3 picture, `info-panel-width` of the picture would
  elide more values; the width stays as in 006.
- **The paused glyph stays put.** mpv centres the picture, so the screen's centre is the picture's.
- **Icons, not labels.** A speaker and a subtitles icon are the convention on Apple TV and YouTube,
  need no translation, and keep the chips short, so long track names elide less than they would
  with a word in front.
- **mpv reports the picture.** Assumption: mpv gives the picture's place as margins inside the
  window (its `osd-dimensions` property, mpv 0.42, 12 Dec 2026), and reports changes to observers.
