---
id: "004"
title: "Look and Feel"
status: draft
created: 2026-12-08
amends: ["001"]
---

# 004: Look and Feel

Dec 8, 2026 · @Marco Vermeulen

## Summary

Shuriken gets its real interface: a dark, Apple TV-like browse screen where you pick a series, a
season and an episode on one screen, and a matching on-screen display during playback. The flat
file list of 001 becomes a library grouped into series and seasons, worked out from folders.

The look follows `rules/design.md` and the tokens in `ui/theme.slint`. The mockups in
`docs/design/` show each screen; where a picture and this spec disagree, this spec wins.

This replaces FR-4 to FR-7, FR-12 and FR-13 of `specs/001-steel-thread.md`, its Controls by screen
table, and its out-of-scope item "series grouping or episode parsing". It restyles, but does not
change the contents of, the info panel (001 FR-15, 002 FR-11).

## Scope

**In scope**

- Grouping the scanned videos into series, seasons and episodes from folder names, and an episode
  number from file names.
- The browse screen: series row, season pills, episode grid, hint bar, and the focus model that
  joins them.
- The paused OSD, the restyled info panel, Back button, error banner and list messages.
- Bringing `ui/app.slint` in line with `rules/design.md` (its waiver ends with this spec).

**Out of scope**

- Artwork, online metadata, episode titles and durations. Cards show the file size, not a running
  time, because a duration needs mpv to open the file.
- Watch progress, resume, or marking episodes watched.
- Switching tracks during playback (the next spec, 003).
- Settings, sorting options or search.
- Any animation beyond focus changes and the scroll that follows focus.

## Library grouping

All of this is decided in `library` (or `app`), without Slint, and tested from fixture folders
(`rules/testing.md`, RULE-003).

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Series | Each folder directly inside the media folder that holds at least one video, at any depth, is a series, named after the folder. A video directly inside the media folder is a series of its own, named after its file name without the extension. |
| FR-2 | Seasons | Inside a series folder, each subfolder that holds at least one video, at any depth, is a season, named after the subfolder. Videos directly inside the series folder form one more season, named `Episodes`. Videos deeper inside a season's folder belong to that season. |
| FR-3 | Order | Series, seasons and episodes are sorted with 001's natural order (ignoring case, digit runs by value). The `Episodes` season comes before the named seasons. Episodes are sorted by file name within their season. |
| FR-4 | Episode number | An episode's number is taken from its file name without the extension, by the first of these forms that matches, ignoring case: `S<digits>E<digits>` (the second number); `E` or `EP` followed by digits, as a whole word; ` - <digits>`, optionally followed by `v<digit>`, ending at a word boundary. A number of more than four digits never matches. Bracketed groups (`[...]` and `(...)`) are ignored, so `[SubsPlease] Frieren - 05 (1080p) [ABCD1234].mkv` is 5 and `(2019)` is never a number. |
| FR-5 | Episode label | An episode with a number shows `Episode <n>` (no leading zeros) as its title and `EP <nn>` (at least two digits) as its overline. An episode without a number shows its file name without the extension as its title and no overline. |
| FR-6 | Meta | A series' meta line is `<s> seasons · <e> episodes` when it has more than one season, else `<e> episodes`, with `1 season` and `1 episode` in the singular. Its tile shows `<s> seasons` when it has more than one season, else `<e> episodes`. A card's meta line is the file size as in 001. |
| FR-7 | Tint | A series' tint index is the 32-bit FNV-1a hash of its name's UTF-8 bytes, modulo the number of `Theme.series-tints` (8). The core provides the index; the UI picks the colour. |

## Browse screen

### Layout

Top to bottom, inside `Theme.page-x` and `Theme.page-y`:

1. **Header:** the wordmark (a four-point star icon and "Shuriken", control role) on the left; the
   media folder (with the home folder shown as `~`) and `<n> series` in caption on the right.
2. **Series row:** one tile per series (`rules/design.md`, RULE-102), `tiles-per-row` across, in a
   row that scrolls sideways.
3. **Selected series:** its name in display, then its meta line (FR-6) in body.
4. **Season pills:** one pill per season, shown only when the series has more than one season.
5. **Episode grid:** `episode-columns` cards across, `card-height` tall. Each card has its overline
   top-left and its title (headline, at most two lines, then elided) and meta line bottom-left.
