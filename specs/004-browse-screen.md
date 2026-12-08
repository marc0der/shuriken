---
id: "004"
title: "Browse Screen"
status: draft
created: 2026-12-08
amends: ["001"]
---

# 004: Browse Screen

Dec 8, 2026 · @Marco Vermeulen

## Summary

The flat file list becomes Shuriken's real browse screen: a dark, Apple TV-like page where you
pick a series, a season and an episode on one screen. It shows the grouped library of
`specs/003-library-grouping.md`, which must be implemented first.

The look follows `rules/design.md` and the tokens in `ui/theme.slint`. `docs/design/browse-series.png`
and `docs/design/browse-episodes.png` show the screen; where a picture and this spec disagree,
this spec wins.

This replaces FR-4 to FR-7, FR-12 and FR-13 of `specs/001-steel-thread.md`, and the list columns
of its Controls by screen table. Playback, and the controls during playback, are unchanged.

## Scope

**In scope**

- The browse screen's layout: header, series row, selected series, season pills, episode grid and
  hint bar.
- The focus model across the series row, the pills and the grid, with gamepad, keyboard and touch.
- Where the focus lands after playback stops or an episode ends.
- The scanning and empty-folder messages, and the error banner, in the new look.
- Moving the browse parts of `ui/app.slint` onto `Theme` (`rules/design.md`, RULE-001).

**Out of scope**

- The OSD and the info panel (`specs/005-playback-overlays.md`).
- Artwork, watch progress, sorting options and search.
- Any animation beyond focus changes and the scroll that keeps the focus in view
  (`rules/design.md`, RULE-201).

## Layout

Top to bottom, inside `Theme.page-x` and `Theme.page-y`:

1. **Header:** on the left, the wordmark: a four-point star icon and "Shuriken", in the control
   role. On the right, in caption: the media folder, with the home folder shown as `~`, then
   ` · <n> series`.
2. **Series row:** one tile per series, `tiles-per-row` across, in a row that scrolls sideways.
   A tile is 2:3, filled with the series' tint (003 FR-7), with its name (headline, at most three
   lines, then elided) above its short meta (003 FR-6, caption) at the bottom left
   (`rules/design.md`, RULE-102).
3. **Selected series:** its name in display, then its meta line (003 FR-6) in body.
4. **Season pills:** one pill per season, in season order, shown only when the series has more
   than one season.
5. **Episode grid:** `episode-columns` cards across, `card-height` tall, scrolling vertically. A
   card holds its overline top left (003 FR-5, caption strong), and its title (headline, at most
   two lines, then elided) above its meta line (003 FR-6, caption) at the bottom left. The focused
   card also shows a play icon top right.
6. **Hint bar:** along the bottom (`rules/design.md`, RULE-104). While the grid has focus, the
   focused episode's position in its season (`5 of 28`) shows at the bottom left.

While the grid has focus, the page scrolls so the series row is off screen and the selected series'
name and meta line sit under the header, with the pills to their right on the same line. When the
focus returns to the pills or the series row, the page scrolls back.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Zones | Three zones hold focus: the series row, the season pills and the episode grid. Exactly one item on screen has focus (`rules/ui.md`, RULE-003). After a scan finds videos, the first series tile has focus. |
| FR-2 | Selection | The selected series is the one whose tile last had focus. Moving across the row changes the selected series, its pills and its grid at once, with no confirm. The selected season is the series' first season whenever the series changes, and otherwise the one whose pill last had focus, which also changes the grid at once. An unfocused selected pill uses `surface-raised`; other unfocused pills are transparent with `text-secondary` text. |
| FR-3 | Move | Left and Right move one item within the series row, the pills, or the current grid row. Up and Down move one row within the grid, keeping the column, or to the last card when the row below is shorter. Focus stops at the ends of every row and column, and never wraps. The left stick acts as the D-pad, with 001's auto-repeat (`rules/ui.md`, RULE-102). |
| FR-4 | Between zones | Down from the series row goes to the selected pill, or to the grid when there are no pills. Down from the pills goes to the grid. Up from the grid's top row goes to the selected pill, or to the series row when there are no pills. Up from the pills goes to the selected series tile. Up from the series row and Down from the grid's last row have no effect. |
| FR-5 | Entering the grid | Entering the grid focuses the card last focused in the selected season, or its first card if none has been focused since the season was selected. |
| FR-6 | Page | LB / RB move one page: `tiles-per-row` tiles in the series row, or the number of fully visible grid rows in the grid, keeping the column. They have no effect on the pills. The number of visible tiles and rows is sent from the UI to the core when the window size changes, as 001 does for the list. |
| FR-7 | Confirm | A on a series tile or a pill moves the focus into the grid (FR-5). A on a card plays that episode. |
| FR-8 | Back | B in the grid or the pills moves the focus to the selected series tile. B in the series row has no effect. |
| FR-9 | Touch | A tap on a tile selects and focuses that series; a tap on a pill selects and focuses that season; a tap on a card plays it. Dragging the series row sideways, or the grid up and down, scrolls it without moving the focus. When a drag ends with the focused item off screen, the focus moves to the visible item nearest the middle of that zone, as 001 FR-5 did for the list. |
| FR-10 | Return | Back from playback returns to the browse screen with the played episode focused in the grid, and its series and season selected. |
| FR-11 | End | When an episode ends, the browse screen returns with the next episode in the same season focused. After the season's last episode, the focus stays on it. |
| FR-12 | Hints | Series row: A Select, LB RB Page, Start Quit. Pills: A Select, B Back. Grid: A Play, LB RB Page, B Back. |
| FR-13 | Messages | While scanning, and when a scan finds no videos, the page shows only the header and 001's message, centred, in body and `text-secondary`. The error banner of 001 is an `error` fill along the bottom with caption text in `text`. |

