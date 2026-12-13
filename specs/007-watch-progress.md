---
id: "007"
title: "Watch Progress"
status: draft
created: 2026-12-12
amends: ["001", "004", "005", "006"]
---

# 007: Watch Progress

Dec 12, 2026 · @Marco Vermeulen

## Summary

Shuriken remembers what you have watched. It saves where you stopped in each episode, across
restarts, and plays it from there next time. An episode watched almost to the end counts as
watched, and one stopped in its first moments starts again from the beginning. The browse screen
uses this to put you on the next episode: open Naruto and the episode you are up to is already
selected, with A to play it. Cards show a progress bar or a watched check, series tiles show
where you are (`S1, E5`), and X marks an episode watched or unwatched by hand.

The playback screen shows nothing new. It only saves the position.

It needs `specs/005-browse-screen.md` and `specs/006-playback-overlays.md` implemented first.
The look follows `rules/design.md` and the tokens in `ui/theme.slint`.

This spec overrides:

- `specs/001-steel-thread.md`: it replaces the out-of-scope item "Watch progress, resume or
  'continue watching'", and amends the X row of its Controls by screen table: Snapshot moves to
  View (FR-17).
- `specs/004-library-grouping.md`: it amends FR-6: a series with progress replaces its short meta
  with its next-up label (FR-13, FR-14).
- `specs/005-browse-screen.md`: it amends FR-1 (startup focus, FR-11), FR-2 (the selected season
  when the series changes, FR-10), FR-5 (entering the grid, FR-10), FR-11 (the end of an episode,
  FR-15) and FR-12 (hints, FR-18), and the X, x row of its Controls by screen table, and adds w and Long press rows
  (FR-16, FR-17); it amends Layout items 2 and 5 (FR-12 to FR-14) and its fit rules (UI tests). It replaces the out-of-scope item "watch progress".
- `specs/006-playback-overlays.md`: it amends FR-12 (the Snapshot hint, FR-18) and FR-16 (View
  in place of X, FR-17), its `paused-info` state and steps (UI tests), and the
  `cargo xtask ui-check` budget of NFR-4 (NFR-4).

## Scope

**In scope**

- Saving each episode's position, duration and watched state, and keeping them across runs.
- Resuming a started episode, and the intro and outro thresholds.
- The next-up episode of each series, and where it puts the focus.
- Progress on episode cards and series tiles.
- Marking an episode watched or unwatched with X, `w` or a long press.
- Moving Snapshot from X to the View button.

**Out of scope**

- Anything new on the playback screen: no "resumed at" notice, no up-next card, no auto-play of
  the next episode.
- A "continue watching" row, or any sorting by recent play.
- Marking a whole season or series at once.
- Detecting intros and outros from chapters or content.
- Syncing progress between devices, or importing it from other players.
- Following a file that was renamed or moved.

## Terms

- **Position:** the saved playback time of an episode, in seconds.
- **Duration:** the episode's length as mpv reports it when the episode plays. The scan does not
  know durations (004, Decisions), so an episode never played has none.
- **Watched:** an episode marked complete, by play (FR-3) or by hand (FR-16).
- **Unfinished:** an episode with a saved position. A watched episode can also be unfinished, when
  a rewatch stopped partway (FR-5).
- **Last played:** the series' episode that most recently started playing or was marked watched
  by hand. An episode starts playing when its first frame shows.
- **Next up:** the episode of a series that the browse screen puts you on (FR-9).
- **Progress:** anything the store holds for an episode: a saved position, the watched state or a
  last-played time. A series has progress when any of its episodes that the scan found has some.

## Functional requirements

