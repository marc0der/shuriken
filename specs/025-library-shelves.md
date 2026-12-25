---
id: "025"
title: "Library Shelves"
status: implemented
created: 2026-12-24
amends: ["001", "004", "005", "007", "009", "016", "019", "020"]
---

# 025: Library Shelves

Dec 24, 2026 · @Marco Vermeulen

## Summary

Shuriken grows from one folder of anime into a whole library: anime, TV series, anime films and
other films side by side, in a hundred series or more. It still reads the library from its
folders, and still assumes the user keeps them in order. This spec adds one level above the
series, the **shelf**, and gives each shelf a **kind**: series or films.

- **Shelves from folders.** With several folders on the command line, each is a shelf. With one
  folder, its subfolders become shelves when none of them looks like a series (`~/Videos`
  holding `Anime/`, `TV Shows/` and `Anime Movies/`). Otherwise the folder is the only shelf, as
  before (`~/Videos/Anime`).
- **Films by shape.** A shelf whose every item is a single video is a films shelf. Its films get
  a tidied title and their year, and never suggest a next film. The `Movies` folder of
  `specs/007-watch-progress.md` stops being special: every film is treated as a film in Movies is
  today.

This spec builds the shelves in the core. It gives them no screen of their own: a later spec does.
Until then, the series row shows every shelf's items one after another, shelf by shelf, with each
film as a tile of its own. On the owner's Legion Go 2, `~/Videos` holds 10 anime series, 18 TV
series and 20 anime films (24 Dec 2026). Today the row shows them as three "series" named
`Anime`, `Anime Movies` and `TV Shows`, whose "seasons" are the real series. With this spec it
shows 48 tiles, and the session report names the three shelves and their kinds. A library of one shelf of
series, such as the test library or `~/Videos/Anime`, looks exactly as before.

It needs `specs/020-back-to-next-up.md`, `specs/022-skip-countdown.md` and
`specs/023-desktop-window.md` implemented first.

This spec overrides:

- `specs/001-steel-thread.md`: it amends FR-1 (several media folders, FR-1), FR-3 (the scanning
  message with several folders, FR-16), the Errors and edge cases row 'Folder does not exist or
  cannot be read' (FR-1) and the decision 'List messages' (FR-16), and the decision 'Error lines'
  (the usage text, FR-1).
- `specs/004-library-grouping.md`: it amends FR-1 to FR-3 (series inside a shelf, and the
  series row's order, FR-5, FR-13), FR-4, FR-5 and FR-6 (a film's labels, FR-14), FR-8 (shelves,
  FR-12), the out-of-scope item 'Parsing series or season names out of file names' (film titles,
  FR-7), and the Errors and edge cases rows 'Only loose videos in the media folder' (FR-6) and 'A
  real folder reachable by more than one path (links)' (FR-2). It amends the decision 'Folders,
  not names, make series' (FR-4).
- `specs/005-browse-screen.md`: it amends item 1 of Layout, the header (FR-16), and FR-13, the
  error banner, which also shows a missing root (FR-1).
- `specs/007-watch-progress.md`: it replaces the term 'Movies' and the first sentence of FR-14
  (FR-10, FR-15), and amends the rest of FR-14 and FR-9 (films, FR-15), FR-1 (keys under several
  roots, FR-11), its Errors and edge cases rows 'A film in Movies ends, or is marked watched'
  (FR-15) and 'The same relative path in two media folders' (FR-11), and its decisions 'Films
  wait for their own spec' and 'A mark in Movies makes its film last played' (FR-15). It amends
  its out-of-scope item 'Films beyond the `Movies` folder of FR-14' (FR-6, FR-13).
- `specs/009-flatpak-package.md`: it amends FR-6 (several folders, FR-1) and the Errors and edge
  cases row 'No folder argument, and no Videos folder is configured or it does not exist' (the
  usage text, FR-1).
- `specs/016-demo-library.md`: it amends the term 'Film': its last sentence no longer holds, as
  Shuriken treats every film of a films shelf as a film (FR-6, FR-15), and its row
  '`~/Videos/Demo` is inside the owner's Videos folder' (FR-4).
- `specs/019-skip-hints.md`: it amends the term 'Next episode' and FR-4, FR-5, FR-6 and FR-16:
  what they say of a film in Movies holds for every film (FR-15).
