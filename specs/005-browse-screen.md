---
id: "005"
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
`specs/004-library-grouping.md`, which must be implemented first.

The look follows `rules/design.md` and the tokens in `ui/theme.slint`.
`docs/design/browse-series.png` and `docs/design/browse-episodes.png` show the screen; where a
picture and this spec disagree, this spec wins.

This replaces FR-4 to FR-7, FR-12 and FR-13 of `specs/001-steel-thread.md`, and the list columns
of its Controls by screen table. It also replaces 001's FR-3 sentences on which row has focus,
its User flow steps 2, 3 and 5, and its Errors and edge cases rows 'Folder holds no video files'
and 'File fails to play'. Playback, and the controls during playback, are unchanged.

## Scope

**In scope**

- The browse screen's layout: header, series row, selected series, season pills, episode grid and
  hint bar.
- The focus model across the series row, the pills and the grid, with gamepad, keyboard and touch.
- Where the focus lands after playback stops or an episode ends.
- The scanning and empty-folder messages, and the error banner, in the new look.
- Building the browse screen only from `Theme` (`rules/design.md`, RULE-001).

**Out of scope**

- The OSD and the info panel (`specs/006-playback-overlays.md`).
- Artwork, watch progress, sorting options and search.
- Any animation beyond focus changes, the scroll that keeps the focus in view, and the pills' move
  to and from the series name's line, which runs with that scroll over `focus-duration`
  (`rules/design.md`, RULE-201).

## Layout

Top to bottom, inside `Theme.page-x` and `Theme.page-y`:

1. **Header:** on the left, the wordmark: a four-point star icon and "Shuriken", in the control
   role. On the right, in caption: the media folder, with the home folder shown as `~`, then
   ` · <n> series` once a scan has finished, and nothing after the folder while scanning. 001's
   messages show the folder in the same `~` form.
2. **Series row:** one tile per series, `tiles-per-row` across, in a row that scrolls sideways.
   A tile is 2:3, filled with the series' tint (004 FR-7), with its name (headline, at most three
   lines, then elided) above its short meta (004 FR-6, caption) at the bottom left
   (`rules/design.md`, RULE-102).
3. **Selected series:** its name in display, then its meta line (004 FR-6) in body.
4. **Season pills:** one pill per season, in season order, shown only when the series has more
   than one season.
5. **Episode grid:** `episode-columns` cards across, `card-height` tall, scrolling vertically. A
   card holds its overline top left (004 FR-5, caption strong), and its title (headline, at most
   two lines, then elided) above its meta line (004 FR-6, caption) at the bottom left. The focused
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
| FR-3 | Move | Left and Right move one item within the series row, the pills, or the current grid row. Up and Down move one row within the grid, keeping the column, or to the last card when the row below is shorter. Focus stops at the ends of every row and column, and never wraps. On the browse screen the left stick moves the focus in all four directions, as the D-pad does; during playback it still does nothing. On a diagonal, only the direction pushed farther counts. It auto-repeats as in `rules/ui.md`, RULE-102, and a change of direction starts the repeat again. Up and Down use the focused card's own column; a column left behind by moving to a shorter row's last card is not remembered. |
| FR-4 | Between zones | Down from the series row goes to the selected pill, or to the grid when there are no pills. Down from the pills goes to the grid. Up from the grid's top row goes to the selected pill, or to the series row when there are no pills. Up from the pills goes to the selected series tile. Up from the series row and Down from the grid's last row have no effect. |
| FR-5 | Entering the grid | Entering the grid focuses the card last focused in the selected season, or its first card if none has been focused since the season was selected. |
| FR-6 | Page | LB / RB move one page: `tiles-per-row` tiles in the series row, or the number of fully visible grid rows in the grid, keeping the column. They have no effect on the pills. Moves and pages always use the tiles, grid rows and columns actually on screen in the layout used while the grid has focus, from startup on and whenever they change, including when the error banner shows or hides. A page that would pass the first or last row stops on that row, in the same column, or on its last card when the row is shorter. |
| FR-7 | Confirm | A on a series tile or a pill moves the focus into the grid (FR-5). A on a card plays that episode. |
| FR-8 | Back | B in the grid or the pills moves the focus to the selected series tile. B in the series row has no effect. |
| FR-9 | Touch | A tap on a tile selects and focuses that series; a tap on a pill selects and focuses that season; a tap on a card plays it; a tap on the selected series' name moves the focus to its tile, as B does. Dragging the series row sideways, or the grid up and down, scrolls it without moving the focus. When a drag ends with the focused item off screen, the focus moves to the visible item nearest the middle of that zone, as 001 FR-5 did for the list. In the grid, the item nearest the middle is in the middle visible row (the upper one when two tie), in the focused card's column, or that row's last card when it is shorter. In the series row, it is the left of the two middle tiles. |
| FR-10 | Return | Back from playback returns to the browse screen with the played episode focused in the grid, and its series and season selected. |
| FR-11 | End | When an episode ends, the browse screen returns with the next episode in the same season focused. After the season's last episode, the focus stays on it. |
| FR-12 | Hints | Series row: A Episodes, LB RB Page, Start Quit. Pills: A Episodes, B Back. Grid: A Play, LB RB Page, B Back. |
| FR-13 | Messages | While scanning, and when a scan finds no videos, the page shows only the header and 001's message, centred, in body and `text-secondary`. The error banner of 001 is an `error` fill directly above the hint bar, as tall as the hint bar, with caption text in `text`. It takes its height from the grid, so fewer grid rows show (FR-6). |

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
| Tap | Select the series | Select the season; the series name: to the selected series | Play; the series name: to the selected series |
| Double tap | No effect | No effect | No effect |

