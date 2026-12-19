---
id: "015"
title: "Steady Grid"
status: implemented
created: 2026-12-18
amends: ["005", "007"]
---

# 015: Steady Grid

Dec 18, 2026 · @Marco Vermeulen

## Summary

Moving across the series row no longer makes the episode grid jump. Today, when the newly
selected series' grid opens on a different row from the last one's, its cards first show
rows away from their place and then slide there for `focus-duration`. Coming from a series
whose next up was further down, they slide down over the series tiles, the series name and the
season pills; coming from one higher up, they slide up over the hint bar. The same happens when
a season changes in the pills. The fault came with 007 FR-10, which opens a grid on next up's
row, and became visible as more series were watched a few rows deep.

Two changes:

- **A new season shows at once.** When the grid comes to show another season, of the same or
  another series, its cards appear in their places in the next frame, with no slide. The pill
  line of a newly selected series also appears in its place at once. Scrolling within a season
  still slides as before.
- **Cards stay in the grid.** No card, and no part of one, ever draws outside the grid's area:
  never over the series row, the selected series' name and meta, the pills, the error banner or
  the hint bar.

It needs `specs/007-watch-progress.md` and `specs/012-natural-controls.md` implemented first.

This spec overrides:

- `specs/005-browse-screen.md`: it amends Out of scope, 'Any animation beyond focus changes, the
  scroll that keeps the focus in view, and the pills' move to and from the series name's line':
  that scroll animates only within one season and within one series' pills (FR-1, FR-3). It
  amends item 5 of its Layout, the episode grid: cards show only inside the grid area (FR-4). It
  amends its Fit rules: 'The focused item is never cut' (UI tests).
- `specs/007-watch-progress.md`: it amends FR-10: when a series with a next up becomes selected,
  its grid shows next up's row in the next frame, without scrolling to it (FR-1).

## Scope

**In scope**

- How the grid and the pill line show a newly selected series or season.
- The area the grid's cards may draw in, on every display profile and in both of 005's layouts:
  the series row or pills focused, and the grid focused.

**Out of scope**

- Which row a grid opens on, which card has focus, and every move, page and drag: they stay as
  005, 007 and 012 define them.
- The series row's sideways scroll, the page scroll between 005's two layouts, the pills' move to
  and from the series name's line, and the focus look's animations: they animate as before.
- Any new animation, such as a fade between seasons.

## Terms

- **Season change:** the grid comes to show a different season than in the frame before: another
  season of the same series, or any season of another series. Whatever causes it counts:
  Left, Right, LB or RB on the series row, Left or Right on the pills, the left stick, a tap on a tile or a
  pill, the end of a drag on the series row, a finished scan, or a return from playback (005
  FR-10, 007 FR-15).
- **Grid area:** the band across the window from half a `tile-gap` above the grid's top row down
  to the top of the error banner, or of the hint bar when no banner shows. It moves with the grid
  while the page scrolls between 005's two layouts.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Season change | Amends 007 FR-10: on a season change, the grid's cards show in the next frame in their places for the row the grid opens on, with no slide from where the cards of the previous season were. Their focus look animates as before. |
| FR-2 | Same season | Within one season, a scroll that keeps the focus in view, a page, a drag and the scroll of 012 FR-19 still slide the cards over `focus-duration` (005 Out of scope, `rules/design.md`, RULE-201). |
| FR-3 | Pills | When another series becomes selected, its pill line shows in the next frame with its selected pill in view (005, Errors and edge cases, 'More pills than fit on their line'), with no sideways slide from the previous series' pill line. Within one series, moving the focus or the selection along the pills still slides the line as before. |
| FR-4 | Grid area | Amends item 5 of 005's Layout: cards show only inside the grid area. Any part of a card outside it, with its focus scale and shadow, is not drawn, in every frame, during a slide too. No card is ever drawn over a series tile, the selected series' name or meta, a pill, the error banner or the hint bar. Taps are unchanged: they reach only the cards 005 FR-9 names. |
| FR-5 | At rest | Once no slide runs, the browse screen looks as before, except where FR-4 cuts the focused card's shadow at the top or bottom of the grid area, or its grown edge at the bottom (Errors and edge cases). |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| A season change during a slide in the old season | The slide stops, and the new season's cards show in their places at once (FR-1). |
| A season change to a season that opens on the same row | The cards show in their places at once, as on any season change. |
| A season change while the page scrolls between 005's layouts | The page scroll runs on, and the new season's cards move with it, inside the grid area. |
| A season change between a series with pills and one without | The grid's top moves by the pill line's room at once, with no slide, so no card shows over a pill (FR-1, FR-4). |
| The focused card in the bottom row, ending close to the grid area's bottom | Its shadow, and any part of the card grown by `focus-scale` past that edge, is cut there: the banner and the hint bar stay clear. |
| The focused card in the top row | It shows whole, with its focus scale: the grid area starts half a `tile-gap` above the row, more than its scale adds. |
| A layout that shows no card row (005 FR-14) | The grid area holds no card, and nothing of a card shows anywhere. |
| The same series selected again, as by a tap on its own tile | No season change: the grid stays as it was. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Responsiveness | 005 NFR-1 still holds: the second `snapshot` line shows `ui_ticks/s` of 100 or more. |
| NFR-2 | Animation | No animation is added or lengthened: every one still lasts at most 150 ms (`rules/ui.md`, RULE-201). |

