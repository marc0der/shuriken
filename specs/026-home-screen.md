---
id: "026"
title: "Home Screen"
status: implemented
created: 2026-12-25
amends: ["003", "005", "006", "007", "012", "015", "016", "019", "020", "022", "025"]
---

# 026: Home Screen

Dec 25, 2026 · @Marco Vermeulen

## Summary

`specs/025-library-shelves.md` reads the library as shelves of series and films, but still shows
every shelf's items in the one series row of `specs/005-browse-screen.md`. This spec gives the
shelves their screen. The browse screen becomes two screens:

- **A home screen of rows.** A `Continue watching` row, then one row per shelf, each under its
  heading, with Up and Down moving between rows and Left and Right along them. A library of one
  shelf shows it as a grid of tiles instead of one long row.
- **A series page.** A on a series tile opens a screen of its own with the series' name, its
  season pills and its episode grid, opened on next up. B goes back to the home screen.
- **Continue watching.** The series under way and the unfinished films, newest first. A on one
  of its tiles plays at once.
- **Film tiles.** A film plays from its tile, and its tile shows its year, a progress bar and a
  check.

On the owner's Legion Go 2, `~/Videos` holds 10 anime series, 18 TV series and 20 anime films
(25 Dec 2026). Today the series row shows them as 48 tiles one after another. With this spec the
home screen shows the rows Continue watching, `Anime`, `Anime Movies` and `TV Shows`.

The test library moves into the shelf folders `Anime/`, `Films/` and `TV Shows/`, so the UI
tests see a library of rows, and the demo library follows it. The demo library moves out of the
owner's Videos folder, to `~/.cache/shuriken-demo`, so Shuriken started without a folder never
shows it.

It needs `specs/025-library-shelves.md` implemented first. The look follows `rules/design.md`
and the tokens in `ui/theme.slint`.

This spec overrides:

- `specs/003-ui-test-harness.md`: it amends FR-3, the test library, as 005 overrode it: its
  files move into three shelf folders, and it no longer holds loose files at its top (UI tests).
- `specs/005-browse-screen.md`: it replaces the Summary's single screen (FR-1), item 2 of Layout
  (FR-2) and the paragraph after Layout's list (FR-5, FR-16). It replaces FR-1 and FR-4 (FR-6),
  the first two sentences of FR-2 (FR-6), FR-7 and FR-9 on the home screen (FR-9, FR-11), FR-8
  (FR-19), FR-12 (FR-12, FR-20), the last sentence of FR-14 (FR-16), and its Controls by screen
  table (Controls by screen). It amends item 1 of Layout, the header, on the series page (FR-16),
  items 3 to 6 of Layout (FR-16), the third sentence of FR-2 (FR-17), FR-3 (FR-6, FR-18), FR-5
  (FR-18), FR-6 (FR-7, FR-18), FR-10 (FR-21) and FR-13 (FR-13). It amends the Errors and edge
  cases rows 'A series with one season', 'Fewer series than `tiles-per-row`', 'The played file
  fails', 'A scan finds no videos' and 'More pills than fit on their line', its UI tests' states,
  Layer B steps and fit rules (UI tests), and replaces the decisions 'The selected series follows
  the focus' and 'Three zones, not a free grid' (Decisions, 'Two screens').
- `specs/006-playback-overlays.md`: it amends its 'Override of 003 FR-3: a playable clip': the
  clip lies at `Anime/葬送のフリーレン/` (UI tests). It replaces the keys of its `play` step (UI
  tests).
- `specs/007-watch-progress.md`: it replaces FR-11 (FR-8), its out-of-scope item 'A "continue
  watching" row, or any sorting by recent play' (FR-22), and its Controls by screen table
  (Controls by screen). It amends FR-10 (opening a series page, FR-17, FR-18), FR-12 (the bar and
  check on a film tile, FR-14), FR-13 (tiles in Continue watching, FR-24, and series tiles on
  the shelves, FR-25), its Errors and edge cases rows 'A series whose last episode is watched,
  with earlier ones not watched' and 'Every episode is watched, next up has wrapped to S1, E1, and
  X is pressed on S1, E1' (the shelf tile shows its short meta, FR-25), FR-15 (the return from
  playback, FR-21), FR-16 (X and a long press on a film tile, FR-15), FR-18 (the home screen's
  hints, FR-12), its out-of-scope item 'Films beyond the `Movies` folder of FR-14' (a tile for
  each film, FR-14), and its UI tests' states (UI tests).
- `specs/012-natural-controls.md`: it amends FR-11 (B on the home screen and on the series page,
  FR-10, FR-19), FR-14 (the tile Cancel focuses, FR-8) and FR-19 (the shelf grid flows across
  lines, FR-6), and replaces FR-15 on the home screen (FR-12) and its Controls by screen table
  (Controls by screen). It amends its Errors and edge cases row 'Esc pressed twice quickly on the
  grid', and replaces its `quit` state and its `ask-quit` step (UI tests).
- `specs/015-steady-grid.md`: it amends the terms 'Season change' and 'Grid area' and FR-3 (the
  series page, FR-16, FR-17), and replaces UT-19 and UT-21 (UT-40).
- `specs/016-demo-library.md`: it amends the Summary's first command, FR-1, FR-8, the term 'Demo
  library', the Scope item 'Removing the demo library' and the decision '`~/Videos/Demo` by
  default': the demo library's default folder is `~/.cache/shuriken-demo` (Scope). It amends the
  term 'Film': a film is a file of the list inside `Films/` (Scope). It replaces the Errors and
  edge cases row '`~/Videos/Demo` is inside the owner's Videos folder' (Scope).
- `specs/019-skip-hints.md`: it amends FR-15 and FR-16: the screen and focus after `Next Episode`
  and after the end's `Skip Credits` are those of FR-21.
- `specs/020-back-to-next-up.md`: it replaces FR-1 to FR-4 (FR-17, FR-19) and UT-30 (UT-40).
- `specs/022-skip-countdown.md`: it amends FR-8 and the term 'Demo series': the demo series lies
  at `Anime/Gantz/` (Scope). It amends NFR-3 (NFR-3).