- `specs/020-back-to-next-up.md`: it amends FR-1 and FR-4: what they say of Movies holds for
  every film (FR-15).

## Scope

**In scope**

- One or more media folders on the command line.
- Shelves: finding them from the folders, their names, order and kind.
- Films: which videos are films, their title, year, tint and order, and their treatment as a film
  in Movies is treated today.
- The end of the special meaning of a folder named `Movies`.
- How the series row shows the shelves' items until shelves get a screen of their own.
- The header and messages with several folders.
- `library` and `shelf` report lines.

**Out of scope**

- A screen for shelves, a row per shelf, a home screen or a "continue watching" row (a later
  spec). The browse screen's layout, focus, controls and look are unchanged.
- A film tile's own look, such as its year on a line of its own or a progress bar on the tile.
- Artwork, online metadata, and episode titles from file names or tags.
- Choosing a shelf's kind, name or order by hand, or any settings screen.
- Nested shelves: a shelf holds series or films, never shelves.
- Following progress across a change of media folder: the keys stay as they are and are not
  migrated (FR-11).
- Any change to the test library or the demo library. Both stay one folder of films and series,
  which this spec reads as one series shelf, so they show as before.

## Terms

- **Root:** a folder given on the command line, or the Videos folder when none is given
  (`specs/009-flatpak-package.md`, FR-6).
- **Shelf:** a named group of items, read from a folder (FR-3, FR-4).
- **Item:** what a shelf holds: series, in a series shelf, or films, in a films shelf (FR-6).
- **Film:** an item of a films shelf: one video.
- **Holds a video:** a folder holds a video when the scan found a video in it, at any depth.
- **Season-named:** a folder whose whole name, ignoring case, is `Specials`, or `Season`,
  `Series` or `S` followed by one to four digits, with or without one space between: `Season 1`,
  `Season 01`, `S1`, `Series 2`.
- **Looks like a series:** a folder that has a season-named folder directly inside it that holds
  a video, or that directly holds two or more videos whose file names give an episode number
  (004 FR-4).
- **Film-shaped:** a video directly inside a shelf's folder, or a folder directly inside it that
  directly holds exactly one video and has no season-named folder directly inside it that holds a
  video, whatever its other subfolders hold.
- **Film series:** the series of one episode that stands for a film in the series row (FR-14).

## Functional requirements

All of FR-1 to FR-15 are core logic, without Slint, mpv or gamepad types (`rules/architecture.md`,
RULE-004), and are tested from fixture folders (`rules/testing.md`, RULE-003).

