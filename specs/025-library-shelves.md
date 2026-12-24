---
id: "025"
title: "Library Shelves"
status: draft
created: 2026-12-24
amends: ["001", "003", "004", "005", "006", "007", "009", "012", "015", "016", "019", "020", "022"]
---

# 025: Library Shelves

Dec 24, 2026 · @Marco Vermeulen

## Summary

Shuriken grows from one folder of anime into a whole library: anime, TV series, anime films and
other films side by side, in a hundred series or more. It still reads the library from its
folders, and still assumes the user keeps them in order. It adds one level above the series, the
**shelf**, and gives each shelf a **kind**: series or films.

- **Shelves from folders.** With several folders on the command line, each is a shelf. With one
  folder, its subfolders become shelves when none of them looks like a series (`~/Videos` holding
  `Anime/`, `TV Shows/` and `Anime Movies/`), and otherwise the folder is the only shelf, as
  before (`~/Videos/Anime`).
- **Films by shape.** A shelf whose every item is a single video is a films shelf. Its films play
  from their tiles, show a tidied title and their year, and never suggest a next film. The
  `Movies` folder of `specs/007-watch-progress.md` stops being special.
- **A home screen of rows.** The browse screen becomes two screens. The home screen stacks a
  `Continue watching` row and one row per shelf, and moves between them with Up and Down. A on a
  series opens its series page: today's name, season pills and episode grid, without the series
  row. A library of one shelf shows it as a grid of tiles instead of one long row.

On the owner's Legion Go 2, `~/Videos` holds 13 anime series, 19 TV series and 21 anime films. Today
it shows as three "series" named `Anime`, `Anime Movies` and `TV Shows`, whose "seasons" are the
real series. With this spec it shows as three shelves.

It needs `specs/020-back-to-next-up.md`, `specs/022-skip-countdown.md` and
`specs/023-desktop-window.md` implemented first.

This spec overrides:

- `specs/001-steel-thread.md`: it amends FR-1 (several media folders, FR-1), FR-3 (the scanning
  message with several folders, FR-29), the Errors and edge cases rows 'No folder argument',
  'Folder does not exist or cannot be read' and 'Folder holds no video files' (FR-1, FR-29), and
  the decision 'Error lines' (the usage text, FR-1).
- `specs/003-ui-test-harness.md`: it amends FR-3, the test library (UI tests), as 005 overrode it.
- `specs/004-library-grouping.md`: it amends FR-1 and FR-3 (series inside a shelf, FR-5), FR-5,
  FR-6 and FR-7 (films, FR-7 to FR-9), FR-8 (shelves, FR-12), the out-of-scope item 'Parsing
  series or season names out of file names' (film titles, FR-7), and the Errors and edge cases
  row 'A real folder reachable by more than one path (links)' (FR-2). It replaces the Errors and
  edge cases row 'Only loose videos in the media folder' (FR-6) and amends the decision 'Folders,
  not names, make series' (FR-4).
- `specs/005-browse-screen.md`: it replaces the Summary's single screen, items 1 and 2 of Layout
  and the paragraph after Layout's list (FR-17 to FR-21, FR-30), FR-1, FR-2, FR-4, FR-7, FR-8,
  FR-9 and FR-12 (FR-22 to FR-28, FR-30 to FR-34), and its Controls by screen table. It amends
  items 3 to 6 of Layout (the series page, FR-30), FR-3, FR-5 and FR-6 (FR-22, FR-23, FR-32), FR-10
  (FR-35), FR-13 (FR-29), the Errors and edge cases rows 'A series with one season', 'Fewer series
  than `tiles-per-row`', 'The played file fails' and 'A scan finds no videos', its UI tests'
  states, Layer B steps and fit rules (UI tests), and replaces the decisions 'The selected series
  follows the focus' and 'Three zones, not a free grid'.
- `specs/006-playback-overlays.md`: it amends FR-5, the heading, for films (FR-16), and the keys of
  its `play` step (UI tests).