### Saving

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Key | An episode's progress belongs to its path relative to the media folder (for example `Naruto/Season 1/Naruto - 05.mkv`). The same relative path under another media folder, or after the folder moves, has the same progress. |
| FR-2 | Store | Progress lives in `$XDG_DATA_HOME/shuriken/progress.json` (default `~/.local/share/shuriken/`), read once at startup, before the scan finishes. For each episode it holds the position, the duration, whether it is watched, and when it was last played. |
| FR-3 | Thresholds | When playback stops (Back, the end of the file, Quit, or a playback error after the first frame), Shuriken records the position. Under 5 % of the duration, it clears any saved position and leaves the watched state as it was. From 90 % of the duration, or when the file plays to its end, the episode is marked watched and any saved position is cleared. Anywhere in between, it saves the position. |
| FR-4 | When | While an episode plays, Shuriken saves its progress every 10 s, and also on pause and when playback stops. Positions saved during play follow FR-3's thresholds as if playback had stopped there, except that reaching 90 % marks the episode watched at once. A crash or power loss loses at most the last 10 s. |
| FR-5 | Rewatch | A watched episode stays watched until it is marked unwatched by hand (FR-16). Stopping a rewatch between 5 % and 90 % saves its position, and the episode is both watched and unfinished. |
| FR-6 | Missing files | Progress for a file that a scan does not find is kept, so an unplugged card or another media folder loses nothing. It shows again when the file comes back. |
| FR-7 | Safe writes | A save never leaves a partly written or corrupt file, even after a crash or power loss mid-write. Saving never runs on the UI thread or delays a frame (`rules/platform.md`, RULE-001). |

### Playing

| ID | Area | Requirement |
| --- | --- | --- |
| FR-8 | Resume | An unfinished episode starts 5 s before its saved position, or at 0:00 when that is less than 5 s. Any other episode, including a watched one with no position, starts at 0:00. There is no prompt. The playback screen is as in 006. |

### Next up

| ID | Area | Requirement |
| --- | --- | --- |
| FR-9 | Next up | A series' next-up episode is its last-played episode when that is not watched, or when it is watched and also unfinished. When the last-played episode is watched and not unfinished, next up is the episode after it in the series' order: season by season, in the grid's order. After the series' last episode, next up is the first episode of the first season. A series with no progress has no next up. |
| FR-10 | Selecting | Amends 005 FR-2: when a series with a next up becomes selected, its selected season is next up's season, not the first. Amends 005 FR-5: entering the grid of that season focuses next up's card when no card has been focused since the series was selected. A series with no next up behaves as in 005. When a series with a next up becomes selected, its grid scrolls so next up's card shows. So A on a tile (005 FR-7) leads to next up, Down leads to it through the pills when the series has several seasons, and after a tap on a tile next up's card is on screen to tap. |
| FR-11 | Startup | Amends 005 FR-1: after a scan, the tile of the series with the most recently played episode has focus, scrolled into view, and that series is selected (FR-10). When no series in the library has progress, the first series tile has focus, as in 005. |

### Browse look

| ID | Area | Requirement |
| --- | --- | --- |
| FR-12 | Card | An unfinished card shows a progress bar along its bottom edge, inside its rounded shape: a `card-progress-height` rail (new token, 4 px at the reference) the card's full width in `track`, filled from the left to the share of the duration watched in `text`. On the focused card the rail is `focus-ink-secondary` and the fill `focus-ink`. A watched card shows a check icon (new token `check-size`, 16 px at the reference, stroked `icon-stroke` in `text`, or `focus-ink` on the focused card; on a series tile (FR-13), in `text-on-tile`, like the label after it, `rules/design.md`, RULE-105), `icon-gap` before its overline. A card with no overline shows the check top left where the overline would be. The title and meta line of a watched card are in `text-secondary`, and in `focus-ink-secondary` when it is focused. A card that is both watched and unfinished shows both. A card with neither looks as in 005. |
| FR-13 | Tile label | Amends 004 FR-6: a series with a next up shows, in place of its short meta, `S<s>, E<e>`. Here `<s>` is `<n>` when next up's season is named `Season <n>` (ignoring case), and otherwise its place in the series' season order, from 1; next up in the `Episodes` season of a series with other seasons shows `E<e>` alone, and `<e>` is its episode number (004 FR-5), without leading zeros. This holds for a series with one season too. When next up has no episode number, the label is `Up next`. When every episode of the series is watched, the label is `Watched`, after a check icon as on a card, in place of the next-up label. |
| FR-14 | Film label | A series with one episode shows `<m> min left` when the episode is unfinished, where `<m>` is the minutes left, rounded up. It shows `Watched` with the check when the episode is watched and not unfinished, and the short meta of 004 otherwise. It never shows `S1, E1` or `Up next`. |
| FR-15 | End | Amends 005 FR-11: when an episode plays to its end, the browse screen returns with the series' next up (FR-9) focused, its season selected, even when that is in the next season or back at the first episode. Back from playback still focuses the played episode (005 FR-10). |