### Shelves

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Roots | Amends 001 FR-1 and 009 FR-6: every command-line argument is a root, so Shuriken takes one media folder or more. With none, the Videos folder is the only root, as before. With one root, it must exist and be readable, as 001 says. With several, each root that is missing or unreadable is reported as `Error: <path>: <reason>` and gives a series shelf with no items. Amending 005 FR-13, the error of the first of them, in command-line order, shows in the browse screen's error banner until the next playback starts. Only when no root is readable does Shuriken exit with status 1 before any window, reporting the first that fails. Two roots that are the same folder, or one inside the other, are compared by their real paths after following links. The later argument gives `Error: <path>: given twice`, and a root inside another gives `Error: <path>: inside <other>`, with the same exit. Without an argument and without a Videos folder, the usage text is `usage: shuriken <media-folder>...`. |
| FR-2 | Scan | Each root is scanned as 001 FR-2 says, and the scan hands over one complete list for all of them (001 FR-3). Amends 004's row 'A real folder reachable by more than one path (links)': a real folder that links make reachable from several roots is scanned once. It belongs to the root it lies in, when it lies in one. Otherwise it belongs to the first root, in command-line order, that links to it, and within that root to the link that comes first in natural order. |
| FR-3 | Several roots | With more than one root, each root is one shelf, named after the root folder's own name, in command-line order. A root in which the scan finds no video is a series shelf with no items. |
| FR-4 | One root | With one root, the folders directly inside it are shelves when at least one of them holds a video, none of those that hold a video looks like a series (Terms), and at least one of them would be a series shelf (FR-6). Each folder directly inside the root that holds a video is then a shelf named after it, in natural order (004 FR-3). The videos directly inside the root, if any, form one more shelf, named after the root folder, after the others. Otherwise the root is the only shelf, named after the root folder. Amends 004's decision 'Folders, not names, make series': a folder above the series, such as `~/Videos` above `~/Videos/Anime`, is read as shelves, not as one series. |
| FR-5 | Inside a shelf | Amends 004 FR-1 to FR-3: inside a shelf, the shelf's folder takes the place of 004's media folder. Each folder directly inside it that holds a video is an item, and each video directly inside it is an item of its own. In a series shelf, 004 FR-1 to FR-7 group, order and label the series as before. The shelf of a root's loose videos (FR-4) holds only those videos. |
| FR-6 | Kind | A shelf that has at least one item, and whose every item is film-shaped (Terms), is a films shelf. Every other shelf is a series shelf. In a films shelf, each item is a film: the loose video, or the one video directly inside the folder. Videos inside a film folder's subfolders are its extras and are left out of the library. In a series shelf, every item is a series as 004 says, also one that holds a single video. Amends 004's row 'Only loose videos in the media folder': a root that holds only loose videos is one films shelf. |
| FR-7 | Film title | A film's title comes from its source name: the loose video's file name without its extension, or the film folder's name. When the name holds no space, every `.` and `_` becomes a space; otherwise only `_` does. With a year (FR-8), the title is the text before the year; without one, it is the whole name. Every bracketed group is then removed from the title, as 004 FR-4 removes them. Runs of spaces become one space. Leading spaces are removed, and trailing spaces, `-`, `.`, `,`, `(` and `[` are removed until none is left. An empty title is the source name unchanged. Amends 004's out-of-scope item 'Parsing series or season names out of file names' for films only. |
| FR-8 | Film year | A film's year is the last run of exactly four digits, from 1900 to 2099, in its source name after FR-7's change of `.` and `_`, that has no letter or digit directly before or after it and at least one letter or digit somewhere before it. A name without such a run has no year. |
| FR-9 | Film order and tint | A films shelf sorts its films by title in natural order (004 FR-3), then by year, then by path. A film's tint index is the 32-bit FNV-1a hash of its title, as 004 FR-7 hashes a series' name. |
| FR-10 | No special names | Replaces 007's term 'Movies' and the first sentence of 007 FR-14: no folder name has a meaning of its own. A folder named `Movies` is a shelf, series or season like any other, and holds films only when FR-6 makes it a films shelf. |
| FR-11 | Keys | Amends 007 FR-1: an episode's or film's progress belongs to its path relative to its root. In a one-root library of shelves, the key starts with the shelf's folder (`Anime/Bleach/Season 1/Bleach - 001.mkv`), as it did before this spec. With several roots, the same relative path under two roots shares its progress, as 007 lets two media folders share it. A change of root, such as from `~/Videos/Anime` to `~/Videos`, changes every key, and the old progress shows again only when the old root is used again. |
| FR-12 | App | Amends 004 FR-8: when a scan finishes, `App` builds the shelves from the scanned videos alone, their paths and sizes, and exposes them read-only. Every shelf has its name, kind and items. Every film has its title, year, tint index and video. While a video plays, `App` tells whether it is a film or an episode, and which. |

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

### The series row until shelves have a screen

| ID | Area | Requirement |
| --- | --- | --- |
| FR-13 | Row | Amends 004 FR-3: the series row, and every list the browse screen draws from it, holds every shelf's items one after another, shelf by shelf in shelf order, each shelf's items in their own order (004 FR-3, and FR-9 here). A series shelf gives its series, and a films shelf one film series per film (FR-14). A shelf with no items gives nothing. |
| FR-14 | Film series | Amends 004 FR-5 and FR-6: a film series is named after its film's title, and its tint is the film's (FR-9). It has one season, `Episodes`, holding one episode: the film, titled with the film's title and with no overline or episode number, whatever numbers its name holds. The film series' meta line and short meta are the film's year, or the film's file size in 004 FR-6's format when it has no year. The episode's meta line is the file size, as for any episode. |
| FR-15 | Films | Replaces 007's term 'Movies', and amends 007 FR-9, FR-14, its row 'A film in Movies ends, or is marked watched' and its decisions 'Films wait for their own spec' and 'A mark in Movies makes its film last played', 019's term 'Next episode', FR-4, FR-5, FR-6 and FR-16, and 020 FR-1 and FR-4: everything they say of Movies, or of a film in Movies, holds for every film series. A film series has no next up. Its tile always shows its short meta, never a next-up label or `Watched`. When its film ends, the focus stays on its card. A mark changes only its film, and a film marked watched takes a last-played time. The film has no next episode, its credits may last up to 900 s, and without an end from its chapters it has no end. A series of a series shelf is never a film series, also when it holds a single video. |
| FR-16 | Header and messages | Amends item 1 of 005's Layout and 001 FR-3: with several roots, `<n> folders` stands in for the media folder in the header and in 001's messages (`Scanning 3 folders…`, `No videos were found in 3 folders`). Once a scan has finished, the header's count reads ` · <s> series · <f> films`, where films counts the film series. The films part is left out when there are no films, and the series part when there are films but no series. `1 series` and `1 film` are singular. A library with no films reads ` · <s> series`, as before. |

