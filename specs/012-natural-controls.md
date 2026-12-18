---
id: "012"
title: "Natural Controls"
status: implemented
created: 2026-12-17
amends: ["001", "005", "006", "007"]
---

# 012: Natural Controls

Dec 17, 2026 · @Marco Vermeulen

## Summary

The gamepad works the way console media apps have taught people to expect. The layout stays
almost as it was; five habits change:

- **A shows before it pauses.** While a video plays, the first A brings up the bottom panel
  without pausing, and a second A pauses. If no second press comes, the panel hides after 3 s and
  the video plays on. Resuming leaves the panel up for the same 3 s. A seek while playing also
  brings up the panel, so you see where you landed.
- **B steps back one layer.** While playing with the panel up, B hides the panel; with it hidden,
  B leaves playback as before. On the series row, where B did nothing, B asks whether to quit.
- **Start no longer quits.** In games Start opens a menu, so pressing it out of habit closed
  Shuriken. Quitting moves to B on the series row, behind a confirmation. Start does nothing.
- **LB and RB set the volume while watching,** with a small pill that shows the level. The level
  is kept across runs.
- **Left and Right flow through the episode grid.** Right on the last card of a row goes on to
  the first card of the next row, and Left on the first card goes back to the last card of the
  row above, so Left and Right step through a season's episodes in order.

The info panel gets tidier: it always shows its heading, its hint pills go, and its Last input row
goes. The browse hint bar and the paused OSD's hint row stay.

It needs `specs/006-playback-overlays.md` and `specs/007-watch-progress.md` implemented first.
The look follows `rules/design.md` and the tokens in `ui/theme.slint`.

This spec overrides:

- `specs/001-steel-thread.md`: it amends the playback column of its Controls by screen table (A,
  D-pad, B, LB / RB and Start rows, Controls by screen below), and FR-16: Quit is reached through
  the quit dialog (FR-12) and `q`, no longer through Start, and replaces step 6 of its User flow
  (FR-11, FR-12).
- `specs/005-browse-screen.md`: it amends FR-3 (Left and Right in the grid move on to the next or
  previous row, FR-19), FR-8 (B on the series row asks to quit, FR-11) and
  FR-12 (the series row's hints, FR-15), and FR-13 (the hint bar shows B Quit while scanning and
  when a scan finds no videos, FR-15), and replaces the B and Start rows of its Controls by
  screen table (Controls by screen below).
- `specs/006-playback-overlays.md`: it replaces the out-of-scope item "An OSD while playing"
  (FR-1 to FR-6). It amends FR-1 (the bottom panel also shows while playing, FR-1), FR-9 (the hints
  while playing, FR-5), FR-10 (the heading always shows, FR-8), FR-11 (no Last input row, FR-9),
  FR-13 and FR-19 (the info stack without hints, FR-10), and replaces FR-12 (no info hints, FR-8)
  and FR-23 (FR-8). It amends its decision "Input is a mapped press": Start maps to no action, and
  LB and RB during playback map to the volume (FR-13). It amends its states `paused-info`,
  `paused-idle`, `info`, `info-letterbox` and every `paused-info-*` state, and the `pause` and `resume` steps
  of its Layer B steps (UI tests), and amends NFR-3 (NFR-2).
- `specs/007-watch-progress.md`: it replaces the info hints of FR-18 (FR-8), amends its
  `paused-info` state and its `rewind` step (UI tests), and amends NFR-4 (NFR-2).

## Scope

**In scope**

- The bottom panel while playing: shown by A, a seek or a resume, hidden after 3 s or by B.
- B on the series row and the quit dialog; Start mapped to nothing.
- Volume on LB and RB during playback, its pill, and keeping the level.
- The info panel without hints and without its Last input row, always with its heading.
- Left and Right moving across rows in the episode grid.

**Out of scope**

- Wrapping in the series row or the pills, or from the grid's last card back to its first.
- The browse hint bar and the paused OSD's hint row, beyond the hints FR-5 and FR-15 name.
- Remapping buttons, or any setting for the controls (`README.md`, Principles: opinionated over
  configurable).