### Controls

| ID | Area | Requirement |
| --- | --- | --- |
| FR-16 | Mark | X or `w` on a focused card toggles it. On a watched card, it clears both the watched state and any position, so the card is new again. On any other card, it marks the episode watched and clears any position. Marking watched makes it the series' last played; clearing does not change last played. A long press on a card toggles it the same way and focuses it. A long press is a touch held for 500 ms without moving farther than a drag starts, and acts when the 500 ms pass, not on release. The release that follows does not play the card. X and `w` have no effect on tiles and pills, and a long press on a tile or pill acts as a tap when it is released. |
| FR-17 | Snapshot | Snapshot moves from X to the gamepad's View button (Steam Deck ⧉, gilrs `Select`), on every screen and during playback. The `x` key still takes a snapshot. During playback, X does nothing. Amends 006 FR-16: while the paused OSD is hidden, View, not X, takes no snapshot. |
| FR-18 | Hints | Amends 005 FR-12: the grid's hints are A Play, LB RB Page, X Watched, B Back, with `Unwatched` in place of `Watched` when the focused card is watched. Amends 006 FR-12: the info hints are Y Hide, View Snapshot. View is a pill glyph that reads `View` (`rules/design.md`, RULE-104), ordered after X and before B. |

### Controls by screen

These rows replace the matching rows of 005's table. The others are unchanged.

| Control | Series row | Pills | Grid | Playback |
| --- | --- | --- | --- | --- |
| X | No effect | No effect | Toggle watched | No effect |
| w | No effect | No effect | Toggle watched | No effect |
| View, x | Snapshot | Snapshot | Snapshot | Snapshot |
| Long press | As a tap | As a tap | Toggle watched | As a tap |

## Diagnostics

| ID | Area | Requirement |
| --- | --- | --- |
| FR-19 | Startup | The report records a `progress` line once the store is read, with `entries=<n>`, `load_ms=<n>` and `status=ok`, `status=missing` (no file yet) or `status=unreadable`. |
| FR-20 | Stop | When an episode stops, the report records a `progress` line with `watched=yes` or `watched=no` and `unfinished=yes` or `unfinished=no` (as FR-3 left them), `position=<s>` and `duration=<s>`, both whole seconds. |
| FR-21 | Mark | X, `w` or a long press records a `progress` line with `mark=watched` or `mark=unwatched`. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| No progress file | Shuriken starts with no progress, as in 005, and creates the file on the first save. |
| The progress file is unreadable or malformed | Shuriken starts with no progress, moves the file aside as `progress.json.bad` (replacing an older one), reports the error (`rules/diagnostics.md`, RULE-005) and carries on. It never refuses to start. |
| The progress file cannot be written (read-only, disk full) | Playback carries on. The error is reported once per run, and progress for the rest of the run is kept in memory. |
| mpv reports no duration (a stream that cannot seek, a broken file) | FR-3's percentages cannot apply: the episode is marked watched, and any saved position cleared, only when it plays to its end; otherwise its progress is left as it was. |
| The saved position is past the file's end (the file was replaced) | The episode starts at 0:00, and its saved position is dropped. |
| A file fails before its first frame shows | Its progress is unchanged, and it does not become last played. |
| The last-played episode is no longer found | Next up is worked out from the series' episodes that are found. If none of them has progress, the series has no next up. |
| A touch that moves farther than a drag starts before 500 ms pass | It is a drag, not a long press: it scrolls as in 005 FR-9 and toggles nothing. Once a long press has acted, moving the finger scrolls nothing and the toggle stands. |
| A series whose last episode is watched, with earlier ones not watched | Next up wraps to the first episode (FR-9), and the tile shows `S1, E1`, not `Watched`. |
| The same relative path in two media folders | The two share progress (FR-1). |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Startup | With a 5000-entry progress file, `load_ms` is under 50, and 001 NFR-6 still holds: `list_ready_ms` under 1000 for a 500-file folder. |
| NFR-2 | Responsiveness | A save never shows in the playback lines: `max_ui_render_ms` and `ui_ticks/s` stay within 001's targets during a 15 s window that holds a save. |
| NFR-3 | UI check | The states added below keep Layer A under 5 s added to `cargo test` (006 NFR-4). |
| NFR-4 | UI check | Amends the first sentence of 006 NFR-4: `cargo xtask ui-check` takes under 55 s on a warm build, the clip's encoding included, with the steps added below. |

