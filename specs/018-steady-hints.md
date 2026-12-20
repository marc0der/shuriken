---
id: "018"
title: "Steady Hints"
status: draft
created: 2026-12-20
amends: ["006", "007", "012"]
---

# 018: Steady Hints

Dec 20, 2026 · @Marco Vermeulen

## Summary

Hints stop jumping. Today each hint is only as wide as its label. When a label changes on the
same screen, the hints beside it move:

- **The bottom panel, on A.** A Pause becomes A Resume and back. The row starts at the panel's
  left, so ◀ ▶ 10 s, ▲ ▼ 60 s, Y and B all move sideways.
- **The bottom panel, on Y.** Y Info becomes Y Hide and back, so B moves.
- **The bottom panel, playing and paused.** B Hide becomes B Back and back, so B's label changes
  width.
- **The episode grid, on X and while moving.** X Watched becomes X Unwatched and back: when X
  marks the focused card, and when the focus moves between a watched and an unwatched card. The
  browse hint bar ends at the window's right, so A Play and LB RB Page move sideways.

From now on, in each of these rows, every hint has a fixed place and width. A hint is as wide as
the widest label it can show in that row. Nothing that changes a label moves a glyph or a label
of the row, or changes the row's width.

When the focus moves to another zone of the browse screen, the hint bar shows another set of
controls. That change stays as it is.

It needs `specs/006-playback-overlays.md`, `specs/007-watch-progress.md` and
`specs/012-natural-controls.md` implemented first. The look follows `rules/design.md` and the
tokens in `ui/theme.slint`.

This spec overrides:

- `specs/006-playback-overlays.md`: it amends FR-9 (each hint keeps its place and width, FR-1 to
  FR-3) and FR-20 (the hints' width is the steady row's, FR-4). It amends FR-22: the hints, too,
  never move (FR-2).