- `specs/025-library-shelves.md`: it replaces FR-13 (FR-1, FR-2), its out-of-scope items 'A
  screen for shelves, a row per shelf, a home screen or a "continue watching" row', 'A film
  tile's own look' and 'Any change to the test library or the demo library' (Scope), its UI
  tests' first paragraph, UT-36 and UT-37 (UI tests), and its decision 'One row until then'
  (Decisions, 'Two screens'). It amends the term 'Film series' (FR-1), FR-15 (a film's tile,
  focus and A, FR-14, FR-15, FR-21), FR-16 (the series page's header, FR-16), NFR-2 (NFR-2), the
  decision 'Every film is treated as a film in Movies is' (FR-15), and the Errors and edge cases
  rows 'One root holding `Anime/`, `TV Shows/` and `Anime Movies/`, the last with only loose
  films' (FR-2), 'The test library, and the demo library with its `Gantz/` folder' (Scope), 'One
  of several roots missing or unreadable, such as an unmounted SD card' and 'One of several roots
  readable but with no video, such as a folder of links the sandbox cannot follow' (FR-3), and 'A
  film in a films shelf ends, or is marked watched' (FR-21).

## Scope

**In scope**

- The home screen: the Continue watching row, one row per shelf, the rows of empty and missing
  shelves, the shelf grid of a one-shelf library, their scroll, focus, touch and hints.
- The series page: the series' name, pills and grid on a screen of their own, opened from the
  home screen and left with B.
- Continue watching: which series and films it holds, in what order, and when it is worked out.
- The film tile: its look, and A, X and a long press on it.
- Where the focus lands after playback, on either screen.
- The UI tests and the test library for both screens. Amending 003 FR-3, the test library's
  files move into `Anime/`, `Films/` and `TV Shows/` (UI tests). Replacing 025's row 'The test
  library, and the demo library with its `Gantz/` folder', both now read as three shelves.
- The demo library of `specs/016-demo-library.md`. It follows the test library (016 FR-1), so it
  holds `Anime/`, `Films/` and `TV Shows/`. This amends 016's term 'Film': a film is a file of
  the list inside `Films/`. It amends 022 FR-8 and 022's term 'Demo series': the demo series lies
  at `Anime/Gantz/`. Amending 016's Summary, FR-1, FR-8, its term 'Demo library', its Scope item
  'Removing the demo library' and its decision '`~/Videos/Demo` by default': when no folder is
  named, `cargo xtask demo-library` and `cargo xtask demo` use `shuriken-demo` in
  `$XDG_CACHE_HOME`, or in `~/.cache` when `XDG_CACHE_HOME` is unset or not an absolute path. So
  the demo library is never inside the owner's Videos folder, and 016's row '`~/Videos/Demo` is
  inside the owner's Videos folder' no longer applies. Everything else of 016 holds, its refusal
  of a folder holding files it did not make (016 FR-7) included. The owner deletes
  `~/Videos/Demo` by hand once.

**Out of scope**

- Everything 025 owns: the folders on the command line, finding shelves and their kinds, film
  titles and years, progress keys, the `library` and `shelf` report lines, the treatment of
  every film as a film in Movies was, the header's folders and counts, and the error banner of a
  missing folder. This spec only shows them.
- Artwork, online metadata and episode titles from file names or tags. The shapes stay 2:3 and
  tinted, ready for artwork (`rules/design.md`, RULE-102).
- Choosing a shelf's kind, name or order by hand, or any settings screen.
- Jumping by letter, search and sorting options.
- A cap on the length of Continue watching.
- Following progress across a change of media folder: the keys are not migrated (025 FR-11).

## Terms

- **Home screen:** the screen of rows that shows after a scan finds videos (FR-1).
- **Series page:** the screen of one series' seasons and episodes (FR-16).
- **Continue watching:** the row of series and films to carry on with (FR-22).
- **Shelf row:** the row of one shelf, under the shelf's name.
- **Empty shelf:** a shelf with no items: a root the scan found no video in, or a missing or
  unreadable root (025 FR-1, FR-3).
- **Shelf grid:** the row of the only shelf of a one-shelf library, shown in lines of tiles
  (FR-4).
- **Line:** one row of tiles across the screen: a whole row, or one line of the shelf grid.
- **Rows area:** the band of the home screen from half a `tile-gap` above the place
  `section-gap` below the header, down to the hint bar, or to the error banner while it shows
  (FR-5).
- **Current tile:** the tile a row's focus returns to: the tile last focused in that row, or its
  first tile (FR-6).
- **Film tile:** the tile of a film, in its shelf or in Continue watching (FR-14). Amends 025's
  term 'Film series': a film series stands for a film on the home screen, as a film tile.

## Functional requirements

### Home screen

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Screens | Replaces 005's single screen and 025 FR-13: the browse screen is now two screens, the home screen and the series page. After a scan finds videos, the home screen shows. A film series (025, Terms) shows as a film tile and has no series page. |
| FR-2 | Rows | Replaces item 2 of 005's Layout and 025 FR-13: below the header, the home screen shows the Continue watching row when it has items (FR-22), then one shelf row per shelf, in shelf order (025 FR-3, FR-4). A row is its heading, `Continue watching` or the shelf's name, in the control role and `text`, on one line ending in "…" when too long. `shelf-heading-gap` (new token, 12 px at the reference) lies below the heading, then the row's tiles: series tiles as 005 Layout item 2 sizes them and film tiles (FR-14), `tiles-per-row` across, in a line that scrolls sideways. A row with fewer tiles than fit keeps their size and places them from the left. Rows lie `section-gap` apart. |
| FR-3 | Empty shelves | Amends 025's rows 'One of several roots missing or unreadable' and 'One of several roots readable but with no video': an empty shelf's row shows its heading and, in place of tiles, one line of caption in `text-secondary`, ending in "…" when too long: `No videos were found in <folder>` for a readable root, with the folder in the header's `~` form, or the root's error as the error banner shows it (`<path>: <reason>`, 025 FR-1) for a missing or unreadable one. The row is as tall as its heading, `shelf-heading-gap` and that line. It takes no focus: Up, Down and FR-8 pass over it, and a tap on it does nothing. |
| FR-4 | Shelf grid | When the library has exactly one shelf, its row wraps: below its one heading, its tiles fill lines of `tiles-per-row`, as many as it needs, `tile-gap` apart. An empty shelf counts as a shelf, so a library of several roots always shows rows. The Continue watching row, when it has items, stays a row above the shelf grid. |
| FR-5 | Page scroll | Replaces the paragraph after 005's Layout list for the home screen: the page scrolls vertically so the focused tile's line, or its row's heading when the line is the row's first, starts `section-gap` below the header, also when it is the last row or the shelf grid's last line, with the space below it left empty. When the focused row is the first row that has tiles and empty rows lie above it, the first row's heading starts `section-gap` below the header instead, so those rows show, as long as the focused line still shows whole; otherwise the focused row takes its place as above. Lines below may be cut by the rows area's bottom edge. No tile, heading or message draws outside the rows area, during a scroll too. The vertical scroll and each row's sideways scroll animate over `focus-duration` (`rules/design.md`, RULE-201), and a row scrolls sideways as 005's series row did to keep its focused tile in view, with a full last page. |
| FR-6 | Focus | Replaces 005 FR-1, FR-4 and the first two sentences of FR-2, and amends 005 FR-3 and 012 FR-19: on the home screen exactly one tile has focus (`rules/ui.md`, RULE-003). Every row has a current tile (Terms), kept while the home screen shows and across visits to a series page and to playback. Left and Right move one tile within a row and stop at its ends. Up and Down move to the current tile of the nearest row above or below that has tiles, and have no effect on the first and last such rows. In the shelf grid, Up and Down move one line, keeping the column, or to the last tile when the line below is shorter, and Left and Right flow across lines as 012 FR-19 does in the episode grid. Up from the shelf grid's first line goes to the Continue watching row's current tile, and Down from that row goes to the tile last focused in the shelf grid, or its first. The left stick moves as 005 FR-3 says. |
| FR-7 | Page | Amends 005 FR-6: LB and RB move `tiles-per-row` tiles within a row, stopping on its first or last tile. In the shelf grid they move as many lines as show whole below the focused line's place at the top of the rows area, at least one, keeping the column, and stop on the first or last line as 005 FR-6 does. |
| FR-8 | Startup | Replaces 007 FR-11 and amends 012 FR-14: after a scan finds videos, the first tile of the Continue watching row has focus, or, when that row has no items, the first tile of the first shelf that has items. The page shows that tile's line at its place (FR-5). A scan that finishes while the quit dialog shows leaves it open, and Cancel then focuses that tile. |
| FR-9 | A | Replaces 005 FR-7 on the home screen: A, Enter or Space on a series tile of a shelf row opens its series page (FR-17). On a film tile, in a shelf row or in Continue watching, it plays the film (FR-15). On a series tile in Continue watching, it plays the series' next up from its saved position by 007 FR-8, as if chosen in its grid. |
| FR-10 | B | Amends 012 FR-11: B, Esc or Backspace on the home screen opens the quit dialog, wherever the focus is. 012 FR-12 and FR-13 are unchanged. |
| FR-11 | Touch | Replaces 005 FR-9 on the home screen: a tap on a tile focuses it and acts as A on it. A long press on a film tile toggles it (FR-15) and focuses it; on a series tile it acts as a tap when released (007 FR-16). A drag that starts by moving farther sideways than up or down scrolls the row it started on sideways; any other drag scrolls the page up or down, no higher than FR-5's place for the first row and no lower than its place for the last line. Neither moves the focus, and the page stays where the drag left it until the focus next moves by a control; the focus move that ends a drag, below, leaves the page where it is. When a drag ends with the focused tile not wholly inside the rows area, the focus moves: after a sideways drag, to the visible tile of that row nearest its middle, the left one when two tie; after a vertical drag, to the first line from the top that shows whole, or, when none does, to the line with most of its height inside the rows area, on its row's current tile when that shows, or on the visible tile nearest the line's middle otherwise, and in the shelf grid on the focused column's tile, or the line's last tile when it is shorter. A tap reaches a tile only on its visible part. A tap within the double-tap window (300 ms) of a tap that opened or left a series page does nothing. |
| FR-12 | Hints | Replaces 005 FR-12 and 012 FR-15 on the home screen, and amends 007 FR-18. On a series tile of a shelf row: A Open, LB RB Page, B Quit. On a series tile in Continue watching: A Play, LB RB Page, B Quit. On a film tile: A Play, LB RB Page, X Watched, B Quit, with `Unwatched` in place of `Watched` when the film is watched; X Watched and X Unwatched keep their place, as in the grid (`rules/design.md`, RULE-103). The quit dialog's hints, and B Quit while no tile shows, are as 012 FR-15 says. |
| FR-13 | Banner | Amends 005 FR-13: the error banner shows above the hint bar on either screen, and takes its height from the rows area on the home screen and from the grid on the series page. While scanning, and when a scan finds no videos, the home screen shows only the header and 001's message, as 005 FR-13 and 025 FR-16 say. |

### Films

| ID | Area | Requirement |
| --- | --- | --- |
| FR-14 | Film tile | Amends 007 FR-12 and 025 FR-15: a film tile has the shape, tint and focus look of a series tile (005 Layout item 2, `rules/design.md`, RULE-003), with its title (headline, at most three lines, then elided) above its meta line (caption): the film's year, or its file size when it has none (025 FR-14). An unfinished or watched film shows 007 FR-12's progress bar and check inside the tile's padding (`card-padding-x`, `card-padding-y`): the check `icon-gap` before the meta line, in `text-on-tile`, and the bar in the bottom padding, its rail in `track` and its fill in `text`, on a focused tile too. A watched film that is not unfinished shows a full bar. The meta line stays the year: a film tile never shows a next-up label or `Watched`. |
| FR-15 | Film controls | Amends 025 FR-15, 025's decision 'Every film is treated as a film in Movies is' and 007 FR-16: A or a tap on a film tile plays the film, resuming as 007 FR-8 says. X, `w` or a long press on a film tile toggles it as 025 FR-15 says for a film series, and the focus stays on it. X and `w` on a series tile have no effect, as before. |

### Series page

| ID | Area | Requirement |
| --- | --- | --- |
| FR-16 | Layout | Amends item 1 of 005's Layout and 025 FR-16 for the series page, and items 3 to 6 of 005's Layout; replaces the paragraph after 005's Layout list and the last sentence of 005 FR-14: the series page shows the header, with the series' shelf name in place of the folder and its counts, ending in "…" when too long; then the series' name in display and its meta line in body; then its season pills when it has more than one season; then the episode grid down to the hint bar, or to the error banner while it shows, with only whole card rows (005, Decisions, 'Only whole card rows show'); then the hint bar, with the position (`5 of 28`) while the grid has focus. The layout is the same whichever zone has focus: the page never scrolls, and the pills never move to the name's line. At every profile, the banner showing or not, at least one whole card row shows. Amends 015's term 'Grid area': the grid area no longer moves with a page scroll. |
| FR-17 | Opening | Amends 007 FR-10, the third sentence of 005 FR-2, 015's term 'Season change' and 015 FR-3, and replaces 020 FR-1 to FR-4: opening a series page with a next up selects next up's season and focuses next up's card in the grid, with its row on top (007, Decisions, 'Next up's row on top'). Opening one without a next up selects the season and focuses the card last focused on that series' page during the run, or its first season and first card. The focus always opens in the grid. Opening a page is a season change (015), and its pill line shows at once with its selected pill in view (015 FR-3). |
| FR-18 | Zones | Amends 005 FR-3 to FR-6 and 007 FR-10: the series page has two zones, the pills and the grid. Up from the grid's top row goes to the selected pill, and has no effect when there are no pills. Up from the pills has no effect. Down or A on the pills enters the grid on the card last focused in the selected season since the page opened, else on next up's card when the season is next up's, else on its first card; this replaces 005 FR-5 and the entering rule of 007 FR-10. Left, Right, LB, RB, X and `w` act in the pills and the grid as before, and A on a card plays it (005 FR-3, FR-6, FR-7, 007 FR-16, 012 FR-19). An unfocused selected pill looks as 005 FR-2 says. |
| FR-19 | Back | Replaces 005 FR-8 and 020 FR-1 to FR-4, and amends 012 FR-11: B, Esc or Backspace in the pills or the grid, and a tap on the series' name, leave the series page for the home screen. The focus goes to the tile the page was opened from, which stays its row's current tile, with its line at its place (FR-5). The next opening of the page follows FR-17 again, so a series with a next up opens on it. |
| FR-20 | Hints | Replaces 005 FR-12 for the series page: the pills' hints stay A Episodes, B Back, and the grid's stay 018's grid rows (018 FR-5). |
| FR-21 | Return | Amends 005 FR-10, 007 FR-15, 019 FR-15 and FR-16, and 025 FR-15 and its row 'A film in a films shelf ends, or is marked watched': an episode played from the series page returns to it, with the focus that 005 FR-10, 007 FR-15 and 019 FR-15 give. A video played from the home screen returns to the home screen, with Continue watching worked out again (FR-23). A film played from a shelf row keeps the focus on its tile there. A series or film played from Continue watching is focused on its tile there, at the place FR-23 gives it, or, when it has left the row, on its tile in its shelf row. The focused tile's line is at its place (FR-5). Back after a playback error does the same, with the error banner. |

