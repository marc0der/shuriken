---
id: "018"
title: "Steady Hints"
status: draft
created: 2026-12-20
amends: ["006", "012"]
---

# 018: Steady Hints

Dec 20, 2026 · @Marco Vermeulen

## Summary

The bottom panel's hints stop jumping. Today each hint is only as wide as its label, and the row
starts at the panel's left. When a label changes, every hint after it moves:

- **A, pause and resume.** A Pause becomes A Resume and back, so ◀ ▶ 10 s, ▲ ▼ 60 s, Y and B
  all move sideways.
- **Y, info and hide.** Y Info becomes Y Hide and back, so B moves.
- **B, playing and paused.** B Hide becomes B Back and back, so B's label changes width.

From now on each hint has a fixed place and width in the row. A hint is as wide as the widest
label it can show, and it keeps that width in all four rows of the bottom panel's hints. Pausing,
resuming, Y and anything else that changes a label never move a glyph or a label of the row, and
never change the row's width.

It needs `specs/006-playback-overlays.md` and `specs/012-natural-controls.md` implemented first.
The look follows `rules/design.md` and the tokens in `ui/theme.slint`.

This spec overrides:

- `specs/006-playback-overlays.md`: it amends FR-9 (each hint keeps its place and width, FR-1 to
  FR-3) and FR-20 (the hints' width is the steady row's, FR-4). It amends FR-22: the hints, too,
  never move (FR-2).
- `specs/012-natural-controls.md`: it amends FR-5 (the playing and paused hints share the same
  places, FR-1 to FR-3).

## Scope

**In scope**

- The places and widths of the hints in the bottom panel, playing and paused, with and without
  the info panel.
- How wide the bottom panel's hints count as for 006 FR-20.

**Out of scope**

- Which hints show, their order, glyphs and labels: they stay as 006 FR-9 and 012 FR-5 give them.
- The look of a glyph or a label: its shape, size, fill, type and colour.
- The browse screen's hint bar and the quit dialog's hints. Their rows change with the focus and
  stay as they are.
- Any other overlay: the Back button, the paused glyph, the chips, the scrubber, the info panel
  and the volume pill.
- Any animation.

## Terms

- **Hint rows:** the four rows of hints the bottom panel can show: paused, paused with the info
  panel, playing, and playing with the info panel (006 FR-9, 012 FR-5).
- **Slot:** the place of one hint in the hint rows, counted from the left. All four rows have the
  same five slots, holding A, ◀ ▶, ▲ ▼, Y and B.
- **Widest label of a slot:** the widest of the labels its slot shows in the four hint rows, as
  drawn: Resume or Pause for A, Info or Hide for Y, Hide or Back for B.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Slot width | Amends 006 FR-9 and 012 FR-5: each slot is as wide as its glyph, `glyph-label-gap` and the widest label of the slot. Slots lie `hint-gap` apart, starting at the panel's inner left edge as today. |
| FR-2 | Steady | Each glyph and each label sits in the same place in all four hint rows, at every display profile and with any picture. Pausing, resuming, Y, B and a seek never move a glyph or a label of the row, and never change the row's width. Amends 006 FR-22: the hints are part of what never moves. |
| FR-3 | Label | A label starts `glyph-label-gap` after its glyph, as today. A label narrower than the widest label of its slot leaves the rest of the slot empty after it. |
| FR-4 | Fit | Amends 006 FR-20: the hints fit whole when the row, with every slot at its width of FR-1, fits between the frame's left and right less the panel's padding. The same width counts in all four hint rows. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| A slot whose label never changes (◀ ▶ 10 s, ▲ ▼ 60 s) | As wide as today. |
| Two labels of a slot equally wide | The slot is as wide as either. |
| A wider display profile | Every slot scales with the type, as today; FR-2 holds at every profile. |
| A picture too narrow for the hints, such as portrait video | The frame is placed by the window as 006 FR-20 says, with the width of FR-4. This may happen with a picture a few pixels wider than before. |
| The idle hide (006 FR-15) and the wake (006 FR-16) | The row shows again with every hint where it was. |
| A playing OSD that times out and shows again (012 FR-3) | The row shows again with every hint where it was. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Render cost | 006 NFR-1 still holds, with the playing and paused OSD. |
| NFR-2 | UI check | 012 NFR-2 still holds: `cargo xtask ui-check` takes under 75 s on a warm build, and `cargo xtask ui-evidence` finishes all 10 profiles within 6 minutes. |

## UI tests

These tests use the harness, profiles, test library, states, steps and fit rules of 003, 005,
006, 007, 012 and 015 without changes. This spec adds no state and no step. Every state that
shows the bottom panel is drawn again: its hints are where FR-1 places them.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-23 | A | At every profile, in the states `paused`, `paused-info`, `playing-osd` and `playing-osd-info`, each glyph and each label of the bottom panel's hints starts at the same place in all four. The row's width is the same in all four, and equals the hints' width used for 006 FR-20 (FR-2, FR-4). |
| UT-24 | A | 006's UT-6, UT-7 and UT-10, 012's UT-15 and UT-16, and 015's UT-22 still pass. A reference image changes only in the bottom panel's hint row. Each changed image is opened and justified as `rules/ui-testing.md`, RULE-005 requires. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/design.md`, RULE-103:** add at the end: 'A row of controls whose labels change while
  you watch, such as the bottom panel's hints, keeps every control in its place: each takes the
  width of the widest label it can show.'

The mockups in `docs/design/` need no new export: the gaps after the A, Y and B labels differ by a
few pixels at most. Where they differ, this spec wins (`docs/design/README.md`).

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-23 and UT-24 pass, and `cargo xtask ui-evidence` gives, at every profile, the screenshots of
  006, 007, 012 and 015, opened and recorded as `rules/ui-testing.md`, RULE-002 and RULE-003
  require. In the `pause`, `pause-info` and `resume` steps, the hints sit in the same places.
- The browse screen's reference images do not change.

**On a device** (verified by the owner)

- On the Legion Go 2, A to show the playing OSD, A to pause, A to resume, and Y to open and close
  the info panel while the bottom panel shows: no hint moves.

## Decisions

- **A slot per hint, each as wide as its own widest label.** Giving every hint the same width
  would leave wide gaps after short labels such as `10 s`, and would widen the row far more. A
  slot per hint keeps the row compact and still stops every jump (owner, 20 Dec 2026).
- **Labels stay left-aligned.** A label right after its glyph reads as one control. Centring a
  short label in its slot would set it apart from its glyph. The cost is a few pixels of extra
  space after Pause, after Info or Hide, and after Hide or Back.
- **The row's place stays.** The row still starts at the panel's left, so a short row leaves its
  room on the right, as today.
- **The browse hint bar stays as it is.** Its rows change with the focus, not while you watch one
  thing, and their hints differ from row to row, so there are no fixed slots to keep.
- **One width for the fit.** All four rows are now equally wide, so 006 FR-20 measures that one
  width, whichever row shows. A frame placed by the window never changes on pause, resume or Y
  (006 FR-22).