### Controls by screen

| Control | Series row | Pills | Grid |
| --- | --- | --- | --- |
| D-pad / arrows Left, Right | Previous / next series | Previous / next season | Previous / next card |
| D-pad / arrows Up | No effect | To the selected series | Up a row, or out to the pills or series row |
| D-pad / arrows Down | To the pills, or the grid | To the grid | Down a row |
| Left stick | As the D-pad | As the D-pad | As the D-pad |
| LB / RB, Page Up / Page Down | A page of tiles | No effect | A page of rows |
| A, Enter, Space | Into the grid | Into the grid | Play |
| B, Esc, Backspace | No effect | To the selected series | To the selected series |
| Y, y | No effect | No effect | No effect |
| X, x | Snapshot | Snapshot | Snapshot |
| Start, q | Quit | Quit | Quit |
| Tap | Select the series | Select the season | Play |
| Double tap | No effect | No effect | No effect |

The device mapping of `rules/ui.md`, RULE-002 is unchanged: only what the actions do on the browse
screen changes. Controls during playback stay as in 001.

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| A series with one season | No pills. Down and Up move between the series row and the grid directly. |
| Fewer series than `tiles-per-row` | Tiles keep their size and sit at the left. |
| A season with fewer cards than `episode-columns` | Cards keep their size and sit at the left. |
| A very long series or episode name | Elided after its line limit (`rules/design.md`, RULE-103); the type never shrinks. |
| The played file fails | 001's behaviour: back to the browse screen with the error banner, the failed episode focused. |
| A scan finds no videos | FR-13's message; no zone has focus, and every move has no effect. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Responsiveness | Browsing a 500-file library keeps `ui_ticks/s` at 100 or more, and every move shows its new focus on the next frame. |
| NFR-2 | Startup | 001 NFR-6 still holds: the finished browse screen shows within `list_ready_ms` under 1000 for a 500-file folder. |

## Changes to other documents

Made in the same change as the implementation:

- **`specs/001-steel-thread.md`:** mark FR-4 to FR-7, FR-12 and FR-13, and the list column of
  Controls by screen, as replaced by this spec.
- **`README.md`:** in Controls, "Move through the list" becomes "Move between series, seasons and
  episodes", with the touch cell "Drag the series row or the episodes, tap a series or season";
  "Jump a page" stays; "Play the selected file" becomes "Play the selected episode", with the touch
  cell "Tap an episode"; and "Back to the list" becomes "Back to the series, or out of playback".
  Add to What it does:
  "**Groups your library.** Folders become series and seasons, and episode numbers are read from
  file names, so a messy download folder looks like a tidy shelf."
- **`rules/ui.md`:** RULE-001's "scrolling and choosing in the list" becomes "scrolling and
  choosing on the browse screen". RULE-002's rows "Move (list)" and "Page (list)" become
  "Move (browse)" and "Page (browse)", and in its touch column "Drag the list" becomes "Drag the
  series row or the episodes" and "Tap a file" becomes "Tap an episode". RULE-003's "In the list,
  exactly one row has visible focus" becomes "On the browse screen, exactly one item has visible
  focus".
- **`rules/design.md`:** narrow the `ui/app.slint` waiver to the playback overlays, or remove it if
  `specs/005-playback-overlays.md` is already implemented.

## Acceptance criteria

**Automated** (`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`)

- Every cell of Controls by screen has a test through `App::handle`, including each zone's ends,
  the one-season case and the empty library.
- FR-2's selection rules, FR-5's remembered card and FR-6's paging have tests.
- FR-10 and FR-11 have tests, including the last episode of a season.
- The touch cases of FR-9 have tests through the same gesture path as 001's list.
- `rules/design.md`'s Quality Gates checks pass for every browse part of `ui/app.slint`.

**On a device** (verified by the owner)

- The screen matches `docs/design/browse-series.png` and `docs/design/browse-episodes.png` at
  1280×800, and keeps the same proportions at 1920×1080 and 1920×1200.
- Every control works with a gamepad, a keyboard and touch.
- NFR-1 and NFR-2 hold in the session report.

## Decisions

- **The selected series follows the focus.** Moving across the row updates the page without a
  confirm, as on Apple TV, so A is free to mean "go to the episodes".
- **Three zones, not a free grid.** Up and Down move between whole zones, so the focus is always
  predictable from a controller, and B always has one place to return to.
- **The core owns scroll and focus.** As in 001, the core decides which items are on screen and
  which has focus; Slint only draws them (`rules/architecture.md`, RULE-003).