### Continue watching

| ID | Area | Requirement |
| --- | --- | --- |
| FR-22 | Items | Replaces 007's out-of-scope item 'A "continue watching" row, or any sorting by recent play': the Continue watching row holds every series with a next up, except a series whose next up wrapped to its first episode after its last (007 FR-9) and is not unfinished, and every unfinished film (007, Terms), among the items the scan found, with no limit on their number. They are ordered by last-played time, newest first: a series takes its last-played episode's time, and a film its own. Items without a last-played time come after those, in shelf order. With no items, the row and its heading do not show. |
| FR-23 | Worked out | The row is worked out again each time the home screen comes to show: after a scan, when playback returns to the home screen, and after leaving a series page. It is never worked out again while the home screen shows, so a mark on the home screen adds or removes no tile. A marked tile updates its label, bar and check at once. After the row is worked out again, its current tile is the same item's tile at its new place, or the row's first tile when that item has left the row. When the home screen comes to show, the page and every row show in their places in the next frame, with no slide from where they were before; only moves made while it shows animate (FR-5). |
| FR-24 | Tiles | Amends 007 FR-13: a series tile in Continue watching shows its tint, name and next-up label, as on its shelf row. A film tile shows as FR-14 says. A tile in the row and the same item's tile on its shelf row show the same progress, and a mark on either changes both. |