### Diagnostics

| ID | Area | Requirement |
| --- | --- | --- |
| FR-17 | Library | When a scan finishes, before the `startup` line, the report records one `library` line with `roots=<n>`, `shelves=<n>`, `series=<n>` and `films=<n>`, and then one `shelf` line per shelf, in shelf order, with `name=<name>`, `kind=series` or `kind=films`, and `items=<n>`. A name holding a space is written in double quotes (001 FR-19). |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| One root holding `Anime/`, `TV Shows/` and `Anime Movies/`, the last with only loose films | Three shelves in that order. `Anime Movies` is a films shelf (FR-4, FR-6). The row holds Anime's series, then the films, then the TV series (FR-13). |
| One root holding only series folders (`~/Videos/Anime`) | `Bleach/Season 1/` looks like a series, so the root is one series shelf, and the row is as before (FR-4). |
| The test library, and the demo library with its `Gantz/` folder | `Attack on Titan/Season 1/` looks like a series, so each is one series shelf. Its loose films are series of one, as before, and the browse screen shows exactly what it showed before this spec. |
| One root holding only loose videos | One films shelf named after the root: each video is a film series (FR-6, FR-14). Amends 004's row 'Only loose videos in the media folder'. |
| One root holding shelf folders and a few loose videos | The loose videos form a last shelf named after the root (FR-4). |
| A shelf folder holding two loose videos with episode numbers (`Anime Movies/Show - 01.mkv` and `Show - 02.mkv`) | `Anime Movies` looks like a series, so the root is one shelf, as before this spec (FR-4). |
| A shelf folder with a season-named folder directly inside it (`Anime/Season 1/`) | The same: the root is one shelf. |
| A root of series folders whose seasons are not season-named (`Bleach/Part 1/`) and which hold no numbered loose video | No folder looks like a series, so each series is read as a shelf of its seasons, and each season shows as a series. Passing the root's parent, or several roots, or naming the seasons `Season <n>` reads it as meant. |
| A films folder holding one loose film whose name gives a number (`Anime Movies/Evangelion - 3.33.mkv`) | It does not look like a series and is a films shelf (FR-4, FR-6). |
| A root of series folders whose loose episodes give no number (`Show/Show 1x01.mkv`) | Each folder would hold films, so the root is one series shelf, as before (FR-4). |
| A root holding only folders of films | One shelf, as before; give the films folder itself as the root (FR-4). |
| A film folder with an `Extras/` folder of videos | The film is film-shaped; its extras do not show (FR-6). |
| A series folder with one loose video beside season folders, alone in its shelf | Not film-shaped: a series shelf, and the folder a series as before (FR-6). |
| A film split into two files in one folder (`CD1`, `CD2`), or a franchise folder of several films | The folder is not film-shaped, so the shelf is a series shelf and the folder a series with a next up. |
| A shelf of series and one loose film | A series shelf; the film is an ordinary series of one episode, as before (FR-15). |
| A shelf folder whose only item is a folder holding one video | A films shelf of one film, as its one item is film-shaped (FR-6). |
| A folder named `Movies` directly in a one-shelf library (`~/Videos/Anime/Movies/`) | An ordinary series with a next up, no longer Movies (FR-10). Its films are read as films only when they lie in a films shelf. |
| A film name with no year, or a year only at its start (`2001.mkv`) | No year: the title is the tidied name, and the meta line the file size (FR-7, FR-8, FR-14). |
| A film name that ends in a number that reads as a year (`Blade Runner - Black Out 2022`) | The number is taken as the year: `Blade Runner - Black Out`, `2022` (FR-7, FR-8). |
| A film name that tidies to nothing (`(2019).mkv`) | The title is the name unchanged (FR-7). |
| A film whose name gives an episode number (`Rambo - 2.mkv` in a films shelf) | Its film series' episode has no overline or number (FR-14). |
| Two roots with the same folder name | Two shelves with the same name, in command-line order (FR-3). |
| The same relative path under two roots | The two share progress (FR-11). |
| A root given twice, or inside another root | `Error: <path>: given twice` or `Error: <path>: inside <other>`, exit 1, no window (FR-1). |
| One of several roots missing or unreadable, such as an unmounted SD card | `Error: <path>: <reason>` to stderr and the report; an empty shelf, and the error in the banner; the other roots show as usual (FR-1). |
| One of several roots readable but with no video, such as a folder of links the sandbox cannot follow | A series shelf with no items: it adds nothing to the row, and its `shelf` line reads `kind=series items=0` (FR-3, FR-13, FR-17). |
| Every root readable but with no video | 001's message for an empty scan, with `<n> folders` (FR-16). |
| Inside the Flatpak, a root outside the Videos folder | Unreadable unless granted, as 009 says for one folder (FR-1). |
| A film in a films shelf ends, or is marked watched | Amends 007's row: only that film changes, and the focus stays on its card (FR-15). |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Startup | 001 NFR-6 still holds with shelves: the `startup` line shows `list_ready_ms` under 1000 for a 500-file library, and under 1500 for the owner's 673-file library of three shelves. |
| NFR-2 | Responsiveness | Press View, move the focus along the series row of a library of at least 120 series for 60 s, and press View again: the second `snapshot` line shows `ui_ticks/s` of 100 or more (005 NFR-1). A library folder holding `Anime/`, with 120 folders of two empty `.mkv` files named `<n> - 01.mkv` and `<n> - 02.mkv`, and `Films/`, with one empty `Film.mkv`, is enough. |