- `specs/007-watch-progress.md`: it amends FR-18 (the grid's hints keep their places, FR-5).
- `specs/012-natural-controls.md`: it amends FR-5 (the playing and paused hints share the same
  places, FR-1 to FR-3).

## Scope

**In scope**

- The places and widths of the hints in the bottom panel, playing and paused, with and without
  the info panel.
- How wide the bottom panel's hints count as for 006 FR-20.
- The places and widths of the hints in the browse hint bar while the grid has focus, on a
  watched and on an unwatched card.

**Out of scope**

- Which hints show, their order, glyphs and labels: they stay as 006 FR-9, 007 FR-18, 012 FR-5
  and 012 FR-15 give them.
- The look of a glyph or a label: its shape, size, fill, type and colour.
- The browse hint bar while the series row or the pills have focus, while scanning, with an empty
  library, and while the quit dialog shows. Its controls change from one of these to another, and
  to and from the grid, as they do today.
- The grid's position text (`5 of 28`).
- Any other overlay: the Back button, the paused glyph, the chips, the scrubber, the info panel
  and the volume pill.
- Any animation.

## Terms

- **Steady row:** a set of hint rows that show the same controls in the same order, so that only
  labels differ between them. There are two:
  - **Bottom panel rows:** the four rows of hints the bottom panel can show: paused, paused with
    the info panel, playing, and playing with the info panel (006 FR-9, 012 FR-5).
  - **Grid rows:** the two rows of hints the browse hint bar shows while the grid has focus: on an
    unwatched card and on a watched card (007 FR-18).
- **Slot:** the place of one hint in a steady row, counted in the row's order. The bottom panel
  rows have five slots, holding A, ◀ ▶, ▲ ▼, Y and B. The grid rows have four, holding A, LB RB,
  X and B.
- **Widest label of a slot:** the widest of the labels its slot shows in the rows of its steady
  row, as drawn. In the bottom panel rows: Resume or Pause for A, Info or Hide for Y, Hide or Back
  for B. In the grid rows: Watched or Unwatched for X.

## Functional requirements

### Every steady row

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Slot width | Each slot is as wide as its glyph, `glyph-label-gap` and the widest label of the slot. Slots lie `hint-gap` apart. |
| FR-2 | Steady | Each glyph and each label sits in the same place in every row of its steady row, at every display profile and, for the bottom panel, with any picture. A change between the rows of a steady row never moves a glyph or a label, and never changes the row's width. |
| FR-3 | Label | A label starts `glyph-label-gap` after its glyph, as today. A label narrower than the widest label of its slot leaves the rest of the slot empty after it. |

### Bottom panel

| ID | Area | Requirement |
| --- | --- | --- |
| FR-4 | Bottom panel | Amends 006 FR-9 and 012 FR-5: the bottom panel's hints are the bottom panel rows, laid out by FR-1 to FR-3, starting at the panel's inner left edge as today. Pausing, resuming, Y, B and a seek never move them. Amends 006 FR-22: the hints are part of what never moves. Amends 006 FR-20: the hints fit whole when the row, with every slot at its width of FR-1, fits between the frame's left and right less the panel's padding. The same width counts in all four rows. |

### Episode grid

| ID | Area | Requirement |
| --- | --- | --- |
| FR-5 | Grid | Amends 007 FR-18: while the grid has focus, the hint bar's hints are the grid rows, laid out by FR-1 to FR-3, ending at the hint bar's right edge as today. X on a card, and moving the focus between a watched and an unwatched card, never move them. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| A slot whose label never changes (◀ ▶ 10 s, ▲ ▼ 60 s, A Play, LB RB Page, B Back in the grid) | As wide as its label, as today. It still never moves. |
| Two labels of a slot equally wide | The slot is as wide as either. |
| A wider display profile | Every slot scales with the type, as today; FR-2 holds at every profile. |
| A picture too narrow for the bottom panel's hints, such as portrait video | The frame is placed by the window as 006 FR-20 says, with the width of FR-4. This may happen with a picture a few pixels wider than before. |
| The idle hide (006 FR-15) and the wake (006 FR-16) | The row shows again with every hint where it was. |
| A playing OSD that times out and shows again (012 FR-3) | The row shows again with every hint where it was. |
| The focus moves from the grid to the pills or the series row, and back | The hint bar shows the zone's controls as today. Back in the grid, every hint is where it was in the grid. |
| A long press or `w` marks the focused card | The hints stay in their places (FR-5). |
| The grid's position text with about 19 px less room at the reference, on an unwatched card | It still fits whole, as 005's fit rules require. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Render cost | 006 NFR-1 still holds, with the playing and paused OSD. |
| NFR-2 | UI check | 012 NFR-2 still holds: `cargo xtask ui-check` takes under 75 s on a warm build, and `cargo xtask ui-evidence` finishes all 10 profiles within 6 minutes. |

## UI tests

These tests use the harness, profiles, test library, states, steps and fit rules of 003, 005,
006, 007, 012 and 015 without changes. This spec adds no state and no step. Every state that
shows the bottom panel, or the grid with an unwatched card focused, is drawn again: its hints are
where FR-1 places them.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-23 | A | At every profile, in the states `paused`, `paused-info`, `playing-osd` and `playing-osd-info`, each glyph and each label of the bottom panel's hints starts at the same place in all four. The row's width is the same in all four, and equals the hints' width used for 006 FR-20 (FR-2, FR-4). |
| UT-24 | A | At every profile, in the states `progress-grid` and `progress-focused-watched`, each glyph and each label of the hint bar starts at the same place in both, and the row's width is the same in both (FR-2, FR-5). |
| UT-25 | A | 005's, 006's, 007's, 012's and 015's Layer A tests still pass. A reference image changes only in the bottom panel's hint row or in the browse hint bar while the grid has focus. Each changed image is opened and justified as `rules/ui-testing.md`, RULE-005 requires. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/design.md`, RULE-103:** add at the end: 'A row of hints whose controls stay the same,
  in the same order, while their labels change, such as the bottom panel's hints or the grid's X
  Watched and X Unwatched, keeps every control in its place: each takes the width of the widest
  label it can show in that row. A change of focus that changes which controls show may move
  them.'

The mockups in `docs/design/` need no new export: the gaps after the changing labels differ by a
few pixels at most. Where they differ, this spec wins (`docs/design/README.md`).

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-23 to UT-25 pass, and `cargo xtask ui-evidence` gives, at every profile, the screenshots of
  005, 006, 007 and 012, opened and recorded as `rules/ui-testing.md`, RULE-002 and RULE-003
  require. In the `pause`, `pause-info` and `seek` steps, the bottom panel's hints sit in the
  same places. No step shows a playing row; UT-23 and the device check cover those.
- The reference images of the series row, the pills, scanning, the empty library and the quit
  dialog do not change.

**On a device** (verified by the owner)

- On the Legion Go 2, A to show the playing OSD, A to pause, A to resume, and Y to open and close
  the info panel while the bottom panel shows: no hint moves.
- In a season with watched and unwatched episodes, moving through the grid and pressing X on a
  card: no hint moves.
- 006 NFR-1 holds in the session report with the playing OSD shown repeatedly, and the paused OSD
  shown while seeking, during 1080p playback (NFR-1).

## Decisions

- **A slot per hint, each as wide as its own widest label.** Giving every hint the same width
  would leave wide gaps after short labels such as `10 s`, and would widen the row far more. A
  slot per hint keeps the row compact and still stops every jump (owner, 20 Dec 2026).
- **Labels stay left-aligned.** A label right after its glyph reads as one control. Centring a
  short label in its slot would set it apart from its glyph. The cost is extra space after the
  shorter label of a slot: at the reference about 14 px after Pause and 19 px after Watched, so
  those gaps read about 42 and 47 px against `hint-gap`'s 28, and a few pixels after Info and
  Hide.
- **Each row stays anchored where it is.** The bottom panel's row still starts at the panel's
  left, and the browse hint bar still ends at the window's right. A row that is steady in width
  then never moves, whichever end it hangs from.
- **The grid, but not every zone.** The grid's X Watched and X Unwatched are one control with two
  labels, changing while you move through a season: the same jump as Pause and Resume. Moving to
  another zone changes the set of controls, so no hint has a place to keep. Fixing every hint
  across zones would leave gaps where a zone lacks a control, and the jump there signals the
  change of zone (owner, 20 Dec 2026).
- **One width for the fit.** All four bottom panel rows are now equally wide, so 006 FR-20
  measures that one width, whichever row shows. A frame placed by the window never changes on
  pause, resume or Y (006 FR-22).