- The system volume. LB and RB set the player's volume only; the device's own volume buttons work
  as before.
- Mute, and volume above 100 %.
- A volume or quit control by touch beyond the dialog's buttons (FR-12).
- The triggers, Start and the stick clicks: they stay unmapped.
- Any change to touch during playback: a tap still toggles the info panel and a double tap still
  pauses or resumes (001 FR-14, 006 FR-3).

## Terms

- **Playing OSD:** the bottom panel of 006 FR-4 shown while the video plays, without the Back
  button or the paused glyph (FR-1).
- **Paused OSD:** as in 006: the Back button, the paused glyph and the bottom panel, while paused.
- **OSD timeout:** 3 s without input while the playing OSD shows (FR-3). Input is as 006 FR-15
  defines it.

## Functional requirements

### Playing OSD

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Show | While the video plays and no OSD shows, A, Enter or Space shows the playing OSD and does not pause. The bottom panel is exactly the paused OSD's (006 FR-4 to FR-8, FR-24), in the same place (006 FR-18 to FR-22), with the hints of FR-5. The Back button and the paused glyph do not show. It appears at once, with no animation. |
| FR-2 | Pause | While the playing OSD shows, A, Enter or Space pauses. The bottom panel stays where it is, and the Back button and the paused glyph appear at once: the paused OSD of 006 FR-1, with its hints. |
| FR-3 | Timeout | The playing OSD hides at once, with no animation, after the OSD timeout. Every input while it shows starts the 3 s again, also a seek, Y, LB or RB, View, or a tap. The video plays on. |
| FR-4 | Seek | While the video plays and no OSD shows, Left, Right, Up and Down seek as before (10 s and 60 s) and show the playing OSD, which then follows FR-3. While it shows, they seek and start the 3 s again. |
| FR-5 | Hints | While playing, the bottom panel's hints are A Pause, ◀ ▶ 10 s, ▲ ▼ 60 s, Y Info (Y Hide while the info panel shows), B Hide, in the look of 006 FR-9. While paused they are 006 FR-9's: A Resume, ◀ ▶ 10 s, ▲ ▼ 60 s, Y Info, B Back. |
| FR-6 | Resume | A, Enter or Space while paused resumes, as before. The Back button and the paused glyph hide at once; the bottom panel stays as the playing OSD, with FR-5's playing hints, and hides after the OSD timeout (FR-3). A tap on the paused glyph (006 FR-3) and a double tap that resumes do the same. |
| FR-7 | B | While the playing OSD shows, B, Esc or Backspace hides it at once, and playback goes on. While playing with no OSD showing, and while paused, B leaves playback as before (001, 005 FR-10, 007 FR-15). |

### Info panel

| ID | Area | Requirement |
| --- | --- | --- |
| FR-8 | Heading | Replaces 006 FR-23 and amends 006 FR-10: the info panel always shows its heading (006 FR-5) and the divider below it, also while the bottom panel shows. The heading may then show twice, in the info panel and in the bottom panel. Replaces 006 FR-12 and the info hints of 007 FR-18: the info panel has no hints, and the tokens `info-hint-gap` and `info-hint-padding` go. |
| FR-9 | Rows | Amends 006 FR-11: the info panel has no Last input row. The rows are Hardware decoding, Video format, Frame rate, Audio, Subtitles, Dropped frames, CPU, Display, File. The session report's `last_input` key is unchanged (001 FR-19). |
| FR-10 | Fit | Amends 006 FR-13 and FR-19: the info stack is the info panel alone, with its heading. The info panel never overlaps the bottom panel at any display profile and with any picture, and at least `info-gap` lies between them. `info-gap` replaces the token `info-hints-gap`, with its value (15 px at the reference). With 16:9 and 1.85:1 pictures on a 16:10 screen, both panels still fit inside the picture (006, Errors and edge cases). |

### Quitting