### Controls by screen

This table replaces 005's, 007's and 012's for the browse screen. The playback column of 012's
table is unchanged.

| Control | Home screen | Series page, pills | Series page, grid |
| --- | --- | --- | --- |
| D-pad / arrows Left, Right | Previous / next tile in the row; across lines in the shelf grid | Previous / next season | Previous / next card, across rows |
| D-pad / arrows Up, Down | Row above / below; a line in the shelf grid | Up: no effect; Down: to the grid | Up a row, or to the pills; down a row |
| Left stick | As the D-pad | As the D-pad | As the D-pad |
| LB / RB, Page Up / Page Down | A page of tiles; a page of lines in the shelf grid | No effect | A page of rows |
| A, Enter, Space | Series: open its page; film: play; series in Continue watching: play next up | Into the grid | Play |
| B, Esc, Backspace | Ask to quit | To the home screen | To the home screen |
| X, w | Film: toggle watched; series: no effect | No effect | Toggle watched |
| View, x | Snapshot | Snapshot | Snapshot |
| Y, y, Start, `-`, `=` | No effect | No effect | No effect |
| q | Quit | Quit | Quit |
| Tap | As A on the tile | Select the season; the series' name: to the home screen | Play; the series' name: to the home screen |
| Long press | Film: toggle watched; series: as a tap | As a tap | Toggle watched |
| Double tap | Two taps, the second ignored when the first opened or left a series page | Two taps | Two taps: the first plays the card |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| One root holding `Anime/`, `TV Shows/` and `Anime Movies/`, the last with only loose films | Amends 025's row: three shelf rows, `Anime`, `Anime Movies` and `TV Shows`, in shelf order, below Continue watching once something is played (FR-2). |
| One root holding only series folders (`~/Videos/Anime`) | One series shelf, shown as the shelf grid (FR-4). |
| One root holding only loose videos | One films shelf, shown as a shelf grid of film tiles (FR-4, FR-14). |
| A library of one shelf and no progress | The shelf grid alone, its first tile focused (FR-4, FR-8). |
| One of several roots holds no video | Its row shows its heading and `No videos were found in <folder>`, and takes no focus (FR-3). |
| One of several roots is missing or unreadable | Its row shows its heading and its error, and takes no focus; the error banner shows as 025 FR-1 says (FR-3, FR-13). |
| Several roots, only one with items | Rows, not the shelf grid: the full row and the empty rows with their messages (FR-4). |
| The first shelf is empty and there is no progress | The first tile of the first shelf with items has focus (FR-8). |
| Fewer tiles in a row than `tiles-per-row` | Amends 005's row 'Fewer series than `tiles-per-row`': they keep their size and sit at the left (FR-2). |
| The last row, or the shelf grid's last line, focused | It sits `section-gap` below the header, with empty space below it (FR-5). |
| A series with one season | Amends 005's row: its series page has no pills, and Up from the grid's top row has no effect (FR-18). |
| More pills than fit on their line | Amends 005's row: the pill line, on its own line below the series' meta line, scrolls sideways so the focused pill is always fully visible; the series' name never shares its line (FR-16). |
| A scan finds no videos | Amends 005's row: 001's message (FR-13); no tile has focus, every move has no effect, and B opens the quit dialog (012 FR-11). |
| The played file fails | Amends 005's row: back to the screen it was played from, with the error banner and the focus of FR-21. |
| A film marked watched in Continue watching | It stays in the row with its check and full bar until the row is next worked out, then leaves it (FR-23). |
| The last episode of a series in Continue watching plays to its end, every other episode watched | Its next up wraps to its first episode, so it leaves the row, and the focus goes to its tile in its shelf row (FR-21, FR-22). |
| A film in a films shelf ends, or is marked watched | Amends 025's row: only that film changes, and the focus stays on its tile (FR-15, FR-21). |
| `Next Episode` (019 FR-15) during an episode played from Continue watching | The next episode plays. When playback returns, the series' tile in Continue watching is focused, with its new label (FR-21). |
| Esc pressed twice quickly on the series page | Amends 012's row 'Esc pressed twice quickly on the grid': the first leaves for the home screen, the second opens the quit dialog. |
| A drag that ends with the focused tile on screen | Nothing else moves: the focus stays, and the page stays where the drag left it until the next move (FR-11). |
| The window is resized (023) | The home screen lays out its rows again; the focused tile keeps the focus, and its line moves to its place at the top of the rows area (FR-5). |
| `cargo xtask demo-library` without a folder, `XDG_CACHE_HOME` unset | It builds in `~/.cache/shuriken-demo` (Scope). |
| `~/Videos/Demo` from an earlier build is still there | Shuriken started without a folder shows it in the owner's library until the owner deletes it (Scope). |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Startup | 025 NFR-1 still holds with Continue watching: the `startup` line shows `list_ready_ms` under 1000 for a 500-file library, and under 1500 for the owner's 673-file library of three shelves. |
| NFR-2 | Responsiveness | Amends 025 NFR-2: press View, move the focus for 60 s along a shelf row of at least 120 series and between rows, and press View again: the second `snapshot` line shows `ui_ticks/s` of 100 or more (005 NFR-1). 025 NFR-2's library of `Anime/` and `Films/` is enough. |
| NFR-3 | UI check | Amends 022 NFR-3: `cargo xtask ui-check` takes under 85 s on a warm build, and `cargo xtask ui-evidence` finishes all 10 profiles within 7 minutes, with this spec's steps. |