## UI tests

The browse screen looks as before for the test library, which this spec leaves unchanged. Layer A
fixtures that are not the test library, 006's `paused-long` and 005's tile-wrap check, scan their
videos together with the test library's videos. FR-4 then reads each as one series shelf, and
their renders stay as they are.

| ID | Layer | Test |
| --- | --- | --- |
| UT-36 | A | No pixel hash changes at any profile, and `cargo xtask ui-diff` against `main` shows no difference. |
| UT-37 | B | `cargo xtask ui-check` passes with the steps as they are. |

## Changes to other documents

Made in the same change as the implementation:

- **`README.md`:** in What it does, "Groups your library" becomes: "**Groups your library.**
  Folders become shelves, series and seasons, and a shelf of single videos becomes films, so
  anime, TV series and films can live side by side. Episode numbers are read from file names, and
  film names are tidied, with their year." In Install, after the example with one folder, say
  that Shuriken takes several folders, each a shelf:
  `flatpak run io.github.marc0der.Shuriken ~/Videos/Anime /run/media/deck/sd/Films`.
- **`rules/diagnostics.md`:** a rule for the `library` and `shelf` lines of FR-17.
- **`rules/architecture.md`:** RULE-001's `shows` module groups videos into shelves, series,
  seasons, episodes and films, with their labels.
- **`docs/legion-go-2.md`:** after the launch options example, say that several folders can
  follow the app ID, each a shelf, and that each one outside the Videos folder needs its own
  `flatpak override`.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings &&