6. **Hint bar:** bottom right, as `rules/design.md`, RULE-104, with the focused row's position
   (`5 of 28`) bottom left while the grid has focus.

When the grid has focus, the screen scrolls so the series row is off screen and the selected
series' name sits under the header, with the pills to its right on the same line. When focus
returns to the pills or the series row, it scrolls back.

### Focus and controls

| ID | Area | Requirement |
| --- | --- | --- |
| FR-8 | Focus | Three zones hold focus: the series row, the season pills and the episode grid. Exactly one item on screen has focus (`rules/ui.md`, RULE-003). After a scan finds videos, the first series tile has focus. |
| FR-9 | Selection | The selected series is the one whose tile last had focus; moving across the row changes the series, its pills and its grid at once, with no confirm. The selected season is the first one whenever the series changes, and the one whose pill last had focus otherwise. Selected-but-unfocused pills use `surface-raised`; other pills are transparent with secondary text. |
| FR-10 | Move | Left and Right move one item within the series row, the pills or a grid row. Up and Down move one row in the grid. Down from the series row goes to the selected pill, or to the grid when there are no pills; down from the pills goes to the grid. Up from the grid's top row goes to the selected pill, or to the series row when there are no pills; up from the pills goes to the selected series tile. Entering the grid focuses its first card, or the card last focused in this season. Focus stops at the ends and never wraps. The left stick behaves like the D-pad, with 001's auto-repeat. |
| FR-11 | Page | LB / RB move one page: `tiles-per-row` tiles in the series row, or the number of fully visible grid rows in the grid. No effect on the pills. |
| FR-12 | Confirm | A on a series tile or a pill moves focus into the grid (FR-10). A on a card plays that episode. |
| FR-13 | Back | B in the grid or the pills moves focus to the selected series tile. No effect in the series row. |
| FR-14 | Touch | A tap on a tile selects and focuses that series; on a pill, that season; on a card, plays it. Dragging the series row sideways or the grid up and down scrolls it without moving focus; when a drag ends with the focused item off screen, focus moves to the visible item nearest the middle (001's rule, per zone). |
| FR-15 | Return | Back from playback returns to the browse screen with the played episode focused in the grid. When an episode ends, the next episode in the same season is focused; after the season's last, the focus stays on it. |
| FR-16 | Hints | Series row: A Select, LB RB Page, Start Quit. Pills: A Select, B Back. Grid: A Play, LB RB Page, B Back. |

### Controls by screen

| Control | Series row | Pills | Grid | During playback |
| --- | --- | --- | --- | --- |
| D-pad / arrows Left, Right | Previous / next series | Previous / next season | Previous / next card | Seek 10 s back / forward |
| D-pad / arrows Up, Down | — / to pills or grid | To series / to grid | Up a row (or out) / down a row | Seek 60 s forward / back |
| Left stick | As the D-pad | As the D-pad | As the D-pad | No effect |
| LB / RB, Page Up / Down | Page of tiles | No effect | Page of rows | No effect |
| A, Enter, Space | Into the grid | Into the grid | Play | Pause / resume |
| B, Esc, Backspace | No effect | To series | To series | Back |
| Y, y | No effect | No effect | No effect | Toggle the info panel |
| X, x | Snapshot | Snapshot | Snapshot | Snapshot |
| Start, q | Quit | Quit | Quit | Quit |
| Tap | Select series | Select season | Play | Toggle the info panel |
| Double tap | No effect | No effect | No effect | Pause / resume |

The gamepad, keyboard and touch mapping of `rules/ui.md`, RULE-002 is unchanged; only what the
actions do on the browse screen changes.

## Playback

| ID | Area | Requirement |
| --- | --- | --- |
| FR-17 | Paused OSD | While paused, show over the video: the Back button top-left (001 FR-11, now an overlay pill with a chevron and "Back"); a round paused glyph with a play icon in the middle; and a panel along the bottom, `overlay-inset` from the edges. The panel holds the series and season (`Frieren · Season 1`, caption) above the episode title (FR-5, title role) on the left; chips for audio language and subtitles on the right, from the values of 002 FR-11 (for example `Japanese` and `English · Full Subtitles`; no subtitle chip when none play); a scrubber with the position on the left and the remaining time (`−14:38`) on the right; and the hints A Resume, arrows 10 s, arrows 60 s, Y Info, B Back. |
| FR-18 | Paused OSD | The OSD is hidden while playing and appears at once on pause. Position and duration come from observed mpv properties (`time-pos`, `duration`), never from a waiting call (001 Decisions, "mpv calls on the UI thread"). An unknown duration hides the rail and the remaining time. |
| FR-19 | Info panel | The info panel shows the same values as today as label and value rows (caption, label in `text-on-overlay`, value in caption strong, right-aligned) in an overlay panel top-right, under the series and season caption and the episode title. Below the panel, X Snapshot and Y Hide hints. The core hands the UI a list of rows, not one block of text. |
| FR-20 | Messages | The scanning and empty-folder messages show centred in body, in `text-secondary`. The error banner is an `error` fill along the bottom with caption text. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| A series with one season | No pills; the meta line counts episodes only; Down and Up skip the pills zone. |
| Only loose videos in the media folder | Each is a series of one, with one `Episodes` season and one card. |
| A very long series or episode name | Elided as `rules/design.md`, RULE-103; the type never shrinks. |
| Fewer series than `tiles-per-row` | Tiles keep their size and sit at the left. |
| A file name with several number forms | The first form in FR-4's order wins (`Show S02E03 - 07.mkv` is 3). |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Responsiveness | Browsing a 500-file library keeps `ui_ticks/s` at 100 or more, and a move shows its new focus on the next frame. |
| NFR-2 | Render cost | With the OSD or info panel visible during 1080p playback, `avg_render_ms` stays under 2 and `max_render_ms` under 8 (001 NFR-4). |
| NFR-3 | Startup | 001 NFR-6 still holds with grouping included. |

## Changes to other documents

Made in the same change as the implementation:

- **`specs/001-steel-thread.md`:** mark FR-4 to FR-7, FR-12, FR-13, the Controls by screen table and
  the "series grouping or episode parsing" out-of-scope item as replaced by this spec.
- **`rules/design.md`:** remove the `ui/app.slint` waiver.
- **`README.md`:** Controls table: "Move through the list" becomes "Move between series, seasons
  and episodes"; add "Back to the series" for B on the browse screen. Add to What it does:
  "**Groups your library.** Folders become series and seasons, and episode numbers are read from
  file names, so a messy download folder looks like a tidy shelf."
- **`rules/architecture.md`:** amend RULE-001 if grouping gets its own module.

## Acceptance criteria

**Automated** (`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`)

- FR-1 to FR-3 are tested from fixture folders: series with and without seasons, loose videos at
  the root and in a series, nested folders inside a season, and natural order.
- FR-4 has a test per form, for bracketed groups, years, resolutions and five-digit numbers, and a
  property test that a number printed into each form is read back (`rules/testing.md`, RULE-201).
- FR-5 to FR-7 have tests, including singular forms and a fixed name whose tint index is known.
- Every cell of Controls by screen for the browse screen has a test through `App::handle`,
  including the one-season case and every zone's edges.
- FR-15's return and end-of-episode focus have tests.
- The paused OSD values (position, remaining, chips) and the info panel rows are tested from core
  state.
- The `rules/design.md` Quality Gates checks pass.

**On a device** (verified by the owner)

- The browse screen and OSD match `docs/design/` at 1280×800, and keep the same proportions at
  1920×1080 and 1920×1200.
- The user flow works end to end with a gamepad, a keyboard and touch.
- NFR-1 and NFR-2 hold in the session report.

## Decisions

- **Folders, not names, make series.** Grouping by folder is predictable and needs no parsing;
  parsing series names from loose file names is left out. Assumption: anime libraries are already
  organised one folder per series.
- **Size instead of duration.** Durations need mpv to open each file, which would slow the scan
  (001 NFR-6). The card's meta line returns to running time when metadata arrives.
- **The selected series follows focus.** Moving across the row updates the screen without a
  confirm, as on Apple TV, so A can mean "go to the episodes".
- **Solid overlays.** No blur, because femtovg cannot draw one (`rules/design.md`, RULE-004).