| ID | Area | Requirement |
| --- | --- | --- |
| FR-11 | Ask | Amends 005 FR-8: B, Esc or Backspace on the series row opens the quit dialog. So does B while the browse screen shows no series: while scanning and when a scan finds no videos. B in the pills and the grid moves the focus to the selected series tile, as before. |
| FR-12 | Dialog | The quit dialog is a panel centred on the window, filled with `surface-raised`, with `panel-radius` corners and `panel-padding-x` and `panel-padding-y` inside. It reads `Quit Shuriken?` in the title role, above two buttons side by side, Cancel then Quit, each a pill with the on-screen button look and focus look of `rules/design.md`, RULE-003, at least the touch target of `rules/ui.md`, RULE-101. Cancel has focus when the dialog opens. While it shows, the dialog holds the only focus (`rules/ui.md`, RULE-003): Left and Right, on the D-pad, the arrows or the left stick (005 FR-3), move between its buttons, and every other control of the browse screen does nothing. A, Enter or Space presses the focused button. B, Esc or Backspace closes the dialog, as Cancel does. A tap on a button presses it; a tap elsewhere closes the dialog. Cancel closes the dialog and puts the focus back where it was. Quit quits, as `q` does. The dialog appears and goes at once, with no animation. |
| FR-13 | Start | Start maps to no action anywhere. Amends 006's decision "Input is a mapped press": Start is no longer input for 006 FR-15 or a wake for FR-16. `q` still quits at once from any screen, as before. Closing the window still quits with no dialog. |
| FR-14 | Scan | A scan that finishes while the dialog shows leaves it open with its focus unchanged. The browse screen behind it updates as usual, and Cancel then focuses the tile the scan chose (005 FR-1, 007 FR-11). |
| FR-15 | Hints | Amends 005 FR-12: the series row's hints are A Episodes, LB RB Page, B Quit. While the quit dialog shows, the hint bar shows A Select, B Cancel. While the browse screen shows no series, the hint bar shows B Quit. The pills' and the grid's hints are unchanged (005 FR-12, 007 FR-18). |

### Volume

| ID | Area | Requirement |
| --- | --- | --- |
| FR-16 | Volume | During playback, playing or paused, LB lowers the player's volume by 5 and RB raises it by 5, between 0 and 100 %. The keys `-` and `=` do the same. On the browse screen LB and RB still page (005 FR-6), and `-` and `=` do nothing. A press at 0 or 100 changes nothing and still shows the pill. |
| FR-17 | Pill | Each volume press that acts shows the volume pill for 1.5 s from the last press: a pill `back-height` tall, its top on the overlay frame's top edge, centred between its left and right (006 FR-18), and moved clear of the picture's top edge as 006 FR-21 moves the Back button, a solid `Theme.overlay` fill (`rules/design.md`, RULE-004), holding the speaker icon of 006 FR-24 and the level in body (`70 %`). It shows over whatever else shows, appears and goes at once, and never moves another overlay. It shows alone when no OSD shows: a volume press shows neither OSD. |
| FR-18 | Kept | The level is kept across runs in `$XDG_DATA_HOME/shuriken/player.json` (default `~/.local/share/shuriken/`), read at startup and written after each change, with the safe writes of 007 FR-7. The first run, and a run whose file is missing or unreadable, starts at 100 %. Every file plays at the kept level. The report records a `player` line once the file is read, with `volume=<n>` and `status=ok`, `status=missing` or `status=unreadable`. A failed write is reported once per run, and the level is then kept in memory. |

### Episode grid

| ID | Area | Requirement |
| --- | --- | --- |
| FR-19 | Across rows | Amends 005 FR-3 for the grid: Right on the last card of a grid row moves the focus to the first card of the next row, and Left on the first card of a row moves it to the last card of the row above, scrolling the grid so the focused card shows (`rules/ui.md`, RULE-003). Right on the grid's last card and Left on its first card have no effect: the focus never wraps from the end of the season to its start, and Left never leaves the grid for the pills or the series row. Up and Down are unchanged. The left stick does the same, with its auto-repeat (`rules/ui.md`, RULE-102), so a held stick steps through the season's episodes in order and stops at either end. The series row and the pills still stop at their ends. |