## UI tests

These tests use the harness, profiles, test library, states and fit rules of 003, 005, 006, 007
and 012, unchanged except where this section adds to them. 005's fit rule 'The focused item is
never cut' changes for episode cards. Against the grid area, a focused card is grown by
`Theme.focus-scale` alone, so its shadow may be cut at the grid area's top and bottom, and its
grown edge at the bottom. Against the window it is grown as before. The Layer A tests hold Slint's clock
still after the change and step it to half of `focus-duration`, as 005's tests of the page
scroll do. The test library gains progress where it needs it, so that two neighbouring series
open their grids on different rows. UT-19's pill case and UT-21 also scan, in their own tests
only, a series that sorts just after Pokémon. It has three seasons, the first of nine episodes,
with next up in its third row. This follows 007's `progress-no-overline`, which adds its short
films the same way. The test library's file list does not change.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-19 | A | At every profile, halfway through `focus-duration` after Right and after Left on the series row between two series whose grids open on different rows, in both directions: every card is in its final place, no drawn part of a card lies outside the grid area, and the selected series' name, meta and pills are in their final places. The same holds after Right in the pills, after a tap on a tile, and after Right and Left on the series row between a series with pills and one without. |
| UT-20 | A | At every profile, halfway through `focus-duration` after Down from a grid's bottom row and after LB or RB in a grid of more rows than show: the cards are between their old and new places (FR-2), and no drawn part of a card lies outside the grid area. |
| UT-21 | A | Halfway through `focus-duration` after Right on the series row from a series with several seasons and its pill line scrolled, to another with several seasons: the new pill line is in its final place (FR-3). |
| UT-22 | A | 012's UT-15 and 007's UT-13 still pass. A reference image changes only where FR-4 cuts the focused card's shadow or grown edge, and each changed image is opened and justified as `rules/ui-testing.md`, RULE-005 requires. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/design.md`, RULE-201:** becomes: 'Focus changes and the scroll that keeps the focus in
  view animate over `focus-duration` with `ease-out`, and the action they follow takes effect at
  once (`rules/ui.md`, RULE-201). A scroll slides only items that stay in the same list: a new
  series' or season's items show in their places at once. A sliding item never draws outside its
  zone.'

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-19 to UT-22 pass, and `cargo xtask ui-evidence` gives, at every profile, the screenshots of
  005, 007 and 012, opened and recorded as `rules/ui-testing.md`, RULE-002 and RULE-003 require.
- Each cause of a season change in Terms is tested, in the core or in Layer A, to show the new
  season at once, and the same series selected again to change nothing.

**On a device** (verified by the owner)

- On the Legion Go 2, moving Left and Right along the series row between series watched to
  different depths: the grid shows each series' cards in place at once, and no card ever flashes
  over the tiles, the name or the pills, or over the hint bar.
- The same when moving along the pills of a series with several seasons.
- Down past the grid's bottom row, LB and RB, and Left and Right across rows still slide the
  grid, and the slide never shows cards over the name, the pills or the hint bar.

## Decisions

- **Show at once, slide only within a season.** A slide tells you how far you moved in a list.
  Across a season change the old and new cards have nothing in common, so a slide only shows the
  new cards somewhere they never belong. Showing them at once matches 005 FR-2, which already
  said a series change changes its grid 'at once'.
- **Clip as well.** Showing at once ends this fault, but the grid was never kept inside its area,
  so a slide within a season could already draw a row under the hint bar. The grid area makes
  that impossible whatever moves the cards next (owner, 18 Dec 2026).
- **Room for the focus look at the top only.** The top edge sits half a `tile-gap` above the top
  row, more than the 3 % that `focus-scale` adds to a card's height, and less than the gap to the
  pills or the meta above, so the top row's focused card stays whole and nothing above is
  covered. At the bottom the banner and the hint bar matter more than the shadow, so the area
  stops at their top (owner, 18 Dec 2026).
- **The pills too.** The pill line has the same fault on a smaller scale: a new series' pills
  slid sideways from the old series' scroll position. It is fixed the same way, in the same
  change (owner, 18 Dec 2026).
- **Proven in Layer A.** Layer B screenshots are taken once every animation has finished, so they
  cannot see a slide. Layer A holds Slint's clock still and looks halfway through, as 005's page
  scroll test does. The device confirms how it feels (owner, 18 Dec 2026).
- **The grid's top moves at once too.** Until now the grid's top slid over `focus-duration`
  whenever it moved, also when a newly selected series brought or took away the pill line, so its
  cards started over the pills. The grid's top now slides only with the page scroll between 005's
  two layouts. Assumption: 'in their places' in FR-1 means the grid's top as well as the row it
  opens on.
- **The cut is proven by structure.** Layer A reads places from the element tree, not from
  pixels. UT-19 and UT-20 show that every card lies inside the grid area, that the grid area
  cuts what it holds, and that it overlaps no series tile, name, meta, pill, banner or hint bar.
  Assumption: Slint draws no part of an item outside an area that cuts it.
- **A new series' pills start fresh.** When a tap on a tile takes the focus from a pill, the new
  series' pills show without the focus look at once: no focus look fades on a pill that never had
  it. The focus looks of the tiles and the cards animate as before (FR-1). Assumption: FR-3 asks
  nothing of the pills' focus look, and a fading focus on a new series' pill reads as a fault.