## UI tests

These tests use the harness and profiles of `specs/003-ui-test-harness.md`, and the overrides,
states, steps and fit rules of 005, 006, 007, 012 and 015, unchanged except where this section
overrides them. They replace 025's UI tests: its first paragraph, UT-36 and UT-37.

### Override of 003 FR-3: the test library

The test library's files move into three shelf folders, so Shuriken started on it shows three
shelf rows:

- **`Anime/`** holds every series folder of today's library, from `86 Eighty-Six` to
  `葬送のフリーレン`, with their files unchanged. Amending 006's 'Override of 003 FR-3: a playable
  clip', the clip lies at `Anime/葬送のフリーレン/葬送のフリーレン 第01話 冒険の終わり.mkv`.
- **`Films/`** holds today's loose files `Akira (1988).mkv`, `Paprika (2006).mp4` and
  `Tokyo Godfathers (2003).mkv`, the folders `Amélie (2001)/`, `Perfect Blue (1997)/` and
  `Spirited Away (2001)/` with their files, and a new
  `My.Neighbor.Totoro.1988.1080p.BluRay.X264-AMIABLE.mkv`. So it is a films shelf of seven films,
  more than a row shows.
- **`TV Shows/`** holds `Severance/Season 1/` with `Severance - S01E01.mkv` and
  `Severance - S01E02.mkv`, `Severance/Season 2/` with `Severance - S02E01.mkv`, and
  `Our Man In.../Our Man In Italy/` with `James.May.Our.Man.In.S02E01.720p.mkv`.

The library no longer holds loose files at its top. The `Anime` shelf holds 22 series, in this
order: 86 Eighty-Six, Attack on Titan, Blue Lock, … One Piece (the 15th), Pokémon, Spy x Family,
Steins;Gate, That Time I Got Reincarnated as a Slime, Vinland Saga, ぼっち・ざ・ろっく！,
葬送のフリーレン. The new files report realistic sizes, as every file of the list does.

Layer A makes the test library at `~/.cache/shuriken-demo` of its temporary home, where the demo
library lives, so its header reads as `cargo xtask demo`'s. Layer A fixtures that add videos of
their own to the test library, such as 006's `paused-long` and 007's `progress-no-overline`, put
them where they still show what their state needs.

### States

Layer A draws these states through the testable core. They replace 005's `series`,
`seasons-grid` and `last-page`, 007's `progress-series` and `progress-wide-labels`, and 012's
`quit`.

| State | What it shows |
| --- | --- |
| `home` | As after a scan with no progress: the `Anime` row's first tile, 86 Eighty-Six, focused, its row at the top of the rows area, the `Films` row below, cut by the rows area where it does not fit. The header reads `~/.cache/shuriken-demo · 24 series · 7 films`. |
| `home-films` | The `Films` row focused on Akira: titles and years, Amélie from its folder's name, My Neighbor Totoro from its dotted name, and the `TV Shows` row below. |
| `home-end` | The `Anime` row focused on its last tile, 葬送のフリーレン, scrolled to show Spy x Family to 葬送のフリーレン. |
| `home-continue` | With progress seeded: the Continue watching row focused on its first tile, holding in order Pokémon `S12, E1`, Paprika unfinished with its bar, Tokyo Godfathers watched and unfinished, with its check and its bar, Vinland Saga `S2, E1`, Steins;Gate `S1, E2` and ぼっち・ざ・ろっく！ `Up next`; the `Anime` row below. |
| `home-labels` | The same progress, with the `Anime` row focused at its end: Steins;Gate `S1, E2`, That Time I Got Reincarnated as a Slime `Watched` with its check, Vinland Saga `S2, E1`, ぼっち・ざ・ろっく！ `Up next`, 葬送のフリーレン its short meta. |
| `home-film-progress` | The same progress, with the `Films` row focused on Paprika: Paprika unfinished, Perfect Blue watched with its check and a full bar, Tokyo Godfathers watched and unfinished; the hint X Watched. |
| `home-empty-shelves` | Three roots: the test library's `TV Shows` folder, an empty `~/Videos/Cartoons` and a missing `/nonexistent/SD Card`, a fixed absolute path, so its error reads the same on every run. Severance focused in the `TV Shows` row, the `Cartoons` row with `No videos were found in ~/Videos/Cartoons`, the `SD Card` row with its error, the error banner, and the header reading `3 folders · 2 series`. |
| `one-shelf` | The library of `~/.cache/shuriken-demo/Anime` alone, with no progress: the shelf grid under the heading `Anime`, its first tile focused, its second line below, the header reading `~/.cache/shuriken-demo/Anime · 22 series`. |
| `one-shelf-line-2` | The shelf grid focused on its seventh tile, its line at the top. |
| `series-page` | Attack on Titan's series page as A opens it: `Anime` in the header, the series' name and meta line, its pills with `Season 1` selected, the grid focused on its first card. |
| `seasons` | Remade: Attack on Titan's series page with its pills focused. |
| `many-seasons` | Remade: Pokémon's series page, the pill of its last season focused, the pill line scrolled to show it whole. |
| `long-season` | Remade: One Piece's series page, its grid focused one page down. |
| `failed` | Remade: Attack on Titan's series page after one of its episodes failed to play: that card focused, the error banner showing. |
| `progress-grid`, `progress-focused-watched`, `progress-no-overline` | Remade on the series page, otherwise as in 007. |
| `scanning`, `empty`, `quit-empty` | Remade only where their pixels change. |
| `quit` | The `home` state with the quit dialog, Cancel focused, and the hints A Select, B Cancel. |

### Layer B steps