### Controls by screen

These rows replace the matching rows of 001's playback column and of 005's table; the others are
unchanged.

| Control | Series row | Pills | Grid | Playback |
| --- | --- | --- | --- | --- |
| A, Enter, Space | Into the grid | Into the grid | Play | Show the playing OSD; with an OSD showing, pause / resume (FR-1, FR-2, FR-6) |
| D-pad / arrows Left, Right | As before | As before | Previous / next card, across rows (FR-19) | Seek as before, and show the playing OSD (FR-4) |
| D-pad / arrows Up, Down | As before | As before | As before | Seek as before, and show the playing OSD (FR-4) |
| B, Esc, Backspace | Ask to quit (FR-11) | To the selected series | To the selected series | Hide the playing OSD; otherwise back (FR-7) |
| LB / RB | A page of tiles | No effect | A page of rows | Volume down / up (FR-16) |
| `-`, `=` | No effect | No effect | No effect | Volume down / up (FR-16) |
| Page Up / Page Down | A page of tiles | No effect | A page of rows | No effect |
| Start | No effect | No effect | No effect | No effect |
| q | Quit | Quit | Quit | Quit |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| A pressed before the file has loaded | The playing OSD shows the position alone (006 FR-8), and hides after the OSD timeout. |
| The episode ends while the playing OSD shows | Back to browse as before (005 FR-11, 007 FR-15); the OSD goes with playback. |
| The playing OSD times out while the info panel shows | Only the bottom panel hides; the info panel stays until Y. |
| A volume press while the playing OSD shows | The volume changes, the pill shows, and the OSD's 3 s start again. |
| A volume press while the paused OSD is hidden by 006 FR-15 | Only wakes the OSD (006 FR-16): the volume does not change and the pill does not show. |
| A subtitle on screen while the playing OSD shows | It is lifted above the bottom panel (006 FR-14), and returns to its place when the OSD hides. |
| Double tap on the video while the playing OSD shows | Pauses: the paused OSD shows, as FR-2. |
| `player.json` holds a level outside 0 to 100 | The level is clamped into that range. |
| Right on the last card of the row above a shorter last row | The focus moves to the last row's first card, as on any row. |
| Left on the first card of the grid's top row | No effect; Up still goes to the pills or the series row (005 FR-4). |
| A season of one row | Left and Right stop at its ends, as before. |
| Esc pressed twice quickly on the grid | The first moves the focus to the series tile, the second opens the quit dialog. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Responsiveness | The playing OSD and the volume pill appear in the frame after the press, as the paused OSD does (006, Decisions, 'Instant, not animated'). 006 NFR-1 holds with the playing OSD showing during 1080p playback. |
| NFR-2 | UI check | Amends 007 NFR-4: `cargo xtask ui-check` takes under 75 s on a warm build, with the steps of this spec. `cargo xtask ui-evidence` finishes all 10 profiles within 6 minutes (amends 006 NFR-3). Layer A still adds under 5 s to `cargo test`. |

## UI tests

These tests use the harness, profiles, test library, states and fit rules of 003, 005, 006 and
007, unchanged except where this section overrides them.

### States

| State | What it shows |
| --- | --- |
| `info`, `info-letterbox` (006) | Remade: the info panel with its heading, nine rows ending in File, and no hints. |
| `paused-info` and every `paused-info-*` state (006, 007) | Remade: the info panel with its heading and no hints above the paused OSD, at least `info-gap` apart (FR-10). |
| `paused-idle` (006) | Remade: only the info panel, with its heading and without hints. |
| 005's and 007's series row states | Remade: the hint reads B Quit. |
| `scanning`, `empty` (005) | Remade: the hint bar shows B Quit. |
| `playing-osd` | Playing 葬送のフリーレン's first episode: the bottom panel with the playing hints (FR-5), no Back button and no paused glyph. |
| `playing-osd-info` | `playing-osd` with the info panel showing, with its heading. |
| `volume` | Playing, no OSD, the volume pill at 70 %. |
| `volume-paused` | The paused OSD with the volume pill at 0 %. |
| `volume-scope` | `volume-paused` with a 2.39:1 picture. |
| `quit` | The series row with the quit dialog, Cancel focused, and the hints A Select, B Cancel. |
| `quit-empty` | A scan that found no videos, with the quit dialog after Right: Quit focused. |