The gamepad and keyboard columns of `rules/ui.md`, RULE-002 are unchanged, except that the left
stick now also moves sideways on the browse screen (FR-3). Controls during playback stay as in 001.

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| A series with one season | No pills. Down and Up move between the series row and the grid directly. |
| Fewer series than `tiles-per-row` | Tiles keep their size and sit at the left. |
| A season with fewer cards than `episode-columns` | Cards keep their size and sit at the left. |
| A very long series or episode name | Elided after its line limit (`rules/design.md`, RULE-103); the type never shrinks. |
| The played file fails | 001's behaviour: back to the browse screen with the error banner, the failed episode focused. |
| A scan finds no videos | FR-13's message; no zone has focus, and every move has no effect. |
| More pills than fit on their line | The pills stay on one line, which scrolls sideways so the focused pill is always fully visible. With the grid focused, the series name elides first, leaving room for at least three pills. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Responsiveness | Press X, move the focus through a 500-file library for 60 s, and press X again: the second `snapshot` line shows `ui_ticks/s` of 100 or more. |
| NFR-2 | Startup | 001 NFR-6 still holds: the finished browse screen shows within `list_ready_ms` under 1000 for a 500-file folder. |

## Changes to other documents

Made in the same change as the implementation:

- **`README.md`:** in Controls, "Move through the list" becomes "Move between series, seasons and
  episodes", with the touch cell "Drag the series row or the episodes, tap a series or season";
  "Jump a page" stays; "Play the selected file" becomes "Play the selected episode", with the touch
  cell "Tap an episode"; and "Back to the list" becomes "Back to the series, or out of playback",
  with the touch cell "Back button, or tap the series name".
  Add to What it does:
  "**Groups your library.** Folders become series and seasons, and episode numbers are read from
  file names, so a messy download folder looks like a tidy shelf."
- **`rules/ui.md`:** RULE-001's "scrolling and choosing in the list" becomes "scrolling and choosing
  on the browse screen". RULE-002's rows "Move (list)" and "Page (list)" become "Move (browse)" and
  "Page (browse)", and in its touch column "Drag the list" becomes "Drag the series row or the
  episodes, tap a series or season" and "Tap a file" becomes "Tap an episode". RULE-003's "In the
  list, exactly one row has visible focus" becomes "On the browse screen, exactly one item has
  visible focus".
- **`rules/ui.md`:** RULE-102 covers both stick directions; on a diagonal the one pushed farther
  wins.
- **`rules/design.md`:** narrow the `ui/app.slint` waiver to the playback overlays, or remove it if
  `specs/006-playback-overlays.md` is already implemented.

## Acceptance criteria

**Automated** (`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`)

- Every cell of Controls by screen has a test through `App::handle`, including each zone's ends,
  the one-season case and the empty library.
- FR-2's selection rules, FR-5's remembered card and FR-6's paging have tests.
- FR-10 and FR-11 have tests, including the last episode of a season.
- FR-6 has tests that moves and pages follow the grid's column count and its visible rows,
  including when the error banner shows.
- Every touch case of FR-9 has a test, in each zone: which item a tap selects, focuses or plays,
  that a drag scrolls without moving the focus, and where the focus lands when a drag ends.
- `rules/design.md`'s Quality Gates find no literal in any part of the UI that draws the browse
  screen.

**On a device** (verified by the owner)

- The screen matches `docs/design/browse-series.png` and `docs/design/browse-episodes.png` at
  1280×800, matches them scaled by `Theme.scale` at 1920×1200. At 1920×1080, while the series row
  has focus, it shows the header, the series row, the selected series, the pills, one full card row
  and the hint bar without overlap or clipping.
- Every control works with a gamepad, a keyboard and touch.
- NFR-1 and NFR-2 hold in the session report.

## Decisions

- **The selected series follows the focus.** Moving across the row updates the page without a
  confirm, as on Apple TV, so A is free to mean "go to the episodes".
- **Three zones, not a free grid.** Up and Down move between whole zones, so the focus is always
  predictable from a controller, and B always has one place to return to.
- **The core owns scroll and focus.** As in 001, the core decides which items are on screen and
  which has focus; Slint only draws them (`rules/architecture.md`, RULE-003).
- **The UI scrolls the pill line.** Only the UI knows how wide each pill is, so it scrolls the
  pill line to keep the selected pill fully visible. The core still decides which pill has focus
  and which season is selected, and still scrolls the series row and the grid. Assumption: pills
  are never dragged, so no focus rule depends on which pills are on screen.
- **A tie on the stick moves up or down.** When the left stick is pushed exactly as far sideways
  as up or down, it moves up or down. Assumption: an exact tie is rare, and up and down are the
  moves the stick made before this spec.
- **Only whole card rows show.** A card row that does not fit fully above the hint bar, or above
  the error banner while it shows, is not drawn and cannot be tapped, in either layout, as
  `docs/design/browse-series.png` shows. Assumption: a cut-off row reads as clutter, and a tap
  must never play a card the screen does not show.