These steps replace 005's steps, the keys of 006's `play` step and 012's `ask-quit` step, in
`xtask/ui-steps.txt`. The steps from 006's `pause` to 007's `unmark` are unchanged, and run
between `play` and `to-continue`; `stop`, `mark` and `unmark` now show 葬送のフリーレン's series
page.

| Step | Keys | Shows |
| --- | --- | --- |
| `start` | none | The `home` state. |
| `open-series` | Right Return | Attack on Titan's series page, its grid focused on the first card. |
| `to-seasons` | Up | Its pills focused. |
| `back` | Escape | The home screen, Attack on Titan focused. |
| `to-long-season` | Page_Down Page_Down Right Return | One Piece's series page, its grid focused. |
| `page-down` | Page_Down | One Piece's grid a page further. |
| `to-films` | Escape Down | The home screen, the `Films` row focused on Akira, the `Anime` row scrolled off above. |
| `to-last-page` | Up Page_Down Page_Down | The `Anime` row focused on 葬送のフリーレン, from One Piece, its current tile. |
| `play` | Return Return | 葬送のフリーレン's series page opens and its first episode plays. |
| `to-continue` | Escape Up | After `unmark`: the home screen, the Continue watching row focused on 葬送のフリーレン with its next-up label. |
| `ask-quit` | Escape | The quit dialog over the home screen, Cancel focused. |

The keys assume the shelf and series order of the test library; if it changes, the keys change
with it so that each step still shows what this table says.

### Fit rules

Added to the fit rules of 005, 006, 007 and 012:

- **Must fit whole:** film years, the check and the bar on a film tile, and the focused tile.
- **May end in "…", never split mid-word:** row headings, the messages of empty shelves, film
  titles after three lines, and the shelf's name in the series page's header.
- **May be cut by scrolling:** tiles at the ends of a row, and lines and rows at the rows area's
  bottom edge.
- **Against the rows area,** a focused tile is grown by `focus-scale` alone, so its shadow may be
  cut at the rows area's top, as 015 does for cards. Against the window it is grown as before.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-38 | A | Each state above, drawn at every profile of 003, passes every layout check with the fit rules above and matches its pixel hash at that profile. |
| UT-39 | A | At every profile, halfway through `focus-duration` after Down from `home` and after RB in the `Anime` row: no drawn part of a tile or heading lies outside the rows area (FR-5). Halfway through `focus-duration` after returning from Continue watching's eighth tile, every tile is in its final place (FR-23). |
| UT-40 | A | Replaces 015 UT-19 and UT-21 and 020 UT-30: halfway through `focus-duration` after A on Attack on Titan, both from `home` and after leaving One Piece's page a page down; after A on Pokémon with its next up seeded in Season 12, so its pill line opens scrolled; after A on Attack on Titan after leaving Pokémon's page with Season 12's pill focused; and after Right on Attack on Titan's pills, every card is in its final place within the grid area, and the pill line is in its final place (015 FR-1, FR-3, FR-4). |
| UT-41 | A | In `home`, `home-films`, `home-end`, `one-shelf` and `one-shelf-line-2`, at every profile, the focused tile's line, or its row's heading when the line is the row's first, starts `section-gap` below the header (FR-5). With an empty root given before the test library's `Anime` folder and no progress, the empty row's heading starts `section-gap` below the header, and Anime's first tile is focused and whole (FR-5). |
| UT-42 | B | `cargo xtask ui-check` passes with the steps above, under 006 UT-9's conditions and within NFR-3. |

## Changes to other documents

Made in the same change as the implementation:

- **`README.md`:** in What it does, "Groups your library" ends: "so anime, TV series and films
  each get a row of their own." Add "**Picks up where you left off.** A Continue watching row
  puts the episode or film you are on first." In Controls: "Move between series, seasons and
  episodes" becomes "Move between shelves, series, seasons and episodes", with the touch cell
  "Drag a row, the page or the episodes, tap a series or season"; "Play the selected episode"
  becomes "Play the selected episode or film", with the touch cell "Tap an episode or a film";
  "Mark an episode watched or unwatched" becomes "Mark an episode or film watched or unwatched",
  with the touch cell "Long press an episode or a film"; "Back to the series, or out of
  playback" becomes "Back to the home screen, or out of playback"; and Quit reads "B on the home
  screen, then Quit".
- **`rules/ui.md`:** RULE-002's Move (browse) touch cell becomes "Drag a row, the page or the
  episodes, tap a series or season"; Play (browse) becomes "Tap an episode or a film"; Mark
  watched or unwatched becomes "Long press an episode or a film"; and Quit becomes "B on the home
  screen, then Quit". RULE-003's "On the browse screen" becomes "On the home screen and the
  series page". RULE-001's 'on the browse screen' becomes 'on the home screen and the series
  page', and RULE-002's '(browse)' rows read '(home screen and series page)'.
- **`rules/design.md`:** RULE-102 says tiles are laid out in the home screen's rows and the
  shelf grid, `tiles-per-row` across, and that a film tile has the series tile's shape. RULE-003
  and RULE-101 say "series and film tiles" where they say "series tiles". RULE-005's role table
  gives display the use "Series name on the series page" and adds "row headings" to control.
  Core Principle 1's 'series tiles' becomes 'series and film tiles'.
- **`AGENTS.md`:** the demo paragraph says `demo-library` writes to the owner's home folder,
  `~/.cache/shuriken-demo` by default.
- **`docs/legion-go-2.md`:** step 3 of 'Add it to Steam' ends 'B on the home screen, then Quit,
  quits.'
- **`docs/design/README.md`:** the two Browse rows say the mockups show the single browse screen
  of 005 and 007, which this spec replaces with the home screen and the series page, and that the
  text wins until they are exported again.