## UI tests

These tests use the harness, profiles and test library of `specs/003-ui-test-harness.md`, and the
states and fit rules of 005 and 006, unchanged except where this section overrides them.

### States

Layer A draws these states with progress seeded through the core:

| State | What it shows |
| --- | --- |
| `progress-series` | The last page, Steins;Gate to 葬送のフリーレン: Steins;Gate `S1, E2`, That Time I Got Reincarnated as a Slime `Watched` with its check, Tokyo Godfathers (2003) `23 min left`, Vinland Saga `S2, E1`, ぼっち・ざ・ろっく！ `Up next`, and 葬送のフリーレン its short meta. |
| `progress-grid` | One Piece's grid focused on next up, E05, in its top row (Decisions, 'Next up's row on top'): E01 to E04 watched and scrolled above it, next up unfinished at 40 %, the cards after it new. The hint reads X Watched. |
| `progress-focused-watched` | The same grid with a watched and unfinished card focused: its check and bar in the focused colours. The hint reads X Unwatched. |
| `progress-no-overline` | A season of cards without episode numbers, some watched and one unfinished: each check sits where the overline would be. |
| `progress-wide-labels` | The series row from Mushoku Tensei to Pokémon: Pokémon at `S12, E1` and Paprika at `999 min left`. |
| `paused-info` (006) | Remade: the info hints read Y Hide, View Snapshot. |

Layer B's harness seeds no progress, so 005's and 006's steps are unchanged. These steps are added
after 006's in `xtask/ui-steps.txt`:

| Step | Keys | Shows |
| --- | --- | --- |
| `stop` | Escape | Back from playback: 葬送のフリーレン's first card focused and unfinished, its bar where the clip stopped (Decisions, 'The stop's bar in Layer B'), the hint X Watched. |
| `mark` | w | The same card watched: check, dimmed text, no bar, the hint X Unwatched. |
| `unmark` | w | The card new again, the hint X Watched. |

### Fit rules