cargo test --workspace && cargo xtask ui-check && cargo xtask hygiene`)

- From fixture folders: FR-1's errors (a missing root among several, a root given twice, a root
  inside another through a link) and the usage text; FR-2's link between two roots; FR-3's names,
  order and empty root; FR-4 for every row of Errors and edge cases that concerns one root,
  including the owner's layout of `Anime/`, `TV Shows/` and `Anime Movies/`, the test library and
  the demo library's layout; FR-5 and FR-6 for every film shape, extras and the split film; FR-10
  with a folder named `Movies` in a series shelf and as a films shelf.
- FR-7 and FR-8 read every row of the film title table back, and every edge case row on film
  names. FR-9's order and tint have tests.
- FR-11: a library of shelves keeps the keys its root gave before this spec; with two roots, each
  video's key is its path relative to its own root, and the same relative path under both roots
  shares one entry.
- Through `App`: FR-13's row order across three shelves, with an empty one; FR-14's name, tint,
  season, episode and meta lines of a film series, with and without a year and with a numbered
  name; with three roots, the header reads `3 folders` and FR-16's counts, and the messages read
  `Scanning 3 folders…` and, after an empty scan, `No videos were found in 3 folders`.
- Through `App::handle`, FR-15 for a film series: no next up, the tile keeps its short meta after
  a play, a watch and a mark, the end of the film and Back past the watched point keep the focus
  on its card, a mark makes the film last played; and a single-video series of a series shelf
  still has a next up.
- FR-15's skip rules for a film: no `Next Episode`, inner credits and an end run up to 900 s, and
  no fallback end.
- FR-17's lines, with a quoted name and an empty shelf.
- UT-36 and UT-37 pass.

**On a device** (verified by the owner)

- With no argument on the Legion Go 2, `~/Videos` gives a `library` line with `shelves=3` and
  `shelf` lines for `Anime` (`kind=series`), `Anime Movies` (`kind=films`) and `TV Shows`
  (`kind=series`), each with as many items as its folder holds series or films. The series row
  holds every one of them. Kiki's Delivery Service,
  Castle in the Sky and My Neighbor Totoro show tidied titles with their years.
- Started on `~/Videos/Anime`, Shuriken shows the same series row as before this spec.
- Watch progress from before this spec still shows on every series of `~/Videos`.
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
  fails, the folder is one shelf, which is what Shuriken read before. Assumption: a shelf folder
  rarely holds a season-named folder or a loose numbered episode directly, and a folder of series
  rarely has neither in any of its series.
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
- **Some roots or none.** A missing root among several gives an empty shelf and the error banner,
  so the rest of the library still plays and the missing card shows on screen. In Gaming Mode an
  exit before any window shows nothing, so stopping the start would hide the error it reports.
  Its progress is kept, as for any missing file (007 FR-6). A root that is readable but empty is
  not missing, and gives an empty shelf that the report names.
- **Shelves before their screen.** The core and the screen are separate changes, as 004 and 005
  were. The core is tested from fixture folders alone, and its shelves can be checked on the
  device from the report before any screen depends on them (owner, 24 Dec 2026).
- **One row until then.** Showing every shelf's items in the existing series row makes the
  shelves visible at once without designing a screen: the owner's library reads as its 48 real
  series and films rather than as three folders. A library of one series shelf, which the test
  library and the demo library are, shows exactly as before, so no reference image changes.
- **Every film is treated as a film in Movies is.** Shuriken already knows how to play an
  unrelated film: no next up, a tile that keeps its count, the focus kept on its card, and 900 s
  of credits (007 FR-14, 019). A film series takes all of it, so films behave as films from this
  spec on, and a later screen changes only how they look. The `Movies` name loses its meaning in
  the same change, since a films shelf replaces it (FR-10).
- **Small readings, made while planning.** A root with no real path, such as a missing one, is
  not compared with the other roots (FR-1): a missing folder named twice gives two empty shelves
  and their errors, never `given twice`. A missing root among several is reported with the scan's
  other errors, when the scan finishes, and the banner shows it as `<path>: <reason>`, the
  reported line without `Error:`. Among films of one title, a film with no year sorts before the
  films with one (FR-9). One loose video with an episode number does not make its folder look
  like a series, as Terms asks for two, so the row on `Anime Movies/Show - 01.mkv` names two.
  A root whose path ends in no name, such as `/` or `.`, gives a shelf named after the path as
  it was given (FR-3, FR-4). The row on a film folder with `Extras/` holds inside a shelf. A film
  folder directly inside a single root, whose `Extras/` holds two or more videos, would itself be
  a series shelf (FR-5, FR-6), so FR-4 reads that root's folders as shelves; more than one root
  reads it as meant, as each root is then one shelf (FR-3).
  Assumption: none of these matters enough to the owner to need a rule of its own.
