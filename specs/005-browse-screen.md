---
id: "005"
title: "Browse Screen"
status: implemented
created: 2026-12-08
amends: ["001", "003"]
---

# 005: Browse Screen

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

It also sizes the screen from the physical screen at every display profile of
`specs/003-ui-test-harness.md`, and replaces 003's steel-thread tests ST-1, ST-2 and HT-4 with the
browse screen's own UI tests. For those, it amends 003's FR-3 test library and FR-8 touch-target
threshold, and replaces 003's FR-14 steel-thread steps and FR-15's way of taking a step (UI tests).

## Scope

**In scope**

- The browse screen's layout: header, series row, selected series, season pills, episode grid and
  hint bar.
- The focus model across the series row, the pills and the grid, with gamepad, keyboard and touch.
- Where the focus lands after playback stops or an episode ends.
- The scanning and empty-folder messages, and the error banner, in the new look.
- Building the browse screen only from `Theme` (`rules/design.md`, RULE-001).
- Sizing from the physical screen, so every display profile shows the same layout.
- The browse screen's Layer A and Layer B tests, and the Layer B changes they need.

**Out of scope**

- The OSD and the info panel (`specs/006-playback-overlays.md`).
- Artwork, watch progress, sorting options and search.
- Any animation beyond focus changes, the scroll that keeps the focus in view, and the pills' move
  to and from the series name's line, which runs with that scroll over `focus-duration`
  (`rules/design.md`, RULE-201).

## Layout

Every size is the 1280×800 reference of `rules/design.md` scaled to the screen's height (FR-14),
so profiles of the same aspect ratio show the same layout, in the same proportions as the mockups.

Top to bottom, inside `Theme.page-x` and `Theme.page-y`:

1. **Header:** on the left, the wordmark: a four-point star icon and "Shuriken", in the control
   role. On the right, in caption: the media folder, with the home folder shown as `~`, then
   ` · <n> series` once a scan has finished, and nothing after the folder while scanning. 001's
   messages show the folder in the same `~` form. When the line runs out of room, the folder is
   cut short with "…" at its end; ` · <n> series` always shows whole.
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
| FR-6 | Page | LB / RB move one page: `tiles-per-row` tiles in the series row, or the number of fully visible grid rows in the grid, keeping the column. They have no effect on the pills. Pages in the series row move `tiles-per-row` tiles; moves and pages in the grid use the columns and fully visible rows of the layout used while the grid has focus, from startup on and whenever they change, including when the error banner shows or hides. A page that would pass the first or last row stops on that row, in the same column, or on its last card when the row is shorter. |
| FR-7 | Confirm | A on a series tile or a pill moves the focus into the grid (FR-5). A on a card plays that episode. |
| FR-8 | Back | B in the grid or the pills moves the focus to the selected series tile. B in the series row has no effect. |
| FR-9 | Touch | A tap on a tile selects and focuses that series; a tap on a pill selects and focuses that season; a tap on a card plays it; a tap on the selected series' name moves the focus to its tile, as B does. Dragging the series row sideways, or the grid up and down, scrolls it without moving the focus. When a drag ends with the focused item off screen, the focus moves to the visible item nearest the middle of that zone, as 001 FR-5 did for the list. In the grid, the item nearest the middle is in the middle visible row (the upper one when two tie), in the focused card's column, or that row's last card when it is shorter. In the series row, it is the left of the two middle tiles. |
| FR-10 | Return | Back from playback returns to the browse screen with the played episode focused in the grid, and its series and season selected. |
| FR-11 | End | When an episode ends, the browse screen returns with the next episode in the same season focused. After the season's last episode, the focus stays on it. |
| FR-12 | Hints | Series row: A Episodes, LB RB Page, Start Quit. Pills: A Episodes, B Back. Grid: A Play, LB RB Page, B Back. |
| FR-13 | Messages | While scanning, and when a scan finds no videos, the page shows only the header and 001's message, centred, in body and `text-secondary`. The error banner of 001 is an `error` fill directly above the hint bar, as tall as the hint bar, with caption text in `text`. It takes its height from the grid, so fewer grid rows show (FR-6). |
| FR-14 | Sizing | `Theme.scale` is the window's height in logical pixels divided by 800, with no lower or upper bound, so every size is the 1280×800 reference scaled to the screen's physical height. Heights, type, gaps and radii are the reference scaled to the screen's height. Tile and card widths share the width inside `page-x` (`rules/design.md`, RULE-102), so a 16:9 screen shows the same items as a 16:10 one with tiles about 14 % larger. While the error banner shows on a 16:9 screen, the layout used while the series row has focus may show no card row. |
| FR-15 | Text | Wrapped text breaks only between words. A name holding a word too wide for its line is drawn on one line and ends in "…", so no word is ever split across lines. Tile names wrap to at most three lines and card titles to at most two, then end in "…"; the selected series' name and every meta line take one line and end in "…" when too long. A word is the text between two places where Unicode's line-breaking rules (UAX #14) allow a break, so Japanese text may wrap between kana or kanji. UT-2 uses the same definition. |
| FR-16 | Test redraw | When `SHURIKEN_TEST_REDRAW` is set, the key F12 makes Shuriken redraw its whole window and, after that frame, write a `redraw` report line with `count=<n>`. Without the variable, F12 does nothing. The `window` line gains `test_redraw=yes` or `test_redraw=no`. |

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
| Double tap | Two taps | Two taps | Two taps: the first plays the card |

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
| More pills than fit on their line | The pills stay on one line, which scrolls sideways so the focused pill is always fully visible. With the grid focused, the series name elides first, but keeps at least a third of the line; the pills take the rest and scroll as above. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Responsiveness | Press X, move the focus through a 500-file library for 60 s, and press X again: the second `snapshot` line shows `ui_ticks/s` of 100 or more. |
| NFR-2 | Startup | 001 NFR-6 still holds: the finished browse screen shows within `list_ready_ms` under 1000 for a 500-file folder. |
| NFR-3 | UI evidence | 003 NFR-1 still holds with this spec's steps: `cargo xtask ui-evidence` finishes all 10 profiles within 3 minutes. |

## UI tests

The browse screen replaces the list that `specs/003-ui-test-harness.md`'s steel thread was built
on. These tests replace 003's ST-1, ST-2 and HT-4, and use 003's harness, profiles and test
library unchanged except where this section overrides it.

### Overrides of 003

- **FR-8, touch target:** a touch target is at least 48 reference pixels in both directions, so
  the check compares against 48 × `Theme.scale` logical pixels, not 48 logical pixels
  (`rules/ui.md`, RULE-101).
- **FR-14, steel-thread steps:** the eight steps below replace `start`, `move-down`, `page-down`
  and `move-up`.
- **FR-15, taking a step:** a step sends its keys one per `xdotool key` call, with no wait between
  them. After the last key, or for `start` after the session report gains its `startup` line, it waits until Xwayland has freed its idle buffers (1.5 s), presses
  F12 (FR-16) and takes the screenshot once the session report gains the `redraw` line that this
  press caused. The screenshot shows
  the state after the step's keys, however many frames they drew. The 300 ms settle after the last
  key still holds, and the animations stay on.
- **FR-3, test library:** Pokémon's files move into twelve season folders, `Season 1` to
  `Season 12`: its two episodes stay in `Season 1`, and each other season holds one episode. So
  the library holds a series whose pills do not fit on one line. The order of the series does not
  change.
- **ST-1, ST-2 and HT-4** are replaced by UT-1 to UT-5 below.

### Steel-thread states and steps

Layer A draws these states from the test library through the testable core:

| State | What it shows |
| --- | --- |
| `series` | The series row with the first series focused, as after a scan. |
| `seasons` | Attack on Titan selected, its season pills focused. |
| `seasons-grid` | Attack on Titan's grid focused: the page scrolled, the series name under the header with its season pills beside it on the same line. |
| `many-seasons` | Pokémon selected, the pill of its last season focused, the pill line scrolled so that pill shows whole. |
| `long-season` | One Piece's 52-episode grid focused, one page down. |
| `last-page` | The last series, 葬送のフリーレン, focused: the series row shows Steins;Gate to 葬送のフリーレン, and the grid shows titles taken from Japanese file names. |
| `scanning` | The scanning message. |
| `empty` | The no-videos message after an empty scan. |
| `failed` | Attack on Titan's tile focused after one of its episodes failed to play, the error banner showing. |

Layer B's steps, in `xtask/ui-steps.txt`, replacing 003's:

| Step | Keys | Shows |
| --- | --- | --- |
| `start` | none | The `series` state. |
| `move-right` | Right | Akira selected: a one-card grid. |
| `to-seasons` | Right Right Down | Attack on Titan's season pills focused. |
| `into-grid` | Down | The grid focused, the page scrolled. |
| `back` | Escape | Attack on Titan's tile focused, the page scrolled back. |
| `to-long-season` | Page_Down Page_Down Right Return | One Piece's grid focused. |
| `page-down` | Page_Down | One Piece's grid a page further. |
| `to-last-page` | Escape Page_Down Page_Down | 葬送のフリーレン focused, Steins;Gate to 葬送のフリーレン on screen. |

The keys assume the series order of the test library; if it changes, the keys change with it so
that each step still shows what this table says.

### Fit rules

Every layout check of 003 FR-8 runs with these:

- **Must fit whole:** the hint glyphs and labels, ` · <n> series`, the grid position (`5 of 28`),
  card overlines, pill names (except in a pill cut by scrolling) and "Shuriken".
- **May end in "…", never split mid-word (FR-15):** tile names after three lines, card titles
  after two, meta lines, the media folder, and the selected series' name.
- **May be cut by scrolling:** tiles at the ends of the series row, and pills at the ends of the
  pill line. Card rows are never cut (Decisions, 'Only whole card rows show'). The focused item is never cut: the clipped check tests its rectangle grown by `Theme.focus-scale` and by `focus-shadow-blur` and `focus-shadow-y`.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-1 | A | Each state above, drawn at every profile of 003, passes every layout check with the fit rules above and matches its reference image at that profile. |
| UT-2 | A | A check finds a word split across two lines: it fails on a window built with a word broken mid-word, and passes on the same window with the word ending in "…". It runs on every wrapped text in UT-1. |
| UT-3 | A | The touch-target check fails on a tap area of 47 reference pixels and passes on one of 48, at `tv-1080` and at `deck-lcd`. |
| UT-4 | A | `Theme.scale` follows FR-14: the same state drawn at `deck-lcd` and `deck-oled` (1280×800 at scales 2.25 and 2.0833) gives the same picture, as do `legion-go-2` and `legion-go-s` (1920×1200 at 2.6667 and 2.9167), within `rules/ui-testing.md`, RULE-103's tolerance. |
| UT-5 | B | `cargo xtask ui-check` passes: at the default profile each step leaves a PNG of the profile's screen size, no two steps leave the same PNG, and the session report's `window` line holds the profile's size and scale. A stand-in test shows a step's screenshot is taken only after the buffer wait and the redraw request of the overridden FR-15. |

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
- **`rules/ui.md`:** RULE-006 becomes "Layout follows the window's physical size. Never hard-code a
  screen size, aspect ratio or scale; the OS scale factor changes only how sharp the screen is,
  never its layout, and the UI must read correctly at every display profile in
  `rules/ui-testing.md`." RULE-101 says its sizes are reference pixels at 1280×800, which scale with
  the screen (`rules/design.md`, RULE-002).
- **`rules/ui-testing.md`:** RULE-008 becomes: a Layer B step sends its keys one per `xdotool key`
  call, then waits `BUFFER_EXPIRY_TIME` (1.5 s), asks Shuriken to redraw through
  `SHURIKEN_TEST_REDRAW` and takes its screenshot of that frame; never shorten the wait or skip the
  redraw. Its edge case on keys that draw more than one frame is replaced by this.
- **`rules/ui-testing.md`:** Core Principle 2 becomes 'a screen must work at each target's resolution; its layout follows the physical size, never the scale factor'; RULE-102's second sentence becomes 'A screen that breaks at one profile and not at another of the same aspect ratio usually has a size that does not come from `Theme`'; the example's '(row height ignored the scale factor)' becomes '(row height did not come from `Theme`)'; remove the waiver for the list of `specs/001-steel-thread.md`.
- **`rules/design.md`:** narrow the `ui/app.slint` waiver to the playback overlays, or remove it if
  `specs/006-playback-overlays.md` is already implemented.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-1 to UT-5 pass, and `cargo xtask ui-evidence` gives, at every profile, one screenshot per step
  that shows what its row of the steps table says, opened and recorded as `rules/ui-testing.md`,
  RULE-002 and RULE-003 require.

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
- **Sized from the physical screen.** The design is drawn for a 1280×800 screen, and every profile
  shows it scaled to its height. Honouring the OS scale factor would show about three tiles across
  on a Legion Go 2 at 2.67× the mockups; sizing from the screen shows the mockups at 1.5×, and its
  extra resolution makes them sharper. The old `max(1.0, …)` lower bound is what squeezed the
  1280×800 layout into the 356 logical pixels of a Steam Deck at scale 2.25.
- **Minimums in reference pixels.** RULE-101's sizes are measured at the 1280×800 reference, so a
  touch target is 48 physical pixels on a Steam Deck (about 5.6 mm) and 72 on a Legion Go 2.
- **A redraw hook in every build.** Gamescope shows a stale frame when a key draws more than one,
  even with the animations off, so the harness cannot rely on waits alone. The hook is inert
  unless its variable is set, so the shipped and tested binaries are the same.
- **One wait per step, animations on.** Waiting once per step, then redrawing, keeps all 10
  profiles within 003's 3 minutes. Turning the animations off under test would not shorten the
  wait or remove the stale frames, and would make the evidence differ from the device.
- **Two profiles at a time.** `cargo xtask ui-evidence` runs two profiles side by side, each with
  its own Gamescope and folders (003 FR-16). Assumption: one profile at a time takes about 190 s
  with this spec's eight steps, as each step waits 1.5 s and a 4K screenshot takes more than a
  second, which would miss NFR-3.
- **Checks and references at every profile.** The browse screen is built for handhelds first, so
  003's single `tv-1080` steel thread is not enough (`rules/ui-testing.md`, RULE-007).
- **UT-4 compares the `scanning` state.** Its header and message take their places and sizes from
  `Theme` alone, so at two scale factors of one screen every glyph falls on the same physical
  pixel. Assumption: Slint rounds each measured text size up to a whole logical pixel, so text that
  a layout places by its measured size, such as the hint bar, can fall a physical pixel apart at
  two scale factors and miss `rules/ui-testing.md`, RULE-103's tolerance with nothing wrong in the
  sizing. UT-1 still draws every state at every profile.
- **The focused item is checked as it draws.** The clipped check scales the focused item's
  rectangle by `Theme.focus-scale` about its centre, then adds its shadow: that rectangle moved
  down by `focus-shadow-y` and widened by `focus-shadow-blur` on every side. Assumption: a drop
  shadow reaches no farther than its blur beyond its offset shape.
- **Only drawn elements are checked for clipping.** 003 FR-8's clipped check concerns an
  element's text or content. A layout draws nothing, and a touch area reaches past the shape it
  covers by design (`rules/design.md`, RULE-107), so the check skips both and still checks the
  elements a layout places. Assumption: a scrolled layout, such as the pill line, reaches past its
  parent while the pills it scrolls out of view are hidden.
- **Assumptions:** Shuriken's window always fills the screen, so a window too small to read never
  occurs. `cargo xtask ui-check` stays out of CI, as Gamescope cannot run on the hosted runners
  (no `udmabuf`). With FR-14, `tv-4k` and `tv-4k-2x` draw alike.