- `specs/007-watch-progress.md`: it replaces the Scope items 'A `Movies` folder of unrelated films
  (FR-14)', 'A "continue watching" row, or any sorting by recent play' and 'Films beyond the
  `Movies` folder of FR-14', the term 'Movies', FR-11 (FR-24), FR-14 (FR-10, FR-13), its Errors
  and edge cases row 'A film in Movies ends, or is marked watched', and the decisions 'Films wait
  for their own spec' and 'A mark in Movies makes its film last played' (FR-13). It amends FR-1
  (keys under several roots, FR-11), FR-9 (films, FR-13), FR-10 (opening a series page, FR-31),
  FR-13 (tiles in Continue watching, FR-38), FR-15 (the series page and the home screen, FR-35),
  FR-16 (film tiles, FR-13), FR-18 (the home screen's hints, FR-28), its Controls by screen table,
  its Errors and edge cases row 'The same relative path in two media folders' (FR-11), and its UI
  tests' states (UI tests).
- `specs/009-flatpak-package.md`: it amends FR-6 (several folders, FR-1) and the Errors and edge
  cases row 'No folder argument, and no Videos folder is configured or it does not exist' (the
  usage text, FR-1).
- `specs/012-natural-controls.md`: it amends FR-11 (B on the home screen, FR-26), FR-14 (the tile
  Cancel focuses, FR-24) and FR-19 (the home screen's rows, FR-22), replaces FR-15 (FR-28) and its
  Controls by screen table, and replaces its `quit` state and its `ask-quit` step (UI tests).
- `specs/015-steady-grid.md`: it amends the terms 'Season change' and 'Grid area' and FR-3 (the
  series page, FR-30, FR-31), and replaces UT-19 and UT-21 (UT-38).
- `specs/016-demo-library.md`: it amends the term 'Film': a film is a file of the list inside
  `Films/`, and Shuriken treats a films shelf as films (FR-6, Scope).
- `specs/022-skip-countdown.md`: it amends FR-8: the demo series lies at `Anime/Gantz/` (Scope),
  and NFR-3 (NFR-3).
- `specs/019-skip-hints.md`: it amends the term 'Next episode', FR-4, FR-5 and FR-6 (films in a
  films shelf, FR-15) and FR-16 (the focus of FR-35).
- `specs/020-back-to-next-up.md`: it replaces FR-1 to FR-4 (FR-31, FR-33) and UT-30 (UT-38).

## Scope

**In scope**

- One or more media folders on the command line.
- Shelves: finding them from the folders, their names, order and kind.
- Films: which videos are films, their title, year, tint and order, and how they play, resume,
  mark and skip.
- The home screen: the Continue watching row, one row per shelf, the shelf grid of a one-shelf
  library, their focus, scroll, touch and hints.
- The series page: the series name, pills and grid on a screen of their own, opened from the
  home screen.
- Where the focus lands after playback, on either screen.
- `library` and `shelf` report lines.
- The UI tests and the test library for both screens.
- The demo library of `specs/016-demo-library.md`: it follows the test library (016 FR-1), so it
  holds `Anime/`, `Films/` and `TV Shows/`. This amends 016's term 'Film': a film is a file of the
  list inside `Films/`. It amends 022 FR-8: the demo series lies at `Anime/Gantz/`. The owner
  deletes `~/Videos/Demo` before the first build after this change.

**Out of scope**

- Artwork, online metadata and episode titles from file names or tags. The shapes stay 2:3 and
  tinted, ready for artwork (`rules/design.md`, RULE-102).
- Choosing a shelf's kind, name or order by hand, or any settings screen.
- Jumping by letter, search and sorting options.
- Nested shelves: a shelf holds series or films, never shelves.
- Following progress across a change of media folder: the keys stay as they are and are not
  migrated (FR-11).

## Terms

- **Root:** a folder given on the command line, or the Videos folder when none is given
  (`specs/009-flatpak-package.md`, FR-6).
- **Shelf:** a named group of items on the home screen, read from a folder (FR-3, FR-4).
- **Item:** what a shelf holds: series, in a series shelf, or films, in a films shelf (FR-6).
- **Film:** an item of a films shelf: one video, played from its tile.
- **Holds a video:** a folder holds a video when the scan found a video in it, at any depth.
- **Season-named:** a folder whose whole name, ignoring case, is `Specials`, or `Season`,
  `Series` or `S` followed by one to four digits, with or without one space between: `Season 1`,
  `Season 01`, `S1`, `Series 2`.
- **Looks like a series:** a folder that has a season-named subfolder that holds a video, or that
  directly holds a video whose file name gives an episode number (004 FR-4).
- **Film-shaped:** a video directly inside a shelf's folder, or a folder directly inside it that
  directly holds exactly one video, whatever its subfolders hold.
- **Home screen:** the screen of rows that shows after a scan (FR-17).
- **Series page:** the screen of one series' seasons and episodes (FR-30).
- **Continue watching:** the row of series and films to carry on with (FR-36).
- **Shelf grid:** the only shelf of a one-shelf library, shown in lines of tiles (FR-19).
- **Line:** one row of tiles across the screen: a whole row, or one line of the shelf grid.
- **Rows area:** the band of the home screen from half a `tile-gap` above the line `section-gap`
  below the header, down to the hint bar, or the error banner while it shows (FR-21).
- **Current tile:** the tile a row's focus returns to: the tile last focused in that row, or its
  first tile (FR-22).

## Functional requirements

All of FR-1 to FR-12 are core logic, without Slint, mpv or gamepad types (`rules/architecture.md`,
RULE-004), and are tested from fixture folders (`rules/testing.md`, RULE-003).

### Library

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Roots | Amends 001 FR-1 and 009 FR-6: every command-line argument is a root, so Shuriken takes one media folder or more. With none, the Videos folder is the only root, as before. Every root must exist and be readable. If one is not, Shuriken reports the first that fails, in command-line order, as 001 does for an unreadable folder (`Error: <path>: <reason>`), and exits with status 1 before any window. Two roots that are the same folder, or one inside the other, are compared by their real paths after following links. The later argument gives `Error: <path>: given twice`, and a root inside another gives `Error: <path>: inside <other>`, with the same exit. Without an argument and without a Videos folder, the usage text is `usage: shuriken <media-folder>...`. |
| FR-2 | Scan | Each root is scanned as 001 FR-2 says, and the scan hands over one complete list for all of them (001 FR-3). Amends 004's row 'A real folder reachable by more than one path (links)': a real folder that links make reachable from several roots is scanned once. It belongs to the root it lies in, when it lies in one. Otherwise it belongs to the first root, in command-line order, that links to it, and within that root to the link that comes first in natural order. |
| FR-3 | Several roots | With more than one root, each root is one shelf, named after the root folder's own name, in command-line order. A root in which the scan finds no video is a shelf with no items. Its row shows its heading and, in place of tiles, `No videos were found in <path>` in caption. It takes no focus: Up, Down and FR-24 pass over it. It is a series shelf, and its `shelf` line reads `kind=series items=0`. |
| FR-4 | One root | With one root, the folders directly inside it are shelves when at least one of them holds a video and none of those that hold a video looks like a series (Terms). Each folder directly inside the root that holds a video is then a shelf named after it, in natural order (004 FR-3). The videos directly inside the root, if any, form one more shelf, named after the root folder, after the others. Otherwise the root is the only shelf, named after the root folder. Amends 004's decision 'Folders, not names, make series': a folder above the series, such as `~/Videos` above `~/Videos/Anime`, shows as shelves, not as one series. |
| FR-5 | Inside a shelf | Amends 004 FR-1 to FR-3: inside a shelf, the shelf's folder takes the place of 004's media folder. Each folder directly inside it that holds a video is an item, and each video directly inside it is an item of its own. In a series shelf, 004 FR-1 to FR-7 group, order and label the series as before. The shelf of a root's loose videos (FR-4) holds only those videos. |
| FR-6 | Kind | A shelf whose every item is film-shaped (Terms) is a films shelf. Every other shelf is a series shelf. In a films shelf, each item is a film: the loose video, or the one video directly inside the folder. Videos inside a film folder's subfolders are its extras and are left out of the library. In a series shelf, every item is a series as 004 says, also one that holds a single video. Replaces 004's row 'Only loose videos in the media folder': a root that holds only loose videos is one films shelf. |
| FR-7 | Film title | A film's title comes from its source name: the loose video's file name without its extension, or the film folder's name. When the name holds no space, every `.` and `_` becomes a space; otherwise only `_` does. With a year (FR-8), the title is the text before the year; without one, it is the whole name. Every bracketed group is then removed from the title, as 004 FR-4 removes them. Runs of spaces become one space. Leading spaces are removed, and trailing spaces, `-`, `.`, `,`, `(` and `[` are removed until none is left. An empty title is the source name unchanged. Amends 004's out-of-scope item 'Parsing series or season names out of file names' for films only. |
| FR-8 | Film year | A film's year is the last run of exactly four digits, from 1900 to 2099, in its source name after FR-7's change of `.` and `_`, that has no letter or digit directly before or after it and at least one letter or digit somewhere before it. A name without such a run has no year. |
| FR-9 | Film order and tint | Amends 004 FR-3 and FR-7: a films shelf sorts its films by title in natural order (004 FR-3), then by year, then by path. A film's tint index is the 32-bit FNV-1a hash of its title, as 004 FR-7 hashes a series' name. |
| FR-10 | No special names | Replaces 007 FR-14 and its term 'Movies': no folder name has a meaning of its own. A folder named `Movies` is a shelf, series or season like any other, and holds films only when FR-6 makes it a films shelf. |
| FR-11 | Keys | Amends 007 FR-1: an episode's or film's progress belongs to its path relative to its root. In a one-root library of shelves, the key starts with the shelf's folder (`Anime/Bleach/Season 1/Bleach - 001.mkv`), as it did before this spec. With several roots, the same relative path under two roots shares its progress, as 007 lets two media folders share it. A change of root, such as from `~/Videos/Anime` to `~/Videos`, changes every key, and the old progress shows again only when the old root is used again. |
| FR-12 | App | Amends 004 FR-8: when a scan finishes, `App` builds the shelves from the scanned videos alone, their paths and sizes, and exposes them read-only. Every shelf has its name, kind and items. Every film has its title, year, tint index and video, and can be played. While a video plays, `App` tells whether it is a film or an episode, and which. |

Film titles from the owner's library and the test library:

| Source name | Title | Year |
| --- | --- | --- |
| `Kiki's.Delivery.Service.2014.1080p.BluRay.x264-WiKi` | Kiki's Delivery Service | 2014 |
| `Castle in the Sky (1986) RM (1080p BluRay x265 Garshasp)` | Castle in the Sky | 1986 |
| `My.Neighbor.Totoro.1988.1080p.BluRay.X264-AMIABLE` | My Neighbor Totoro | 1988 |
| `Blade Runner 2049 (2017)` | Blade Runner 2049 | 2017 |
| `2001 A Space Odyssey (1968)` | 2001 A Space Odyssey | 1968 |
| `Evangelion 3.33` | Evangelion 3.33 | none |
| `Koe no Katachi - A Silent Voice` | Koe no Katachi - A Silent Voice | none |
| `[Group] Perfect Blue [1080p]` | Perfect Blue | none |

### Films

| ID | Area | Requirement |
| --- | --- | --- |
| FR-13 | Film | Replaces 007 FR-14 and amends 007 FR-9 and FR-16: a film has no next up and no series order. A or a tap on its tile plays it, resuming as 007 FR-8 says, and its stop follows 007 FR-3 to FR-5. X, `w` or a long press on its tile toggles it as 007 FR-16 does in a series with no next up: a film marked watched takes a last-played time, and clearing the mark on a film never played removes that time. A mark changes only its film. |
| FR-14 | Film tile | A film tile has the shape, tint and focus look of a series tile (005 Layout item 2, `rules/design.md`, RULE-003), with its title (headline, at most three lines, then elided) above its meta line (caption). The meta line is the film's year, or its file size in 004 FR-6's format when it has no year. An unfinished or watched film shows 007 FR-12's progress bar and check, placed as on a card inside the tile's text padding: the check `icon-gap` before the meta line, in `text-on-tile`, and the bar's rail in `track`, filled in `text`, on a focused tile too. |
| FR-15 | Skip hints | Amends 019's term 'Next episode', FR-4, FR-5 and FR-6: what 019 says of a film in Movies holds for a film of a films shelf. A film has no next episode. Its inner credits and end run may last up to 900 s, and without an end from its chapters it has no end. A single-video series of a series shelf is an episode, as every other video of a series shelf is. |
| FR-16 | Heading | Amends 006 FR-5: while a film plays, the heading shows its title in the title role, without the line above it. |

### Home screen

| ID | Area | Requirement |
| --- | --- | --- |
| FR-17 | Screens | Replaces 005's single screen: the browse screen is now two screens, the home screen and the series page. After a scan finds videos, the home screen shows. |
| FR-18 | Rows | Replaces item 2 of 005's Layout: below the header, the home screen shows the Continue watching row when it has items (FR-36), then one row per shelf, in shelf order. A row is its heading, the shelf's name or `Continue watching`, in the control role and `text`, on one line ending in "…" when too long. `shelf-heading-gap` (new token, 12 px at the reference) lies below the heading, then the row's tiles: series and film tiles as 005 Layout item 2 sizes them, `tiles-per-row` across, in a line that scrolls sideways. A row with fewer tiles than fit keeps their size and places them from the left. Rows lie `section-gap` apart. |
| FR-19 | Shelf grid | When the library has one shelf, its row wraps: below its one heading, its tiles fill lines of `tiles-per-row`, as many as it needs, `tile-gap` apart. The Continue watching row, when it has items, stays a row above it. |
| FR-20 | Header | Replaces item 1 of 005's Layout: on the left, the wordmark as before. On the right, in caption: the root in 005's `~` form, or `<n> folders` with several roots, then, once a scan has finished, ` · <s> series · <f> films`. The films part is left out when there are no films, and the series part when there are films but no series. `1 series` and `1 film` are singular. When the line runs out of room, the root is cut short with "…"; the counts always show whole. |
| FR-21 | Page scroll | Replaces the paragraph after 005's Layout list: the rows area runs from half a `tile-gap` above the line `section-gap` below the header, down to the hint bar, or to the error banner while it shows. The page scrolls vertically so the focused tile's line, or the row's heading when the line is the row's first, starts `section-gap` below the header. Lines below may be cut by the rows area's bottom edge. Nothing on the home screen draws outside the rows area, during a scroll too. The vertical scroll and each row's sideways scroll animate over `focus-duration` (`rules/design.md`, RULE-201), and a row scrolls sideways as 005's series row did to keep its focused tile in view. |
| FR-22 | Focus | Replaces 005 FR-1, FR-2 and FR-4, and amends 005 FR-3 and 012 FR-19: on the home screen exactly one tile has focus. Every row has a current tile (Terms), kept while the home screen shows and across visits to a series page and to playback. Left and Right move one tile within a row and stop at its ends. Up and Down move to the current tile of the row above or below, and have no effect on the first and last rows. In the shelf grid, Up and Down move one line, keeping the column, or to the last tile when the line below is shorter, and Left and Right flow across lines as 012 FR-19 does in the episode grid. Up from the shelf grid's first line goes to the Continue watching row's current tile, and Down from that row goes to the tile last focused in the shelf grid, or its first. The left stick moves as 005 FR-3 says. |
| FR-23 | Page | Amends 005 FR-6: LB and RB move `tiles-per-row` tiles within a row, stopping on its first or last tile. In the shelf grid they move as many lines as show whole with the focused line at the top of the rows area, at least one, keeping the column, and stop on the first or last line as 005 FR-6 does. |
| FR-24 | Startup | Replaces 007 FR-11 and amends 012 FR-14: after a scan finds videos, the first tile of the Continue watching row has focus, or the first tile of the first shelf when that row has no items. The page shows that tile's row at the top. |
| FR-25 | A | Replaces 005 FR-7 on the home screen: A on a series tile of a shelf opens its series page (FR-31). A on a film tile, in a shelf or in Continue watching, plays the film (FR-13). A on a series tile in Continue watching plays its next up, from its saved position by 007 FR-8, as if chosen in its grid. |
| FR-26 | B | Amends 012 FR-11: B, Esc or Backspace on the home screen opens the quit dialog, wherever the focus is. 012 FR-12 to FR-14 are unchanged. |
| FR-27 | Touch | Replaces 005 FR-9 on the home screen: a tap on a tile focuses it and acts as A on it. A long press on a film tile toggles it (FR-13) and focuses it; on a series tile, it acts as a tap when released (007 FR-16). A drag that starts by moving farther sideways than up or down scrolls the row it started on sideways; any other drag scrolls the page up or down. Neither moves the focus. When a drag ends with the focused tile off screen, the focus moves: after a sideways drag, to the visible tile of that row nearest its middle, the left one when two tie; after a vertical drag, to the first line from the top that shows whole, on its row's current tile when that shows, or on the visible tile nearest its middle otherwise, and in the shelf grid on the focused column's tile, or the line's last tile when it is shorter. A tap reaches a tile only on its visible part. |
| FR-28 | Hints | Replaces 005 FR-12 and 012 FR-15 on the home screen, and amends 007 FR-18. On a series tile of a shelf: A Open, LB RB Page, B Quit. On a series tile in Continue watching: A Play, LB RB Page, B Quit. On a film tile: A Play, LB RB Page, X Watched, B Quit, with `Unwatched` in place of `Watched` when the film is watched. The quit dialog's hints, and B Quit while no tile shows, are as 012 FR-15 says. |
| FR-29 | Messages | Amends 005 FR-13 and 001 FR-3: while scanning, and when a scan finds no videos, the home screen shows only the header and 001's message. With several roots, `<n> folders` stands for the folder in both messages (`Scanning 3 folders…`, `No videos were found in 3 folders`). The error banner shows above the hint bar on either screen and takes its height from the rows area or the grid. |

### Series page

| ID | Area | Requirement |
| --- | --- | --- |
| FR-30 | Layout | Amends items 3 to 6 of 005's Layout and replaces the paragraph after its list: the series page shows the header, with the shelf's name in place of the root and its counts, cut short with "…" when too long; then the series' name in display and its meta line in body; then its season pills when it has more than one season; then the episode grid down to the hint bar, or to the error banner while it shows, with only whole card rows (005, Decisions); then the hint bar, with the position (`5 of 28`) while the grid has focus. The layout is the same whichever zone has focus: the page never scrolls. Amends 015's term 'Grid area': the grid area no longer moves with a page scroll. |
| FR-31 | Opening | Amends 007 FR-10 and 015's term 'Season change' and FR-3, and replaces 020 FR-1 to FR-4: opening a series page with a next up selects next up's season and focuses next up's card in the grid, with its row on top (007, Decisions, 'Next up's row on top'). Opening one without a next up selects the season and focuses the card last focused on that series' page during the run, or its first season and first card. The focus always opens in the grid. Opening a page is a season change (015), and its pill line shows at once with its selected pill in view (015 FR-3). |
| FR-32 | Zones | Amends 005 FR-3 to FR-6: the series page has two zones, the pills and the grid. Up from the grid's top row goes to the selected pill, and has no effect when there are no pills. Down or A on the pills enters the grid on the card last focused in the selected season since the page opened, else on next up's card when the season is next up's, else on its first card. This replaces 005 FR-5 and the entering rule of 007 FR-10 on the series page. Up from the pills has no effect. Left, Right, LB, RB, X and `w` act in the pills and the grid as before, and A on a card plays it (005 FR-3, FR-6, FR-7, 007 FR-16, 012 FR-19). |
| FR-33 | Back | Replaces 005 FR-8 and 020 FR-1 to FR-4: B, Esc or Backspace in the pills or the grid, and a tap on the series' name, leave the series page for the home screen. The focus goes to the tile the page was opened from, which stays its row's current tile, with that row at the top. The next opening of the page follows FR-31 again, so a series with a next up opens on it. |
| FR-34 | Hints | The pills' hints stay A Episodes, B Back (005 FR-12), and the grid's stay 018's grid rows (018 FR-5). |
| FR-35 | Return | Amends 005 FR-10, 007 FR-15 and 019 FR-16: an episode played from the series page returns to it, with the focus that 005 FR-10, 007 FR-15 and 019 give. A video played from the home screen returns to the home screen, with Continue watching rebuilt (FR-37). A film played from a shelf keeps the focus on its tile. A series or film played from Continue watching is focused on its tile there, at the place FR-37 gives it, or, when it has left the row, on its tile in its shelf. The focused tile's row is at the top. Back after a playback error does the same, with the error banner. |

### Continue watching

| ID | Area | Requirement |
| --- | --- | --- |
| FR-36 | Items | Replaces 007's out-of-scope item 'A "continue watching" row': the Continue watching row holds every series with a next up whose tile does not read `Watched` (007 FR-13), and every unfinished film (007, Terms), among the items the scan found. They are ordered by last-played time, newest first. A series takes its last-played episode's time, and a film its own. Items without a last-played time come after those, in shelf order. With no items, the row and its heading do not show. |
| FR-37 | Rebuilt | The row is worked out again each time the home screen comes to show: after a scan, when playback returns to the home screen, and after leaving a series page. It is never rebuilt while the home screen shows, so a mark on the home screen adds or removes no tile. A marked tile updates its label, bar and check at once. After a rebuild, the row's current tile is the same item's tile at its new place, or the row's first tile when that item has left the row. |
| FR-38 | Tiles | Amends 007 FR-13: a series tile in Continue watching shows its tint, name and next-up label, as on its shelf. A film tile shows as FR-14 says. A tile in the row and the same item's tile on its shelf show the same progress, and a mark on either changes both. |

### Diagnostics

| ID | Area | Requirement |
| --- | --- | --- |
| FR-39 | Library | When a scan finishes, before the `startup` line, the report records one `library` line with `roots=<n>`, `shelves=<n>`, `series=<n>`, `films=<n>` and `layout=rows` or `layout=grid` (the shelf grid), and then one `shelf` line per shelf, in shelf order, with `name=<name>`, `kind=series` or `kind=films`, and `items=<n>`. A name holding a space is written in double quotes (001 FR-19). |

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

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| One root holding `Anime/`, `TV Shows/` and `Anime Movies/`, the last with only loose films | Three shelves in that order. `Anime Movies` is a films shelf (FR-4, FR-6). |
| One root holding only series folders (`~/Videos/Anime`) | `Bleach/Season 1/` looks like a series, so the root is one series shelf, shown as the shelf grid (FR-4, FR-19). |
| One root holding only loose videos | One films shelf named after the root, as the shelf grid (FR-6). |
| One root holding shelf folders and a few loose videos | The loose videos form a last shelf named after the root (FR-4). |
| A shelf folder holding a loose video with an episode number (`Anime Movies/Show - 01.mkv`) | `Anime Movies` looks like a series, so the root is one shelf, as before this spec (FR-4). |
| A shelf folder with a season-named folder directly inside it (`Anime/Season 1/`) | The same: the root is one shelf. |
| A root of series folders whose seasons are not season-named (`Bleach/Part 1/`) and which hold no numbered loose video | No folder looks like a series, so each series shows as a shelf of its seasons. Passing the root's parent, or several roots, or naming the seasons `Season <n>` shows it as meant. |
| A film folder with an `Extras/` folder of videos | The film is film-shaped; its extras do not show (FR-6). |
| A film split into two files in one folder (`CD1`, `CD2`), or a franchise folder of several films | The folder is not film-shaped, so the shelf is a series shelf and the folder a series. |
| A shelf of series and one loose film | A series shelf; the film is a series of one episode, as before. |
| A shelf folder whose only item is a folder holding one video | A films shelf of one film, as its one item is film-shaped (FR-6). |
| A film name with no year, or a year only at its start (`2001.mkv`) | No year: the title is the tidied name, and the meta line the file size (FR-7, FR-8, FR-14). |
| A film name that ends in a number that reads as a year (`Blade Runner - Black Out 2022`) | The number is taken as the year: `Blade Runner - Black Out`, `2022` (FR-7, FR-8). |
| A film name that tidies to nothing (`(2019).mkv`) | The title is the name unchanged (FR-7). |
| One of several roots holds no video | Its row shows its heading and the message of FR-3, and takes no focus (FR-3). |
| Two roots with the same folder name | Two shelves with the same name, in command-line order (FR-3). |
| The same relative path under two roots | The two share progress (FR-11). |
| A root given twice, or inside another root | `Error: <path>: given twice` or `Error: <path>: inside <other>`, exit 1, no window (FR-1). |
| One of several roots missing or unreadable, such as an unmounted SD card | `Error: <path>: <reason>` for the first in command-line order, exit 1, no window (FR-1). |
| Inside the Flatpak, a root outside the Videos folder | Unreadable unless granted, as 009 says for one folder (FR-1). |
| A library of one shelf and no progress | The shelf grid alone, its first tile focused (FR-19, FR-24). |
| Fewer tiles in a row than `tiles-per-row` | Amends 005's row: they keep their size and sit at the left (FR-18). |
| A series with one season | Amends 005's row: its series page has no pills, and Up from the grid's top row has no effect (FR-32). |
| A scan finds no videos | Amends 005's row: FR-29's message; no tile has focus, every move has no effect, and B opens the quit dialog (012 FR-11). |
| The played file fails | Amends 005's row: back to the screen it was played from, with the error banner and the focus of FR-35. |
| A film marked watched in Continue watching | It stays in the row with its check and full bar until the row is next rebuilt, then leaves it (FR-37). |
| The last episode of a series in Continue watching plays to its end, every other episode watched | Its tile would read `Watched`, so it leaves the row, and the focus goes to its tile in its shelf (FR-35, FR-36). |
| A film in a films shelf ends, or is marked watched | Replaces 007's row: only that film changes, and the focus stays on its tile (FR-13, FR-35). |
| `Next Episode` (019 FR-15) during an episode played from Continue watching | The next episode plays. When playback returns, the series' tile in Continue watching is focused, with its new label (FR-35). |
| The window is resized (023) | The home screen lays out its rows again; the focused tile keeps the focus, and its line moves to the top of the rows area. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Startup | 001 NFR-6 still holds with shelves and Continue watching: the `startup` line shows `list_ready_ms` under 1000 for a 500-file library, and under 1500 for the owner's 673-file library of three shelves. |
| NFR-2 | Responsiveness | Press View, move the focus for 60 s along a shelf of at least 120 series and between rows, and press View again: the second `snapshot` line shows `ui_ticks/s` of 100 or more (005 NFR-1). A library folder holding `Anime/`, with 120 folders of two empty `.mkv` files named `<n> - 01.mkv` and `<n> - 02.mkv`, and `Films/`, with one empty `Film.mkv`, is enough. |
| NFR-3 | UI check | Amends 022 NFR-3: `cargo xtask ui-check` takes under 85 s on a warm build, and `cargo xtask ui-evidence` finishes all 10 profiles within 7 minutes, with this spec's steps. |

## UI tests

These tests use the harness and profiles of `specs/003-ui-test-harness.md`, the overrides of 005
and 007, and the fit rules of 005, 006, 007 and 012, unchanged except where this section overrides
them.

### Override of 003 FR-3: the test library

The test library's folders move into three shelf folders, so a run without arguments on it shows
three rows:

- **`Anime/`** holds every series folder of today's library, from `86 Eighty-Six` to
  `葬送のフリーレン`, with their files unchanged.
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
葬送のフリーレン.

### States

Layer A draws these states from the test library through the testable core. They replace 005's
`series`, `seasons-grid` and `last-page`, 007's `progress-series` and `progress-wide-labels`, and
012's `quit`.

| State | What it shows |
| --- | --- |
| `home` | As after a scan with no progress: the `Anime` row's first tile, 86 Eighty-Six, focused, its row at the top of the rows area, the `Films` row below, cut by the rows area where it does not fit. The header reads the root and `24 series · 7 films`. |
| `home-films` | The `Films` row focused on Akira: titles and years, Amélie from its folder's name, My Neighbor Totoro from its dotted name, and the `TV Shows` row below. |
| `home-end` | The `Anime` row focused on its last tile, 葬送のフリーレン, scrolled to show Spy x Family to 葬送のフリーレン. |
| `home-continue` | With progress seeded: the Continue watching row focused on its first tile, holding in order Pokémon `S12, E1`, Paprika unfinished with its bar, Tokyo Godfathers watched and unfinished, its check and its bar, Vinland Saga `S2, E1`, Steins;Gate `S1, E2` and ぼっち・ざ・ろっく！ `Up next`; the `Anime` row below. |
| `home-labels` | The same progress, with the `Anime` row focused at its end: Steins;Gate `S1, E2`, That Time I Got Reincarnated as a Slime `Watched` with its check, Vinland Saga `S2, E1`, ぼっち・ざ・ろっく！ `Up next`, 葬送のフリーレン its short meta. |
| `home-film-progress` | The same progress, with the `Films` row focused on Paprika: Paprika unfinished, Perfect Blue watched with its check and a full bar, Tokyo Godfathers watched and unfinished; the hint X Watched. |
| `one-shelf` | The library of the `Anime` folder alone, with no progress: the shelf grid under the heading `Anime`, its first tile focused, its second line below, the header reading `22 series`. |
| `one-shelf-line-2` | The shelf grid focused on its seventh tile, its line at the top. |
| `series-page` | Attack on Titan's series page as A opens it: the shelf name in the header, the series' name and meta line, its pills with `Season 1` selected, the grid focused on its first card. |
| `seasons` | Remade: Attack on Titan's series page with its pills focused. |
| `many-seasons` | Remade: Pokémon's series page, the pill of its last season focused, the pill line scrolled to show it whole. |
| `long-season` | Remade: One Piece's series page, its grid focused one page down. |
| `failed` | Remade: Attack on Titan's series page after one of its episodes failed to play: that card focused, the error banner showing. |
| `progress-grid`, `progress-focused-watched`, `progress-no-overline` | Remade on the series page, otherwise as in 007. |
| `scanning`, `empty`, `quit-empty` | Remade only where their pixels change. |
| `quit` | The `home` state with the quit dialog, Cancel focused, and the hints A Select, B Cancel. |

### Layer B steps

These steps replace 005's steps, the keys of 006's `play` step and 012's `ask-quit` step, in
`xtask/ui-steps.txt`. 006's and 007's steps from `pause` to `unmark` are unchanged, and run
between `play` and `to-continue`.

| Step | Keys | Shows |
| --- | --- | --- |
| `start` | none | The `home` state. |
| `move-right` | Right | Attack on Titan focused. |
| `open-series` | Return | Attack on Titan's series page, its grid focused on the first card. |
| `to-seasons` | Up | Its pills focused. |
| `back` | Escape | The home screen, Attack on Titan focused. |
| `to-long-season` | Page_Down Page_Down Right Return | One Piece's series page, its grid focused. |
| `page-down` | Page_Down | One Piece's grid a page further. |
| `to-films` | Escape Down | The home screen, the `Films` row focused on Akira, the `Anime` row scrolled off above. |
| `to-last-page` | Up Page_Down Page_Down | The `Anime` row focused on 葬送のフリーレン, from One Piece, its current tile. |
| `play` | Return Return | 葬送のフリーレン's series page opens and its first episode plays. |
| `to-continue` | Escape Up | After `unmark`: the home screen, with the Continue watching row focused on 葬送のフリーレン and its next-up label. |
| `ask-quit` | Escape | The quit dialog over the home screen, Cancel focused. |

The keys assume the shelf and series order of the test library; if it changes, the keys change
with it so that each step still shows what this table says.

### Fit rules

Added to the fit rules of 005, 006, 007 and 012:

- **Must fit whole:** the header's counts, film years, and the focused row's heading and tiles.
- **May end in "…", never split mid-word:** row headings, film titles after three lines, and the
  shelf's name in the series page's header.
- **May be cut by scrolling:** tiles at the ends of a row, and lines at the rows area's bottom
  edge. The focused tile is never cut (005, Fit rules).
- **Against the rows area,** a focused tile is grown by `focus-scale` alone, so its shadow may be
  cut at the rows area's top, as 015 does for cards.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-36 | A | Each state above, drawn at every profile of 003, passes every layout check with the fit rules above and matches its pixel hash at that profile. |
| UT-37 | A | At every profile, halfway through `focus-duration` after Down from `home` and after RB in the `Anime` row: no drawn part of a tile or heading lies outside the rows area (FR-21). |
| UT-38 | A | Replaces 015 UT-19 and UT-21 and 020 UT-30: halfway through `focus-duration` after A on Attack on Titan, after A on Pokémon, and after Right on Attack on Titan's pills, every card is in its final place within the grid area and the pill line is in its final place (015 FR-1, FR-3, FR-4). |
| UT-39 | A | In `home`, `home-films`, `one-shelf` and `one-shelf-line-2`, at every profile, the focused tile's line, or its row's heading when the line is the row's first, starts `section-gap` below the header (FR-21). |
| UT-40 | B | `cargo xtask ui-check` passes with the steps above, under 006 UT-9's conditions and within NFR-3. |

## Changes to other documents

Made in the same change as the implementation:

- **`README.md`:** in What it does, "Groups your library" becomes: "**Groups your library.**
  Folders become shelves, series and seasons, and a shelf of single videos becomes films, so
  anime, TV series and films each get a row of their own. Episode numbers are read from file
  names." Add "**Picks up where you left off.** A Continue watching row puts the episode or film
  you are on first." In Install, after the example with one folder, say that several folders each
  become a shelf: `flatpak run io.github.marc0der.Shuriken ~/Videos/Anime /run/media/deck/sd/Films`.
  In Controls: "Move between series, seasons and episodes" becomes "Move between shelves, series,
  seasons and episodes", with the touch cell "Drag a row, the page or the episodes, tap a series or
  season"; "Play the selected episode" becomes "Play the selected episode or film", with the touch
  cell "Tap an episode or a film"; "Mark an episode watched or unwatched" gains "or film"; "Back to
  the series" becomes "Back to the home screen"; and Quit reads "B on the home screen, then Quit". The Mark row's touch cell becomes "Long press an
  episode or a film".
- **`rules/ui.md`:** RULE-002's Move (browse) touch cell becomes "Drag a row, the page or the
  episodes, tap a series or season"; Play (browse) becomes "Tap an episode or a film"; Mark watched
  or unwatched becomes "Long press an episode or a film"; and Quit becomes "B on the home screen,
  then Quit".
- **`rules/design.md`:** RULE-102 says tiles are also laid out in the home screen's rows and the
  shelf grid, `tiles-per-row` across, and that a film tile has the series tile's shape. RULE-003
  and RULE-101 say "series and film tiles" where they say "series tiles". RULE-005's role table
  gives display the use "Series name on the series page" and adds "row headings" to control.
- **`rules/diagnostics.md`:** a rule for the `library` and `shelf` lines of FR-39.
- **`rules/architecture.md`:** RULE-001's `shows` module groups videos into shelves, series,
  seasons, episodes and films, with their labels.
- **`docs/legion-go-2.md`:** the launch options example opens `/home/<user>/Videos`, which
  shows its shelves, and a second example passes two folders, each a shelf.
- **`docs/legion-go-2.md`:** step 3 of 'Add it to Steam' ends 'B on the home screen, then Quit,
  quits.'
- **`docs/design/README.md`:** the two Browse rows say the mockups show the single browse screen
  of 005 and 007, which this spec replaces with the home screen and the series page, and that the
  text wins until they are exported again.

For the owner, outside the change: export a home screen mockup and a series page mockup to
replace `docs/design/browse-series.png` and `docs/design/browse-episodes.png`.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings &&
cargo test --workspace && cargo xtask ui-check && cargo xtask hygiene`)

- From fixture folders: FR-1's errors (a missing root among several, a root given twice, a root
  inside another through a link) and the usage text; FR-2's link between two roots; FR-3's names
  and order; FR-4 for every row of Errors and edge cases that concerns one root, including the
  owner's layout of `Anime/`, `TV Shows/` and `Anime Movies/`; FR-5 and FR-6 for every film shape,
  extras and the split film; FR-10 with a folder named `Movies` in a series shelf and as a films
  shelf.
- FR-7 and FR-8 read every row of the film title table back, and every edge case row on film
  names. FR-9's order and tint have tests.
- FR-11: a library of shelves keeps the keys its root gave before this spec.
- Through `App::handle`: every cell of Controls by screen, each row's ends, the shelf grid's lines
  and its move to and from Continue watching, the current tile kept across a series page and
  playback (FR-22), FR-23's pages, FR-24's startup focus with and without progress, FR-25's three
  kinds of A, and B to the quit dialog (FR-26).
- Through `App::handle`: FR-31's opening with and without a next up, FR-32's zones with and
  without pills, FR-33's return to the opening tile followed by an opening on next up again, and
  FR-35's return for every source of playback, including a film that leaves Continue watching and
  a playback error.
- FR-36 to FR-38: the row's items and order, a fully watched series left out, an unfinished film
  in and a watched one out, items without a last-played time last, no rebuild while the home
  screen shows, and a mark on one tile shown on its twin.
- FR-13 to FR-16: a film has no next up and no `Next Episode`, its credits limit is 900 s and it
  has no fallback end, a mark changes only its film, and its OSD heading is its title alone.
- Every touch case of FR-27: taps, long presses, both kinds of drag and where the focus lands.
- FR-39's lines, with a quoted name.
- Through `App`, with three roots: the header reads `3 folders`, then ` · <s> series · <f> films`
  once the scan finishes; the message reads `Scanning 3 folders…`, and after an empty scan
  `No videos were found in 3 folders` (FR-20, FR-29).
- UT-36 to UT-40 pass, and `cargo xtask ui-evidence` gives every step at every profile, opened
  and recorded as `rules/ui-testing.md`, RULE-002 and RULE-003 require.
- `rules/design.md`'s Quality Gates find no literal in the UI of either screen.

**On a device** (verified by the owner)

- With no argument on the Legion Go 2, `~/Videos` shows the rows Continue watching (once something
  is played), `Anime`, `Anime Movies` and `TV Shows`, and the `shelf` lines read `kind=series`,
  `kind=films` and `kind=series`. Kiki's Delivery Service, Castle in the Sky and My Neighbor
  Totoro show tidied titles with their years.
- A on Naruto Shippuden opens its series page on next up; B returns to its tile; A on its tile in
  Continue watching plays next up at once.
- Started on `~/Videos/Anime`, Shuriken shows one shelf as a grid of tiles.
- Every control works with a gamepad, a keyboard and touch, on both screens.
- NFR-1 and NFR-2 hold in the session report.

## Decisions

- **One more level, not a free tree.** A shelf holds series or films, and a series holds seasons.
  A fixed depth keeps every screen predictable from a controller and keeps 004's rules for what
  lies inside a series. A deeper tree would need a way to go up and down levels, which a couch
  does not want.
- **Several roots, then one guess.** Several folders on the command line say plainly where the
  shelves are, as Jellyfin's libraries do, and need no guessing. With one folder, a single test
  tells shelves from series: a folder of series folders has `Season` folders or numbered episodes
  somewhere at its top, and a folder of shelves does not (owner, 24 Dec 2026). When the test
  fails, the folder is one shelf, which is what Shuriken showed before. Assumption: a shelf
  folder rarely holds a season-named folder or a loose numbered episode directly, and a folder of
  series rarely has neither in any of its series.
- **Films by shape, not by name.** A shelf of single videos is films whatever it is called, so
  `Anime Movies`, `Films` and `Movies` all work, and a `Movies` folder of franchise folders is
  read as what it is. The whole shelf must be film-shaped: one series of one episode among many
  stays a series, which keeps 007's decision that a count alone never makes a film (owner, 24 Dec
  2026).
- **Extras do not make a series.** A film folder in the Jellyfin and Plex layout keeps extras,
  trailers or featurettes in subfolders. Counting them would turn the whole shelf into series, so
  only the videos directly in a film folder count, and extras stay hidden. Assumption: a user who
  wants to watch extras keeps them as a series.
- **A light tidy for films.** Film files come from many sources, and a scene name such as
  `Kiki's.Delivery.Service.2014.1080p.BluRay.x264-WiKi` is unreadable on a tile. Cutting at the
  year removes the release tags without a list of tags to keep up, and the year moves to the meta
  line, where a series shows its count. Episode names are not tidied, since an episode shows its
  number (owner, 24 Dec 2026). Assumption: a name with no spaces uses `.` as its separator, and a
  name with spaces keeps its dots, as `Evangelion 3.33` does.
- **The last year, not the first.** Titles such as `2001 A Space Odyssey (1968)` or
  `Blade Runner 2049 (2017)` hold a number that reads as a year before the real one. Taking the
  last candidate, and never one at the start of the name, reads both. A title that ends in such a
  number, such as `Blade Runner - Black Out 2022`, loses it to the meta line, which is a cosmetic
  slip the user can fix by naming the year.
- **Natural order for shelves.** Detected shelves sort like everything else, and several roots
  keep the order the user gave, which is how to choose an order (owner, 24 Dec 2026).
- **No migration of progress.** A key relative to its root survives a moved card or a new mount
  point (007, Decisions, 'Relative paths as keys'). A library of shelves read from one root keeps
  the keys that root gave before, so the owner's `~/Videos` loses nothing. A change of root
  starts the history again, which the owner accepts for its simplicity (owner, 24 Dec 2026).
- **All roots or none.** A missing root stops the start, as one missing folder does today, so a
  shelf never vanishes silently and its progress never looks lost. Assumption: an unmounted card
  is better reported than half a library.
- **Two screens.** At the 1280×800 reference, two rows of tiles fill the screen, leaving no room
  for a series' pills and grid below them. A series page of its own gives the grid the rest of
  the screen, and B has one place to return to (owner, 24 Dec 2026). Replaces 005's decisions
  'The selected series follows the focus' and 'Three zones, not a free grid': the home screen
  moves between rows and the series page between two zones, so Up and Down stay predictable.
- **Rows that remember.** Each row keeps its current tile, as on streaming apps, so Up and Down
  through a library return to where each row was left, and B from a series page lands where A
  was pressed.
- **The focused row on top.** Placing the focused line at the top of the rows area works at every
  aspect ratio. Tiles share the window's width (005 FR-14), so on a 16:9 screen two rows of the
  larger tiles do not fit, and the row below shows as a cut-off line, which invites a move down
  rather than reading as clutter. Assumption: a cut tile at the bottom edge is clear on the
  home screen, unlike a cut card row on the series page (005, Decisions, 'Only whole card rows
  show').
- **A grid for one shelf.** A single shelf in one row would put a hundred series in a line of
  six, which is the problem this spec solves. A grid of lines shows them all with Up and Down, as
  the episode grid does. Assumption: a library of one shelf is the common start, from a folder
  such as `~/Videos/Anime`.
- **Continue watching plays at once.** The row exists to resume, so A plays next up or the film,
  as a second A on the series page would. To choose another episode, the series' tile on its
  shelf opens the series page (owner, 24 Dec 2026).
- **Continue watching holds still.** The row is rebuilt only when the home screen comes back, so
  a mark never pulls a tile from under the focus, and the row changes where the user expects it:
  after watching.
- **Fully watched series leave the row.** Next up wraps to the first episode of a finished series
  (007 FR-9), which would keep every series ever finished in the row. Leaving out a series whose
  tile reads `Watched` keeps only what is under way.
- **The series page opens on next up.** With B leaving the page, every opening is a fresh
  selection, so 020's reset happens by itself, and 020 FR-1 to FR-4 fall away. A series with no
  next up opens where it was left during the run, as 005 FR-5 kept it.