For the owner, outside the change: delete `~/Videos/Demo`, and export a home screen mockup and a
series page mockup to replace `docs/design/browse-series.png` and
`docs/design/browse-episodes.png`.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings &&
cargo test --workspace && cargo xtask ui-check && cargo xtask hygiene`)

- Through `App::handle`: every cell of Controls by screen; each row's ends; Up and Down passing
  over empty shelves; the shelf grid's lines and its moves to and from Continue watching; the
  current tile kept across a series page and playback (FR-6); FR-7's pages; FR-8's startup focus
  with and without progress, with an empty first shelf, and with the quit dialog open; FR-9's
  three kinds of A; and B to the quit dialog (FR-10).
- Through `App`: FR-2's rows in shelf order, with and without Continue watching; FR-3's two
  messages; FR-4's shelf grid for one shelf, and rows for several roots of which only one has
  items.
- Through `App::handle`: FR-17's opening with and without a next up; FR-18's zones with and
  without pills; FR-19's return to the opening tile followed by an opening on next up again; and
  FR-21's return for every source of playback, including a film that leaves Continue watching, a
  series whose last episode ends, `Next Episode` and a playback error.
- FR-22 to FR-24: the row's items and order, a fully watched series left out, a finished series with an
  unwatched episode left out, an unfinished film
  in and a watched one out, items without a last-played time last, no rebuild while the home
  screen shows, the current tile after a rebuild, and a mark on one tile shown on its twin.
- FR-14 and FR-15: a film tile's meta line, bar and check for an unwatched, unfinished, watched,
  and watched and unfinished film; A plays it; X, `w` and a long press toggle it and keep the
  focus; X on a series tile does nothing.
- Every touch case of FR-11: taps, long presses, both kinds of drag and their limits, the page
  left where the drag ended, and where the focus lands.
- `cargo xtask demo-library` and `cargo xtask demo` without a folder use
  `$XDG_CACHE_HOME/shuriken-demo`, and `~/.cache/shuriken-demo` when `XDG_CACHE_HOME` is unset or
  relative; the demo library holds `Anime/`, `Films/` and `TV Shows/`, with the demo series at
  `Anime/Gantz/`, and gives films of `Films/` their film length (016 FR-6).
- UT-38 to UT-42 pass, and `cargo xtask ui-evidence` gives every step at every profile, opened
  and recorded as `rules/ui-testing.md`, RULE-002 and RULE-003 require.
- `rules/design.md`'s Quality Gates find no literal in the UI of either screen.

**On a device** (verified by the owner)

- With no argument on the Legion Go 2, `~/Videos` shows the rows Continue watching (once something
  is played), `Anime`, `Anime Movies` and `TV Shows`. Kiki's Delivery Service, Castle in the Sky
  and My Neighbor Totoro show on film tiles with their years.
- A on Naruto Shippuden opens its series page on next up; B returns to its tile; A on its tile in
  Continue watching plays next up at once.
- Started on `~/Videos/Anime`, Shuriken shows one shelf as a grid of tiles.
- Started on `~/Videos/Anime` and an unmounted SD card folder, the SD card's row shows its error.
- Every control works with a gamepad, a keyboard and touch, on both screens.
- `cargo xtask demo` on the laptop shows the demo library's three shelf rows, and Shuriken started
  there without a folder shows no demo files once `~/Videos/Demo` is deleted.
- NFR-1 and NFR-2 hold in the session report.

## Decisions

- **Two screens.** At the 1280×800 reference, two rows of tiles fill the screen, leaving no room
  for a series' pills and grid below them. A series page of its own gives the grid the rest of
  the screen, and B has one place to return to (owner, 24 Dec 2026). Replaces 005's decisions
  'The selected series follows the focus' and 'Three zones, not a free grid', and 025's decision
  'One row until then': the home screen moves between rows and the series page between two
  zones, so Up and Down stay predictable.
- **Rows that remember.** Each row keeps its current tile, as on streaming apps, so Up and Down
  through a library return to where each row was left, and B from a series page lands where A
  was pressed.
- **The focused row on top.** Placing the focused line at the top of the rows area works at every
  aspect ratio. Tiles share the window's width (005 FR-14), so on a 16:9 screen two rows of the
  larger tiles do not fit, and the row below shows as a cut-off line, which invites a move down
  rather than reading as clutter. The rows area starts half a `tile-gap` above that line, so the
  grown tile fits and only its shadow may be cut. The last row sits at the top too, with space
  below it, so every move looks the same (owner, 25 Dec 2026). Assumption: a cut tile at the
  bottom edge is clear on the home screen, unlike a cut card row on the series page (005,
  Decisions, 'Only whole card rows show').
- **A drag leaves the page where it is.** As on 005's series row and grid, a drag scrolls without
  moving the focus, and the page snaps back only when the focus next moves (owner, 25 Dec 2026).
- **A grid for one shelf.** A single shelf in one row would put a hundred series in a line of
  six. A grid of lines shows them all with Up and Down, as the episode grid does. Assumption: a
  library of one shelf is the common start, from a folder such as `~/Videos/Anime`.
- **Empty shelves show and count.** A folder with no videos, or a missing one such as an
  unplugged SD card, keeps its row, so the user sees which folder is empty and why, after the
  banner has gone. One short line keeps such rows from pushing full rows off screen, and they
  take no focus, as there is nothing to act on. Counting them as shelves keeps a library of
  several folders in rows, the same layout whichever card is plugged in (owner, 25 Dec 2026).
- **Natural order for shelves.** The rows follow the shelf order of 025: detected shelves in
  natural order, and several roots in the order the user gave (owner, 24 Dec 2026).
- **No migration of progress.** Continue watching reads the progress of 025's keys. A change of
  root starts the history again, and the row with it, which the owner accepts for its simplicity
  (025, Decisions, 'No migration of progress').
- **Continue watching plays at once.** The row exists to resume, so A plays next up or the film,
  as a second A on the series page would. To choose another episode, the series' tile on its
  shelf row opens the series page (owner, 24 Dec 2026).
- **Continue watching holds still.** The row is worked out again only when the home screen comes
  back, so a mark never pulls a tile from under the focus, and the row changes where the user
  expects it: after watching.
- **A series whose next up wrapped leaves the row.** Next up wraps to the first episode after a
  series' last (007 FR-9), whether or not every episode is watched, which would keep every series
  ever finished in the row. Leaving out a wrapped series keeps only what is under way; a rewatch
  stopped partway is unfinished, so it stays.
- **No limit on Continue watching.** Every series and film under way shows; the row scrolls and
  pages like any other (owner, 25 Dec 2026).
- **The series page opens on next up.** With B leaving the page, every opening is a fresh
  selection, so 020's reset happens by itself, and 020 FR-1 to FR-4 fall away. A series with no
  next up opens where it was left during the run, as 005 FR-5 kept it.
- **A Open, A Play.** A on a shelf's series tile opens a page and A elsewhere on the home screen
  plays, so the hint names what A does (owner, 24 Dec 2026).
- **Film tiles show progress.** A film has no page, so its tile is the only place for its bar and
  check. The meta line keeps the year, so a watched film still shows when it was made.
- **The test library in three shelves.** A library of rows is what the home screen is for, so
  the UI tests see one, with a films shelf longer than a row and a second series shelf.
- **The demo library outside Videos.** In `~/Videos/Demo`, the demo library mixed with the
  owner's own videos whenever Shuriken started without a folder. `~/.cache/shuriken-demo` is
  per-user, needs no root, survives `cargo clean`, and nothing cleans it on its own. Chosen over
  `/var/lib` and `/var/cache`, which belong to root, and `/var/tmp`, whose 30-day cleanup could
  delete the record of made files, after which `demo-library` refuses to build (owner, 25 Dec
  2026). Layer A's header shows the same folder, so the tests read as the demo does.
- **Small readings, made while writing.** An empty shelf's missing-root message is the banner's
  text, so the two never disagree. The film heading during playback needs nothing new: a film
  series' name equals its episode's title, so 006 FR-5 already leaves out the line above.
  Assumption: none of these matters enough to the owner to need a rule of its own.
- **Small readings, made while planning.** The Layer B steps had a `move-right` step, Right,
  before `open-series`. It showed the home screen with Attack on Titan focused, which `back`
  shows again, and Layer B fails two steps that leave the same pixels (005 UT-5). So `move-right`
  folds into `open-series`, and `back` is the one step that shows that screen. A vertical drag
  moves the page from one line's place to the next, a whole line at a time, as 005's drags move
  whole tiles and card rows. So a line sits at its place after every drag, and FR-11's line with
  most of its height counts only where no line fits whole. A sideways drag on the shelf grid
  scrolls nothing, as its lines already show every tile. A long press on a film tile focuses it
  and scrolls neither the page nor its row, as the tile is under the finger; the next move by a
  control scrolls as FR-5 says. A page of lines in the shelf grid (FR-7) is as many lines as fit
  whole in the rows area from its top, the same on every line. On the grid's first line the
  heading takes some of that room, so a page from there may pass a line that the bottom edge cut
  by no more than the heading and the gap below it. An empty shelf's row holds no line, so it has
  no place for a vertical drag to stop at, and the focus move that ends a drag passes over it, as
  Up and Down do (FR-3). When the home screen comes to show, the focused row and the Continue
  watching row show their current tiles, each with a full last page, as a move along the row
  leaves them (FR-5). Assumption: none of these matters enough to the owner to need a rule of its
  own.

## Addendum: after the first build

Added on 26 Dec 2026, after the owner tried the first build. It changes what this spec asked for
and is not yet built. Where it disagrees with a section above, this addendum holds.

### What changes

With the Continue watching row in place, a series tile on a shelf row still shows its next-up
label (`S1, E5`, `Up next`), as FR-24 says ("as on its shelf row"). So the home screen shows each
series under way twice, with the same progress. A series tile on a shelf now shows what the series
holds, as an unplayed series does, and only Continue watching shows where the user is. A fully
watched series is in Continue watching only during a rewatch (FR-22); its shelf tile keeps its
check and `Watched` while next up is not unfinished.

This addendum replaces FR-24's first sentence and the `home-labels` row of States. It amends 007
FR-13 (FR-25), and 007's Errors and edge cases rows 'A series whose last episode is watched, with
earlier ones not watched' and 'Every episode is watched, next up has wrapped to S1, E1, and X is
pressed on S1, E1' (the shelf tile shows its short meta, FR-25), as the Summary lists.

### Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-25 | Shelf labels | Amends 007 FR-13: a series tile on a shelf row, or in the shelf grid, shows its short meta (004 FR-6: `<s> seasons` or `<e> episodes`), never a next-up label. When every episode of the series is watched and next up is not unfinished, it shows the check and `Watched` in place of the short meta, as 007 FR-13 says. When every episode is watched and next up is unfinished (a rewatch stopped partway at next up), it shows the short meta; a saved position on any other episode does not change the label. Film tiles are unchanged (FR-14). |
| FR-26 | Continue watching labels | Replaces FR-24's first sentence: a series tile in Continue watching shows its tint, its name and its next-up label (007 FR-13: `S<n>, E<e>`, `E<e>` or `Up next`), never `Watched`, also when every episode is watched. FR-24's other sentences hold. For a film, both tiles show the same bar and check. For a series, the two tiles show different labels, and each follows the same progress. |

### Errors and edge cases

| Case | Behaviour |
| --- | --- |
| A series under way | Its Continue watching tile shows `S<n>, E<e>`. Its shelf tile shows `<s> seasons` or `<e> episodes` (FR-25, FR-26). |
| A series with every episode watched whose next up wrapped and is not unfinished | It is not in Continue watching. Its shelf tile shows the check and `Watched` (FR-22, FR-25). |
| A finished series rewatched and stopped partway, that episode still next up | Its Continue watching tile shows the next-up label. Its shelf tile shows its short meta, with no check (FR-25). |
| A finished series rewatched, an episode before its last played to its end | In Continue watching with next up's label; its shelf tile shows the check and `Watched` (FR-22, FR-25, FR-26). |
| A series whose next up wrapped to a first episode that is not unfinished, while some episodes stay unwatched | It is not in Continue watching. Its shelf tile shows its short meta (FR-22, FR-25). |
| An episode marked on the series page, then B | The shelf tile shows `Watched` when, after the mark, every episode is watched and next up is not unfinished, and the short meta otherwise (FR-25). |

### UI tests

This replaces the `home-labels` row of States:

| State | What it shows |
| --- | --- |
| `home-labels` | The same progress as `home-continue`, with the `Anime` row focused at its end: Steins;Gate `2 episodes`, That Time I Got Reincarnated as a Slime `Watched` with its check, Vinland Saga `2 seasons`, ぼっち・ざ・ろっく！ `2 episodes`, 葬送のフリーレン its short meta. |

`home-continue` keeps its Continue watching labels. Any series tile of a shelf row it shows below
that row shows its short meta. The pixel hashes of `home-labels` and of any other state that shows a
shelf tile of a series with progress change with FR-25; `home-continue`'s does not. Run `cargo xtask
ui-diff` before updating them. Layer B's `to-continue` step is unchanged: it shows the Continue
watching row, whose tile keeps its next-up label.

### Acceptance criteria

**Automated** (the verification command of AGENTS.md)

- Through `App`: for one series with a next up, its Continue watching tile shows the next-up
  label, and its shelf-row tile and its shelf-grid tile show its short meta (FR-25, FR-26).
- A fully watched series shows the check and `Watched` on its shelf tile. A rewatch stopped
  partway and a wrapped series that is not fully watched show the short meta (FR-25).
- A finished series rewatched, an episode before its last played to its end, is in Continue
  watching with next up's label, never `Watched`, and its shelf tile shows the check and
  `Watched` (FR-22, FR-25, FR-26).
- After an episode is marked on the series page and B is pressed, the shelf tile follows FR-25.
- `home-labels` and `home-continue` match the descriptions above at every profile (UT-38).
  `cargo xtask ui-evidence` is opened and recorded as `rules/ui-testing.md` requires.

**On a device** (verified by the owner)

- On the Legion Go 2, no shelf row shows `S<n>, E<e>` or `Up next`. Those labels show only in
  Continue watching.

### Decisions

- **Progress in one place.** Continue watching shows where the user is, and a shelf shows what is
  there, so the two rows never repeat a series' progress; a film shows its bar and check on both its
  tiles (FR-26). `Watched` stays on the shelf because a finished
  series appears nowhere else unless it is being rewatched, and the check tells it from one never played (owner, 26 Dec 2026).
- **The grid follows the rows.** A one-shelf library shows Continue watching above its grid
  (FR-4), so the grid's tiles follow FR-25 as rows do (owner, 26 Dec 2026).