### Layer B steps

The `pause` step of 006 now reads:

| Step | Keys | Shows |
| --- | --- | --- |
| `pause` | space space | The paused OSD over the clip, the subtitle above the bottom panel: the first space shows the playing OSD, the second pauses (FR-1, FR-2). |

The `resume` step of 006 hides the playing OSD itself, so it takes no longer than in 007:

| Step | Keys | Shows |
| --- | --- | --- |
| `resume` | space Escape | Playing, the info panel showing with its heading, no OSD (Escape hides it, FR-7), the subtitle back in its usual place. |

007's `rewind` folds into `pause-info`, whose row now reads:

| Step | Keys | Shows |
| --- | --- | --- |
| `pause-info` | y Down | The paused OSD and the info panel, the scrubber at 0:00 of 1:30. |

`seek` then always moves from 0:00 to 0:10, so no two steps show the same screen.

This step is added after 007's:

| Step | Keys | Shows |
| --- | --- | --- |
| `ask-quit` | Escape Escape | The series row with 葬送のフリーレン selected and the quit dialog, Cancel focused. |

`stop` still shows the bar at 0:10 of 1:30 (007, Decisions, 'The stop's bar in Layer B'): `resume` takes no longer than in 007.

### Fit rules

- **Must fit whole:** `Quit Shuriken?`, Cancel, Quit, the volume pill's level, and the new hint
  labels (Pause, Hide, Quit, Select, Cancel).

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-15 | A | Each state above, drawn at every profile of 003, passes every layout check with the fit rules of 005, 006 and this spec, and matches its reference image at that profile. |
| UT-16 | A | In every state with the info panel and the bottom panel, at every profile, they do not overlap and at least `info-gap` lies between them (FR-10). |
| UT-17 | A | The quit dialog's buttons pass the touch-target check of 005's override of 003 FR-8, at every profile. |
| UT-18 | B | `cargo xtask ui-check` passes with the steps above, under 006 UT-9's conditions. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/ui.md`, RULE-002:** the table becomes:

  | Action | Gamepad | Keyboard | Touch |
  |---|---|---|---|
  | Move (browse) | D-pad, left stick | Arrows | Drag the series row or the episodes, tap a series or season |
  | Page (browse) | LB / RB | Page Up / Page Down | |
  | Play (browse) | A | Enter, Space | Tap an episode |
  | Show the OSD, then pause / resume (playback) | A | Enter, Space | Double tap the video / tap the paused glyph |
  | Seek 10 s / 60 s (playback), showing the OSD | Left, Right / Up, Down | Same arrows | |
  | Volume (playback) | LB / RB | -, = | |
  | Info panel | Y | y | Tap the video |
  | Snapshot to report | View | x | |
  | Mark watched or unwatched | X | w | Long press an episode |
  | Back; hide the OSD while playing | B | Esc, Backspace | Back button |
  | Quit | B on the series row, then Quit | q | Quit in the quit dialog |

- **`rules/ui.md`, Core Principles 3:** add 'A or a seek shows the bottom panel for 3 s; it never
  stays up while playing without input'.
- **`README.md`:** the controls table follows RULE-002 (`rules/ui.md`, which requires it): the
  Quit row becomes 'B on the series row, then Quit', a Volume row is added (LB / RB, `-` / `=`),
  and the Pause row says the first press shows the controls.
- **`rules/diagnostics.md`:** add the `player` line of FR-18: `volume=<n>` and `status=ok`,
  `status=missing` or `status=unreadable`.
- **`docs/legion-go-2.md`:** step 2 of 'Add it to Steam' ends 'B on the series row, then Quit,
  quits.', and the reconnect test drops 'holding Start to switch it off would quit Shuriken first'.
- **`rules/architecture.md`:** RULE-001's module list names the module that keeps the player's
  volume in `player.json`, and the RULE-004 check covers it.
- **`docs/design/README.md`:** the Info panel row no longer mentions the Y and View hints.

For the owner, outside the change: export `docs/design/playback-info.png` again without the info
hints and the Last input row. Until then, this spec wins where the picture disagrees.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-15 to UT-18 pass, and 007's UT-13 and UT-14 still pass, and `cargo xtask ui-evidence` gives, at every profile, one screenshot per
  step that shows what its row says, opened and recorded as `rules/ui-testing.md`, RULE-002 and
  RULE-003 require.
- Through `App::handle`, with time driven by the test: A while playing shows the playing OSD and
  does not pause; a second A pauses; the playing OSD hides 3 s after the last input and not
  before; each input of FR-3 restarts the 3 s; a seek while playing seeks and shows the OSD; A
  while paused resumes with the bottom panel still showing, which hides after 3 s; B with the
  playing OSD showing hides it and does not leave playback; B with no OSD showing leaves playback.
- Through `App::handle`: B on the series row opens the quit dialog with Cancel focused; Left and
  Right move between its buttons and nothing else moves; A on Cancel and B close it with the
  focus back on the tile; A on Quit quits; with no series, B opens the dialog.
- The gamepad mapping gives Start no action, so a Start press reaches neither `App::handle` nor
  006 FR-15's idle timer.
- Through `App::handle`: B while scanning, then a finished scan, then Cancel focuses the startup
  tile.
- Through `App::handle`: LB and RB during playback change the volume by 5 within 0 to 100 and show
  the pill for 1.5 s; on the browse screen they page as before; the level is written to
  `player.json` and read at the next start; a missing, unreadable or out-of-range file gives 100 %
  or the clamped level.
- Through `App::handle`: Right on a row's last card focuses the next row's first card, also when
  the next row is the shorter last one; Left on a row's first card focuses the row above's last
  card; Right on the grid's last card and Left on its first do nothing; a held left stick walks
  across rows and stops at the season's last card; the series row and pills still stop at their
  ends.
- The info rows of FR-9 are tested from the same inputs as 006's, in order, without Last input.
- The info panel shows its heading with and without the bottom panel (FR-8).

**On a device** (verified by the owner)

- On the Legion Go 2, A during an episode shows the bottom panel without a hitch in playback, and
  it hides about 3 s later; A twice pauses; resuming leaves the panel up for about 3 s.
- LB and RB change the volume audibly, the pill shows the level, and the level is the same after
  quitting and starting again.
- B from the grid twice asks to quit; Cancel returns to the series row; Quit quits.
- Start does nothing in Shuriken. In Gaming Mode, Steam's own use of the buttons is unaffected.
- 006 NFR-1 holds in the session report with the playing OSD shown repeatedly during 1080p
  playback.

## Decisions

- **The layout mostly stays.** Starting from the minimum (D-pad to move and seek, A to choose and
  pause, B to go back), every other action the owner wanted to keep landed where it already was:
  Y info, X mark watched, View snapshot, LB and RB page, Up and Down seek 60 s. What felt wrong was
  Start quitting, A pausing before you could see where you were, and the info panel's clutter
  (owner, 17 Dec 2026).
- **Show, then act.** YouTube's TV app, as wrapped by VacuumTube, shows its controls on the first
  press and pauses on the second. Seeing the position before deciding is what a remote-style
  player trains people to expect, and an accidental press no longer stops the video.
- **3 s.** Long enough to glance at the time and title, short enough that the panel never feels
  stuck over the picture (owner's choice of 3, 5 or 8 s).
- **The panel stays after resume.** It shows where playback picks up, then gets out of the way.
- **B peels one layer.** Hiding the panel before leaving playback means a B meant for the panel
  never ends the episode. When no panel shows, B leaves at once as before, so leaving costs one
  press more only right after A or a seek.
- **Quit behind B.** On Android TV and most console apps, backing out of the top screen is how you
  leave. The dialog makes that safe, with Cancel focused so a stray A does nothing. The dialog
  also catches B on an empty library, which otherwise had no way out by gamepad.
- **Start does nothing.** Without a menu to open, mapping Start to anything else would repeat the
  surprise it caused. Steam's own button still reaches Exit Game in Gaming Mode.
- **Volume on the bumpers.** The bumpers are free during playback and hard to press by accident,
  unlike the triggers, which Plex users report brushing into big seeks. The step of 5 gives 20
  steps from silence to full. Above 100 % mpv amplifies and can clip, so the range stops there.
- **A pill for the volume.** Hearing the change is not enough at the ends: at 0 % nothing tells
  you the press worked. The pill sits on the frame's top edge, away from the bottom panel and the
  info panel, and does not count as an OSD, so it never lifts subtitles.
- **The player's volume, not the system's.** Gamescope and the device own the system volume;
  Shuriken changes only mpv's, which multiplies with it.
- **A file of its own for the volume.** `progress.json` holds progress per episode; the volume is
  one value for the player, kept apart so either file can change shape alone.
- **`-` and `=`.** Page Up and Page Down page the browse screen as LB and RB do, but Page Up
  turning the volume down would read backwards. `-` and `=` (the unshifted `+`) say what they do.
- **The info panel always has its heading.** Leaving it out while the bottom panel showed made the
  panel change shape on pause and look different from the panel alone (owner, 17 Dec 2026). The
  space of its hints and the Last input row pays for it: at the `legion-go-2` profile with a 16:9
  picture, the panel then ends about 120 px above the bottom panel (snapshots, 17 Dec 2026).
- **No info hints.** Y opened the panel, so Y closing it needs no reminder, and the snapshot is a
  developer's tool the README documents.
- **Last input goes, Dropped frames stays.** Last input repeats the press that opened the panel and
  stays in the session report. Dropped frames is the first sign of a playback problem on a device.
- **The grid reads like a list.** Episodes have an order, and the grid is only that order folded
  into rows, so Left and Right follow it from row to row, as a page of text does (owner, 17 Dec
  2026). The series row and the pills are single rows, so they have no next row to flow into.
- **No wrap at the ends.** Going from the last episode back to the first would hide where the
  season ends; stopping there, as 005 does, keeps the ends of the season clear.
- **The hint rows stay.** Without its hint row, the bottom panel would end at the scrubber and look
  unfinished; the browse hint bar is out of the owner's scope for this change.
- **Two `player` lines.** The report already holds a `player` line with mpv's options (`vo`,
  `hwdec`, `keep_open`, `ao`), written when mpv starts. FR-18's line is a second `player` line,
  written after it, with `volume` and `status` alone, and the first keeps its keys
  (`rules/diagnostics.md`, RULE-002). Assumption: one label may hold lines of more than one kind,
  as `progress` does (007 FR-19 to FR-21).
- **An unreadable `player.json` stays where it is.** It holds one value, so it is not moved aside
  as `progress.json` is (007, Errors and edge cases): its read error is reported
  (`rules/diagnostics.md`, RULE-005), and the next volume change replaces the file. Without a data
  folder the level starts at 100 %, the line reads `status=missing`, and the level is kept in
  memory.
- **Only `q` passes the dialog.** While the quit dialog shows, View and `x` take no snapshot, as
  FR-12 leaves every other control without effect. `q` still quits (FR-13).
- **The dialog's buttons.** Each button is `back-height` tall, with its label in the control role
  and `pill-padding-x` either side, as on a season pill. At rest it is filled with `surface` and
  its label is `text`, so both read as buttons on the `surface-raised` panel; the focused one has
  the look of `rules/design.md`, RULE-003. The title sits `panel-line-gap` above the buttons, and
  the buttons lie `tile-gap` apart. Assumption: `rules/design.md` gives an on-screen button a
  focused look only, so its look at rest is chosen here from the tokens `Theme` already has.