Added to 005's: **Must fit whole:** the check icon, the tile label (`S12, E1`, `Watched`, `999 min left`), and the progress bar's rail inside the card's shape.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-13 | A | Each state above, drawn at every profile of 003, passes every layout check with the fit rules and matches its reference image at that profile. |
| UT-14 | B | `cargo xtask ui-check` passes with the steps above. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/ui.md`, RULE-002:** Snapshot to report becomes View / `x`. A new row: Mark watched or
  unwatched, X, `w`, long press an episode.
- **`rules/design.md`, RULE-104:** the pill glyphs include View, and the order becomes A, arrows,
  LB RB, Y, X, View, B, Start.
- **`rules/diagnostics.md`:** a rule for the `progress` lines of FR-19 to FR-21.
- **`README.md`:** a "Remembers where you were" line under What it does, and the Controls table
  with Snapshot on View / `x` and a Mark watched row.
- **`docs/design/README.md`:** the two Browse rows name this spec beside 005.
- **`rules/architecture.md`:** RULE-001's module list names the module that keeps watch progress
  and its file, and the RULE-004 check covers it.

For the owner, outside the change: export `docs/design/browse-series.png` and
`docs/design/browse-episodes.png` again with tile labels, bars and checks. Until then, this spec
wins where a picture disagrees.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-13 and UT-14 pass, and 005's and 006's UI tests still pass with the remade reference images.
- `cargo xtask ui-evidence` gives the new steps at every profile, opened and recorded as
  `rules/ui-testing.md`, RULE-002 and RULE-003 require.
- FR-3's thresholds are tested at 0, just under and at 5 %, mid-episode, just under and at 90 %, at
  the end of the file, and with no duration. FR-5 is tested for a rewatch stopped in each band.
- FR-8 is tested for a position under 5 s, a normal position, a watched episode with and without a
  position, and a position past the end.
- FR-9 is tested for no progress, an unfinished last played, a watched last played mid-season, at
  a season's end, at the series' end, a watched and unfinished last played, and a missing last
  played.
- Through `App::handle`: A on a tile focuses next up across seasons (FR-10); startup focuses the
  most recently played series (FR-11); the end of an episode focuses next up (FR-15); X and `w`
  toggle as FR-16 says and change the hint (FR-18); X does nothing on tiles, on pills and during
  playback; View and `x` take a snapshot everywhere (FR-17).
- A long press toggles without playing, and a touch that drags before 500 ms scrolls and toggles nothing (FR-16).
- The store round-trips through a write and a read; a missing, malformed or unwritable file
  behaves as Errors and edge cases says; entries for missing files survive a scan (FR-6).
- The tile labels of FR-13 and FR-14 are tested, including an unnumbered next up, a fully watched
  series, the wrap of Errors and edge cases, and a film unfinished, watched and new.
- The `progress` lines of FR-19 to FR-21 are tested.

**On a device** (verified by the owner)

- Watch half a Naruto episode, quit, start Shuriken again: Naruto's tile is focused and shows the
  episode, A then A resumes it a few seconds before where it stopped.
- Stop during the opening of a new episode: it starts from the beginning next time.
- Stop during the ending credits: the episode is watched and next up moves on.
- Pull the power mid-episode: the position is within about 10 s on the next run.
- X, the View button and a long press act as FR-16 and FR-17 say on the Legion Go 2 and the Steam
  Deck.
- NFR-1 and NFR-2 hold in the session report.

## Decisions

- **Percent thresholds, not chapters.** 5 % of a 24-minute episode is 72 s, inside a typical
  1:30 opening, and 90 % leaves 2:24, about a 1:30 ending, a 30 s preview and the last 24 s of the story, so an episode stopped in its final scene counts as watched. The same rule works for Western series
  and films (owner, 12 Dec 2026). Chapter names misfired on real files in 002, and the scan knows
  no durations, so the thresholds use the duration mpv reports on play.
- **Relative paths as keys.** A handheld's card mounts in different places, and the owner may
  point Shuriken at a new folder. A path relative to the media folder survives both. A renamed
  file loses its progress, which is cheaper than hashing every file on each scan.
- **Next up follows what you last played.** Skipping ahead or going back to rewatch moves next up
  with you, rather than pulling you back to the first episode you skipped.
- **Wrap to the first episode.** A fully watched series is ready to rewatch from the start.
- **Next up through selection, not a new action.** Making next up the selected season and the
  card the grid enters on keeps A on a tile meaning "into the grid" (005 FR-7). A second A plays,
  so you see where you are before it starts, and touch reaches next up with no new gesture.
- **Resume without asking.** A prompt costs a press every time for the rare case of starting
  over, and starting over is a 60 s seek or a mark unwatched away. The 5 s rewind gives back the
  context you lost when you stopped.
- **A rewatch never unwatches.** Stopping a rewatch partway keeps the check, so the watched record
  only changes when you change it.
- **X for watched, View for snapshot.** X is the natural button for a per-card action, and
  Snapshot is a diagnostic the owner uses rarely. Moving it to View frees X without touching `x`
  on the keyboard, and `w` gives the keyboard its own key for watched (owner, 12 Dec 2026).
- **Apple TV-style tile labels.** `S1, E5` tells you where you are in a series at a glance. Films
  have no episode to point at, so their tile shows the time left instead.
- **Monochrome progress.** The UI has no accent colour (`ui/theme.slint`). The bar uses the
  scrubber's rail and fill, so it reads as the same thing.
- **Keep progress for missing files.** An unplugged card must not wipe a season's history. The
  file grows by one small entry per episode ever played, which stays small for any real library.
- **Plain JSON on disk.** The report is plain text by `rules/diagnostics.md`, RULE-201. The store
  is data, not a report, and JSON is readable and easy to repair by hand.
- **Next up's row on top.** While the series row has focus, the grid shows one row of cards, so
  selecting a series with a next up scrolls its grid to put next up's row on top, and entering the
  grid keeps it there. The episodes before it are a move up away. Near a season's end, where too
  few rows follow next up's row to fill the grid, entering the grid shows the season's last rows
  instead, as any move in the grid does. Assumption: empty grid rows below a season's last card,
  while earlier cards sit hidden above, read as a fault.
- **Saves at the first frame and on a mark.** Besides the saves of FR-4, Shuriken saves when an
  episode shows its first frame and after each mark (FR-16), so last played and a mark survive a
  crash.
- **No frame, no record.** Back or Quit before an episode's first frame shows leaves its progress
  as it was and writes no FR-20 line, as a failure before the first frame does. Assumption: a
  playback that showed no frame has no position to record.
- **The stop line gives the stop.** FR-20's `position` is where playback stopped, also when FR-3
  cleared the saved position. A value mpv never reported is `unknown`, as `rules/diagnostics.md`
  writes any value that cannot be measured.
- **A replaced file shows its end first.** Shuriken learns a file's duration only once it plays,
  so resuming past the end of a replaced file shows its last frame, and the file ends at once.
  Shuriken then drops the saved position, marks nothing and plays the episode from 0:00.
  Assumption: mpv with `keep-open=yes` seeks a start past the end to the last frame, then reports
  the end (mpv 0.42, 12 Dec 2026).
- **Season numbers without zeros.** `<s>` drops leading zeros as `<e>` does: a season named
  `Season 02` shows `S2`.
- **Last played follows the order of plays.** Each last-played time is the clock's, or one
  millisecond after the newest time in the store when the clock reads earlier, so next up and the
  startup focus follow the order of plays even when the device's clock moves back.
- **A failed save is tried again.** After a save fails, each later save tries again, and only the
  run's first failure is reported (Errors and edge cases).
- **A longer UI check.** Twelve Layer B steps take about 41 s warm (006, Decisions), and a step
  that plays nothing about 2.9 s at `legion-go-2` (12 Dec 2026), so this spec's three steps bring
  `cargo xtask ui-check` to about 50 s, past 006 NFR-4's 45 s. A shorter wait would break
  `rules/ui-testing.md`, RULE-008, so the budget grows instead (NFR-4). Assumption: the new steps
  take as long as 005's steps, which play nothing either.
- **The stop's bar in Layer B.** Layer B plays the clip faster than real time: ALSA's `null`
  device takes all of the clip's audio at once, and the video then moves on by a 10 s frame every
  one to three seconds, so the `pause` step shows 0:30 at `legion-go-2`, `deck-lcd` and `tv-720`,
  and 0:20 at `tv-4k` (12 Dec 2026). `stop` therefore leaves the bar about a third to two thirds
  along, at a length that differs by profile and by run. Assumption: the clip stays under 90 %
  until `stop`, as Layer B plays it for about 8 s, which reaches 0:30 to 1:00.
