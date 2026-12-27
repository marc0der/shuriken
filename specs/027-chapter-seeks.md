---
id: "027"
title: "Chapter Seeks and Replay Subtitles"
status: implemented
created: 2026-12-25
amends: ["001", "002", "006", "012", "016", "017", "018"]
---

# 027: Chapter Seeks and Replay Subtitles

Dec 25, 2026 · @Marco Vermeulen

## Summary

The D-pad seeks without getting in the way. Today every seek brings up the bottom panel for 5 s,
and the subtitles jump up above it and back down, so a seek interrupts the very lines you
went back for. From now on:

- **Left and Right seek quietly.** They seek 10 s as before, but bring up no panel, so the
  subtitles stay where they are. A small pill at the top of the picture, where the volume pill
  shows, says what happened and where you landed: `−10 s · 12:34`.
- **Left turns subtitles on for the replay.** When no full subtitles show, such as an English
  film played with no subtitles, Left also turns on English subtitles until playback is back
  where it was. You went back because you missed what was said, so the replay shows it. This is
  Apple TV's "What did she say?" and Roku's captions on replay, on a button.
- **Up and Down move by chapter.** Up goes to the next chapter and Down to the start of this one,
  or to the previous one right after a chapter starts. The pill names the chapter you land on:
  `Part B`. A file without chapters keeps the 60 s seek.

A still shows the bottom panel, and the panel still lifts the subtitles above it (006 FR-14).

It needs `specs/012-natural-controls.md`, `specs/017-osd-timeout.md`,
`specs/018-steady-hints.md` and `specs/019-skip-hints.md` implemented first. The look follows
`rules/design.md` and the tokens in `ui/theme.slint`.

This spec overrides:

- `specs/001-steel-thread.md`: it amends FR-9 ("seek 60 s back or forward" becomes a chapter
  move, or 60 s without chapters, FR-6 to FR-9) and the Up, Down row of its Controls by screen
  table (Controls by screen). It amends FR-19: a double quote inside a report value is written
  as `'` (Addendum, FR-22).
- `specs/002-track-selection.md`: it amends FR-11: during a replay the Subtitles row shows the
  replay's track (FR-11), and it replaces the out-of-scope item 'Switching tracks during
  playback' for the replay alone (FR-10 to FR-12).
- `specs/006-playback-overlays.md`: it amends FR-9: the paused hint `▲ ▼ 60 s` reads
  `▲ ▼ Chapter` in a file with chapters (FR-16).
- `specs/012-natural-controls.md`: it replaces FR-4 (FR-1 to FR-5). It amends FR-5 (the
  `▲ ▼` label, FR-16) and FR-17 (the volume pill and the seek pill share one place, FR-14). It
  replaces the D-pad rows of its Controls by screen table (Controls by screen). It amends the
  Summary's 'A seek while playing also brings up the panel', the In scope item 'The bottom panel
  while playing: shown by A, a seek or a resume' and the decision 'B peels one layer': a seek
  no longer shows the panel, so the panel is shown by A or a resume alone (FR-1), and its
  automated acceptance criterion 'a seek while playing seeks and shows the OSD' (FR-1).
- `specs/016-demo-library.md`: it amends FR-1, FR-4, FR-5, FR-6 (the film has the size its encoding gives it) and FR-7 (a run keeps the film when it is at its path, whatever its size, and makes it only when it is missing): the demo library also holds a
  demo film with English audio and English subtitles that do not show at first (Addendum,
  FR-24).
- `specs/017-osd-timeout.md`: it amends its automated acceptance criterion: a seek no longer
  shows the OSD (FR-1).
- `specs/018-steady-hints.md`: it amends Terms, 'Widest label of a slot': in the bottom panel
  rows, the `▲ ▼` slot's widest label is the wider of `60 s` and `Chapter` (FR-16), and its
  Errors and edge cases row 'A slot whose label never changes', which no longer holds for ▲ ▼
  (FR-16).

## Scope

**In scope**

- What Left, Right, Up and Down do during playback, playing and paused, and what shows when they
  act.
- Turning English subtitles on for a replay after Left, and back off.
- Moving by chapter with Up and Down.
- The seek pill, and its place shared with the volume pill.
- The `▲ ▼` hint's label.
- Two new report lines, `replay` and `chapter`.

**Out of scope**

- Where subtitles sit while the bottom panel or a skip hint shows: the lift of 006 FR-14 and
  019 FR-19 stays.
- The 10 s step, and the 60 s step in a file without chapters.
- Chapter marks on the scrubber, a chapter list, or seeking by touch (006, Out of scope).
- Choosing subtitles in any other way: no subtitle menu, and no subtitles turned on by any other
  control.
- Track choice at a file's start (002).
- The left stick during playback: it still does nothing.
- Skip hints (019, 022): a chapter move or seek that lands in or out of a segment shows or hides
  the hint as 019 FR-11 already says.

## Terms

- **Chapter:** as in 019, Terms: a title, possibly empty, and a start, taken in order of start,
  with chapters under 1 s left out.
- **With chapters:** a file whose chapter list has been read, holds two or more chapters,
  and has no chapter longer than 15 minutes. Before the list is read, with fewer than two
  chapters, or with a longer chapter, the file has no chapters (FR-8).
- **Chapter name:** the chapter's title, or `Chapter <n>`, where n counts the file's chapters
  from 1, when the title is empty or holds only digits, spaces and punctuation (`01`,
  `00:05:00.000`).
- **Full subtitles:** a subtitle track that passes 002 FR-5's step 2, Full dialogue: not marked
  forced, and its title holds neither "signs" nor "songs", matched as in 002 FR-6.
- **Replay:** the stretch after Left during which FR-10 shows English subtitles.
- **Mark:** where playback was when the replay began, the end of the replay.
- **Seek pill:** the pill of FR-13.

## Functional requirements

### Left and Right

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | No panel | Replaces 012 FR-4: while the video plays and no OSD shows, Left seeks 10 s back and Right 10 s forward, and neither shows the playing OSD. Subtitles stay where they are. |
| FR-2 | Panel up | While the playing OSD shows, Left and Right seek as in FR-1, the panel stays, its scrubber follows the new position (006 FR-8), and its OSD timeout starts again (012 FR-3). While paused, they seek and the paused OSD stays, as before. |
| FR-3 | Pill | Every Left and Right that seeks shows the seek pill (FR-13), playing or paused, with or without an OSD. |
| FR-4 | One step a press | During playback, each press of Left, Right, Up or Down acts once. Holding it does not repeat, and a keyboard's own key repeat is ignored. |
| FR-5 | Wake | 006 FR-16 holds: while the paused OSD is hidden by the idle hide, the first press only brings it back. It neither seeks nor shows the pill. |

### Up and Down

| ID | Area | Requirement |
| --- | --- | --- |
| FR-6 | Next | Amends 001 FR-9: in a file with chapters, Up seeks to the start of the first chapter that starts more than 1 s after the position, which, while a seek Shuriken asked for is under way (FR-20), is where the last such seek lands. When there is none, Up does not seek. |
| FR-7 | Previous | Amends 001 FR-9: in a file with chapters, Down seeks to the start of the last chapter that starts at least 3 s before the position, counted as in FR-6. When there is none, it seeks to 0:00. So Down more than 3 s into a chapter restarts it, and Down within 3 s of its start goes to the chapter before. |
| FR-8 | No chapters | In a file without chapters, Up seeks 60 s forward and Down 60 s back, as before. |
| FR-9 | No panel | Up and Down show no OSD, as Left and Right (FR-1, FR-2), and show the seek pill (FR-13). |

### Replay subtitles

| ID | Area | Requirement |
| --- | --- | --- |
| FR-10 | Start | A Left that seeks while no full subtitles show, and while the file has at least one English (002 FR-1, FR-2) subtitle track that is full subtitles, starts a replay. Its mark is the position just before the Left. The audio's language does not matter, and a forced or signs track that shows does not count as full subtitles. |
| FR-11 | Track | The replay shows the English full subtitles track that 002 FR-5's steps 1 and 3, External then Plain, choose among them, as 002 FR-4 applies its steps. It shows from the moment the seek lands, with the cue at that position if there is one. It is placed like any subtitles, lifted when 006 FR-14 or 019 FR-19 lift them. The subtitle chip (006 FR-6) and the info panel's Subtitles row (002 FR-11) show it while it plays. |
| FR-12 | End | The replay ends, and the track that showed before it comes back, or none if none showed, when the first of these happens: playback reaches the mark; a seek lands at or past the mark, by Right, a skip hint or any other seek; Up or Down acts; or playback of the file stops. A further Left during a replay seeks and keeps the replay and its mark. Pausing keeps it. After it ends, the next Left can start a new one. |

### The seek pill

| ID | Area | Requirement |
| --- | --- | --- |
| FR-13 | Look | The seek pill has the volume pill's place and look (012 FR-17): `back-height` tall, its top on the overlay frame's top edge, centred, clear of the picture's top edge, a solid `Theme.overlay` fill, text in body. It shows for 1.5 s from the last press that showed it, appears and goes at once, shows over whatever else shows, and never moves another overlay or the subtitles. It is at most half the overlay frame's width; a longer chapter name elides, and nothing else in it elides. It reads: |
| | | **Left, Right:** the step and the position, `−10 s · 12:34` or `+10 s · 12:44`. While a replay is on, the subtitles icon of 006 FR-24 comes first. |
| | | **Up, Down with chapters:** the chapter name of the chapter the press seeks to (`Part B`), from the frame after the press, whatever position mpv reports while the seek lands. When Down seeks to 0:00 before the first chapter, the position alone (`0:00`). When Up does not seek (FR-6), the name of the chapter the position is in. |
| | | **Up, Down without chapters:** the step and the position, `+60 s · 13:34` or `−60 s · 11:34`. |
| | | The step uses the minus sign of 006 FR-7. The position is where the seek lands until mpv reports it, then the latest from mpv, as 006 FR-8 gives it, and uses 006 FR-7's format. |
| FR-14 | One place | Amends 012 FR-17: the seek pill and the volume pill share one place, and only one shows. A press that shows one replaces the other at once. |
| FR-15 | Touch | The seek pill takes no taps: a tap on it acts as a tap on the video beneath. |

### Hints

| ID | Area | Requirement |
| --- | --- | --- |
| FR-16 | Label | Amends 006 FR-9 and 012 FR-5: in a file with chapters, the bottom panel's `▲ ▼` hint reads `▲ ▼ Chapter`, playing and paused. Without chapters it reads `▲ ▼ 60 s` as before. Amends 018, Terms: the `▲ ▼` slot's widest label is the wider of `60 s` and `Chapter`, so no glyph or label moves when the chapter list is read (018 FR-2). |

### Report

| ID | Area | Requirement |
| --- | --- | --- |
| FR-17 | Replay | Each start and end of a replay records one `replay` line: `action` of `on` or `off`; `reason` of `left` for `on`, and of `mark`, `seek`, `chapter` or `stop` for `off`; `sub`, the subtitle track playing after the change, as mpv's track number or `no`; `mark` and `position`, each in seconds with two decimals. |
| FR-18 | Chapter | Each Up or Down in a file with chapters records one `chapter` line: `direction` of `next` or `previous`; `moved` of `yes` or `no`; `index`, the chapter the press seeks to, as the pill names it (FR-13), number from 1, or `none` at 0:00 before the first chapter; `title`, the chapter the press seeks to, as the pill names it (FR-13), name in double quotes; `from`, the position counted as in FR-6, and `to`, each in seconds with two decimals. |
| FR-19 | Keys | Every key is present on every line of its kind (`rules/diagnostics.md`, RULE-002). |

## Controls by screen

These rows replace the matching playback rows of 001 and 012; the others are unchanged.

| Control | Playback |
| --- | --- |
| D-pad / arrows Left, Right | Seek 10 s back / forward, show the seek pill, no OSD; Left may turn subtitles on for the replay (FR-1 to FR-5, FR-10) |
| D-pad / arrows Up, Down | Next chapter / this or the previous chapter, or 60 s forward / back without chapters; show the seek pill, no OSD (FR-6 to FR-9) |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| Left at 0:04 | It seeks to 0:00; the pill reads `−10 s · 0:00`. A replay, if FR-10 starts one, runs to the mark at 0:04. |
| Right within 10 s of the end | As before: the file plays to its end and playback returns to the browse screen (007 FR-15). |
| A Japanese-rule file, full English subtitles showing | Left seeks with no replay: full subtitles already show. |
| A dubbed episode playing English audio with no subtitles | Left starts a replay, as for a film (FR-10). |
| Only a forced or signs track showing | Left starts a replay with the full track; the forced track comes back when it ends (FR-12). |
| The file's only English tracks are forced or signs | No replay: the file has no English full subtitles (FR-10). Left seeks, and the pill has no icon. |
| Full subtitles in another language showing | No replay: full subtitles show. |
| No English subtitle track at all | Left seeks, and the pill has no icon. |
| Three quick Lefts from 12:30 | The replay's mark stays at 12:30; subtitles show from 12:00 until 12:30. |
| Left, then Right that lands short of the mark | The replay goes on to the mark. |
| Left during a replay, then pause | Subtitles stay on while paused; the replay goes on after resume. |
| `Skip Intro` pressed during a replay | A seek past the mark ends the replay; one short of it keeps it (FR-12). |
| The replay track has no cue in the stretch replayed | No subtitle shows; the replay still ends at the mark. |
| Left before mpv has reported a position | It seeks as before; with no position there is no mark, so no replay. |
| Down at 0:01 in the first chapter, or before it | It seeks to 0:00 (FR-7). |
| Up in the last chapter | No seek; the pill names the last chapter, and the `chapter` line has `moved=no`. |
| Up and the next chapter starts within 1 s | That chapter is skipped, so Up never lands where it already is (FR-6). |
| Chapters `Chapter 01`, `Chapter 02` | Their titles show as they are. Empty or digits-only titles show as `Chapter <n>`. |
| Up or Down into an intro, recap or credits | The skip hint shows as 019 FR-11 says. |
| Up or Down while the chapter list is not read yet | 60 s, and the hint reads `▲ ▼ 60 s`; once the list is read, chapters, and the hint reads `▲ ▼ Chapter` without moving (FR-16). |
| Volume pressed while the seek pill shows, or the other way round | The newest pill replaces the other at once (FR-14). |
| A seek while the paused OSD shows | The OSD stays and its scrubber moves, and the seek pill shows above it at the frame's top (FR-2, FR-3). |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Render cost | 006 NFR-1 holds with the seek pill showing, during 1080p playback, while seeking 10 s once a second. |
| NFR-2 | Responsiveness | The pill shows on the frame after the press. Switching subtitles for a replay never uses a waiting call on the UI thread (006 FR-8), and keeps `ui_ticks/s` at 100 or more (001 NFR-3). |
| NFR-3 | UI check | 026 NFR-3 still holds: `cargo xtask ui-check` takes under 85 s on a warm build, and `cargo xtask ui-evidence` finishes all 10 profiles within 7 minutes. |

## UI tests

These tests use the harness, profiles, test library, states and fit rules of the specs before
this one, unchanged except where this section changes them.

### States

| State | What it shows |
| --- | --- |
| Every state with the bottom panel | Remade: the `▲ ▼` slot is as wide as `Chapter` (FR-16); the test clip has no chapters, so the label still reads `60 s`. |
| `seek-pill` | Playing, no OSD, the seek pill reading `−10 s · 0:05`, the subtitle in its usual place. |
| `seek-pill-replay` | `seek-pill` with the subtitles icon first in the pill. |
| `chapter-pill` | Playing, no OSD, the seek pill reading `Part B`. |
| `chapter-pill-long` | `chapter-pill` with a chapter name too long for half the frame, elided. |
| `chapter-osd` | The playing OSD of a file with chapters, its hint reading `▲ ▼ Chapter`, with the seek pill reading `Part B`. |
| `seek-pill-paused` | The paused OSD with the seek pill reading `+10 s · 0:15`. |
| `seek-pill-scope` | `seek-pill` with a 2.39:1 picture. |

### Layer B

No new step. The seek pill shows for 1.5 s, so a step that presses Left, Right, Up or Down
during playback waits the pill out before its first redraw: 3 s, the pill's 1.5 s plus
`BUFFER_EXPIRY_TIME` (`rules/ui-testing.md`, RULE-008). So `pause-info` and `seek` still show
what they show today. The test clip has no chapters, so the Down of `pause-info` still seeks 60 s back.

### Fit rules

- **Must fit whole:** the seek pill's step and position, its icon, and the hint label `Chapter`.
- **May elide:** the chapter name, inside half the overlay frame's width.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-43 | A | Each state above, at every profile, passes every layout check, with the seek pill where the volume pill sits (012 FR-17) and no wider than half the frame. |
| UT-44 | A | The pixel hash of every state with the bottom panel changes, and of no other existing state. `cargo xtask ui-diff` shows each changed render differs only in the hint row; its images are opened and each new render justified in the progress log, as `rules/ui-testing.md`, RULE-005 requires. |
| UT-45 | B | `cargo xtask ui-check` passes with the steps of the specs before this one. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/ui.md`, RULE-002:** the row 'Seek 10 s / 60 s (playback), showing the OSD' becomes two
  rows: 'Seek 10 s (playback), with a pill; Left turns subtitles on for the replay | Left, Right |
  Same arrows' and 'Next / previous chapter, or 60 s without chapters (playback), with a pill |
  Up, Down | Same arrows'.
- **`rules/ui.md`, Core Principles 3:** 'A or a seek shows the bottom panel for 5 s' becomes 'A
  shows the bottom panel for 5 s; a seek shows only a small pill at the top'.
- **`README.md`, Controls:** the row 'Seek 10 s / 60 s, showing the controls' becomes two rows in
  the README's own columns and wording: 'Seek 10 s, with a pill; Left turns subtitles on for the
  replay | Left, right | | Left, right' and 'Next or previous chapter, or 60 s without chapters,
  with a pill | Up, down | | Up, down' (`rules/ui.md`, 'Changing a mapping in RULE-002 changes the
  README too').
- **`README.md`, What it does:** after 'Picks the right tracks.', add a line: '**Shows what you
  missed.** Left goes back 10 s and, when no subtitles show, turns English subtitles on until
  you are back where you were. Up and Down move by chapter.'
- **`rules/diagnostics.md`:** a new RULE-012: 'Each start and end of a replay records one
  `replay` line (`action`, `reason`, `sub`, `mark`, `position`), and each chapter move one
  `chapter` line (`direction`, `moved`, `index`, `title`, `from`, `to`), with every key present on
  every line of its kind (`specs/027-chapter-seeks.md`, FR-17 to FR-19).'
- **`rules/ui-testing.md`, RULE-008:** a step whose keys hold `Left`, `Right`, `Up` or `Down`
  while the session report holds more `tracks` lines than `stop` lines first waits `PILL_WAIT`
  (3 s) instead of `BUFFER_EXPIRY_TIME`.
- **`rules/platform.md`, RULE-007:** after 'leave track selection to mpv, which honours the
  file's default flags' add '; only a replay changes it during playback: Left sets the replay's
  subtitle track, and its end sets back the track that showed before
  (`specs/027-chapter-seeks.md`, FR-10 to FR-12, FR-23)'.

For the owner, outside the change: a mockup of the seek pill in `docs/design/`. Until then, this
spec and the volume pill's look win.

## Acceptance criteria

**Automated** (the full verification command)

- UT-43 to UT-45 pass. `cargo xtask ui-diff` draws each state above at every profile, and its
  images are opened and recorded as `rules/ui-testing.md`, RULE-003 and RULE-005 require.
  `cargo xtask ui-evidence` gives the screenshots of the existing steps at every profile, opened
  and recorded as RULE-002 and RULE-003 require; no step shows the seek pill.
- Through `App::handle` and `App::tick`, with positions and tracks driven by the test:
  - Left and Right seek 10 s and show the seek pill with the step and position, and no OSD. With
    the playing OSD up, they keep it, and its timeout starts again.
  - With chapters at 0, 90, 674 and 1265 s: Up from 30 s goes to 90; Up from 89.5 goes to 674;
    Down from 700 goes to 674; Down from 676 goes to 90; Down from 1 goes to 0; Up from 1300 does
    not seek and names the last chapter. The pill names each landing chapter, and an empty or
    `01` title reads `Chapter <n>`.
  - With one chapter or none, Up and Down seek 60 s, and the pill reads the step and position.
  - With English audio, no subtitles and an English full track: Left at 300 s turns that track on,
    and it turns off at 300 s; a second Left at 295 keeps the mark at 300; a Right to 305 ends
    it; Up or Down ends it; stopping ends it. With a forced track showing, the forced track comes
    back. With full subtitles showing, or only forced English tracks, Left starts no replay.
  - The replay's track follows 002 FR-5's External then Plain among the full English tracks.
  - The `▲ ▼` hint reads `Chapter` with chapters and `60 s` without, in one slot width.
  - The `replay` and `chapter` lines hold every key of FR-17 and FR-18.
  - A volume press replaces the seek pill, and a seek replaces the volume pill.
- During playback, a key event that repeats a held arrow key maps to no action, and a held D-pad
  gives one action; both are tested at the input layer, as 012 tests that Start maps to no
  action.
- With the UI as the running app draws it: the subtitle chip and the Subtitles row show the
  replay's track from the frame after Left, and drop it on the frame after the replay ends, also
  when it ends at its mark while paused; a chapter list that arrives while the paused OSD shows
  draws `▲ ▼ Chapter` with no press; a tap on the seek pill toggles the info panel as a tap on
  the video does (FR-15); a wake press shows no pill (FR-5).

**On a device** (verified by the owner)

- On the Legion Go 2, during an episode with subtitles showing, Left and Right never move the
  subtitles, and the pill shows where you landed.
- An English film with no subtitles: Left turns English subtitles on, and they go when playback
  is back where Left was pressed. Several Lefts keep them on to the first point.
- An episode with named chapters: Up skips to the next chapter and names it; Down restarts the
  chapter, or goes to the previous one when pressed right after a chapter starts.
- The subtitle that the replay lands on shows at once, not only from the next cue.
- NFR-1 and NFR-2 hold in the playback lines.

## Decisions

- **No panel on a seek.** The panel lifted the subtitles above it on every seek, and dropped them
  5 s later, so a seek back to reread a line moved that line. The panel is still one A away
  (owner, 25 Dec 2026).
- **A pill for feedback.** Without any feedback, a press that lands at the start or end, or a
  slow seek, looks like nothing happened. The volume pill already has a place at the top that
  neither covers the subtitles nor counts as an OSD, so the seek pill reuses it (owner, 25 Dec
  2026).
- **The lift stays.** Moving the subtitles to the top of the picture while the panel shows was
  weighed and turned down. The eyes would cross the whole screen and back, the subtitles would
  meet the Back button, the info panel and signs the file places at the top, and the jar the
  owner felt came from seeks showing the panel, which this spec ends. YouTube likewise lifts
  captions just above its controls (owner, 25 Dec 2026).
- **Subtitles for the replay.** Someone who goes back 10 s most likely missed what was said. Apple
  TV's Siri "What did she say?" goes back 15 s with captions on for the replay, and Roku can show
  captions on replay alone. Shuriken has no voice, so Left does it (owner, 25 Dec 2026).
- **Whenever no full subtitles show.** The owner's case was an English film, but a dub watched
  without subtitles, or an untagged audio track, has the same need. A file already showing full
  subtitles, in any language, needs nothing more (owner, 25 Dec 2026).
- **002's ranking for the track.** External, then plain over SDH and CC, as the Japanese rule
  chooses, so the replay reads as the subtitles Shuriken picks elsewhere. SDH's sound cues could
  say why a line was missed, but they make every line busier (owner, 25 Dec 2026).
- **Full dialogue required.** A forced or signs track would show little or nothing of what was
  said, so a file with only those has no replay. Assumption: such files are rare enough that Left
  seeking without subtitles there surprises nobody (plan, 25 Dec 2026).
- **One mark for the replay.** More Lefts mean the line was missed again, or started earlier; the
  replay should still run to where the viewer was, not just to the last press (owner, 25 Dec
  2026).
- **Left only.** Down is a move by chapter, or a 60 s jump, to get somewhere, not to reread a line
  (owner, 25 Dec 2026).
- **Chapters on Up and Down.** On a series with named chapters, a chapter is where you want to
  land; 60 s lands in the middle of a scene. Without chapters, 60 s keeps the buttons useful
  (owner, 25 Dec 2026). A file whose chapters leave a stretch of more than 15 minutes, such as
  019's sparse `Intro` and `Credits` lists, keeps the 60 s step: there a chapter is not a place
  to land.
- **3 s to restart.** Down restarts the chapter, as music players restart a song, and goes to the
  previous one when pressed again at once. mpv's own threshold is 5 s; 3 s leaves less of a
  chapter where Down does something other than restart it (owner, 25 Dec 2026).
- **1 s for the next chapter.** A seek can land a moment before the start it asked for; Up then
  must not land on the same chapter again (plan, 25 Dec 2026).
- **Up stops at the last chapter.** Ending the file is what `Next Episode` and `Skip Credits` are
  for, behind a deliberate press (owner, 25 Dec 2026).
- **`Chapter <n>` for numbers.** Many files name chapters by number or by their start time; the
  index reads better than `00:05:00.000` (owner, 25 Dec 2026).
- **One step a press.** Held seeks run away, and a held Left would push the replay's start
  further back than anyone meant. Taps still go as fast as one likes (owner, 25 Dec 2026).
- **The hint says what the button does.** `▲ ▼ Chapter` in a file with chapters, `▲ ▼ 60 s`
  without, in one slot sized for the wider label, so nothing moves when the chapter list is read
  (owner, 25 Dec 2026).
- **A replay waits for its seek.** mpv goes on reporting positions at or past the mark until the
  Left's seek lands, so the replay watches for the mark only from the first position before it.
  A seek that never gets before the mark, such as a Left at 0:00, counts as landed 2 s after the
  Left. Assumption: a seek lands within 2 s (plan, 27 Dec 2026).
- **A seek past the mark ends the replay at the press.** Where Right and a skip hint land is known
  when they are pressed: 10 s on from the position, or from where the seeks still under way will
  land, and the end of the hint's segment. A press that lands at or past the mark ends the replay
  at once, with `reason=seek`; playing up to the mark gives `reason=mark`. Assumption: the moment
  between the press and the landing does not matter (plan, 27 Dec 2026).
- **`chapter` for every Up and Down.** Up and Down end a replay whenever they act: also when Up
  does not seek, and in a file without chapters, where they seek 60 s. The `off` line then reads
  `reason=chapter`, so each reason names one control (plan, 27 Dec 2026).
- **The track before the seek.** The replay's track is chosen before the seek is asked for, so the
  seek itself brings the cue at the place it lands. Assumption: a seek reads the subtitles around
  its target for the track chosen at that moment (mpv 0.42) (plan, 27 Dec 2026).
- **A stop changes no track.** When playback stops during a replay, the `off` line's `sub` is the
  track that showed before the replay, and mpv is told nothing: the next file chooses its tracks
  afresh (002) (plan, 27 Dec 2026).
- **No replay before the tracks are known.** FR-10 is judged from the file's tracks, which arrive
  a moment after the file loads (002, Decisions). A Left before that seeks with no replay, as a
  Left before a position does (plan, 27 Dec 2026).
- **Chapters need the file's length.** The last chapter runs to the end of the file (019, Terms),
  so until mpv reports the duration the file has no chapters. Without a position, Up and Down
  seek 60 s too: FR-6 and FR-7 count from the position. Such a press shows the step in its pill
  and records no `chapter` line, as in a file without chapters (plan, 27 Dec 2026).
- **The stretch before the first chapter counts.** A first chapter that starts more than 15
  minutes in leaves a stretch as long as a chapter of that length, so the file has no chapters,
  as 'Chapters on Up and Down' intends (plan, 27 Dec 2026).
- **A title without a letter.** A title that holds no letter of any script reads `Chapter <n>`:
  digits, spaces and punctuation, and a lone symbol such as `♪` (plan, 27 Dec 2026).
- **No chapter, no name.** At 0:00 before the first chapter the `chapter` line reads
  `index=none title=none`, the `none` without quotes, and the pill reads the position in 006
  FR-7's format, `0:00:00` in a file of an hour or more. A chapter's name is in double quotes
  also when it holds no space, so a chapter called `none` reads `title="none"`. When Up does not
  seek, `to` equals `from` (plan, 27 Dec 2026).
- **A steady pill.** While the pill shows a position, it is as wide as the widest position of
  that form, so a changing digit does not move its edges (`rules/design.md`, RULE-103)
  (plan, 27 Dec 2026).

## Addendum: after the first build

Added on 27 Dec 2026, after the review of the first build. It settles the questions the first
build left open, makes every seek but Left end a replay at once, and adds a demo film to try the
replay on. It is not yet built. Where it disagrees with a section above, this addendum holds.

### What changes

- **A Left during a seek marks where that seek lands.** A Left that starts a replay right after
  Down, Up, Right or a skip hint, before mpv reports where that seek landed, took its mark at
  the position before that seek. Down from 11:40 to a chapter at 1:30, then Left at once, kept
  the subtitles on until 11:40. The mark is now where the seek under way lands (FR-20).
- **The seek pill keeps one width for a file.** A seek across 10:00 changed the pill's width
  while it showed. The pill now keeps room for the widest position of the file's
  time format (FR-21).
- **A double quote in a report value is written as `'`.** A chapter title such as `Say "hi"`
  ended its quoted value early, and the report's reader split the line wrongly (FR-22).
- **Any seek but Left ends the replay at once.** Left is the only control that turns subtitles
  on, and the only one that keeps them on. A Right, Up, Down or skip hint during a replay turns
  them off before it seeks, wherever it lands; before, a Right or skip hint that landed short of
  the mark kept them on (FR-23).
- **A demo film to try the replay on.** Every file of the demo library has Japanese audio with
  English subtitles showing, so Left never starts a replay there. The demo library gains an
  English film whose subtitles do not show at first (FR-24).

This addendum amends FR-10 and FR-12, and replaces the decisions 'A steady pill' and 'A seek
past the mark ends the replay at the press'. It replaces the Errors and edge cases rows 'Left,
then Right that lands short of the mark' and '`Skip Intro` pressed during a replay'. It amends
001 FR-19 and 016 FR-1, FR-4, FR-5, FR-6 (the film has the size its encoding gives it) and FR-7 (a run keeps the film when it is at its path, whatever its size, and makes it only when it is missing), as the Summary lists.

### Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-20 | Mark of a seek under way | Amends FR-10: when Left starts a replay while a seek Shuriken asked for is under way, by Left, Right, Up, Down or a skip hint, the mark is where that seek lands, not the position mpv last reported. With several seeks under way, it is where the last one lands. A seek is under way from its press until mpv reports a position nearer to where the seek lands than to the position it was asked from, or until 2 s after its press, whichever comes first. This holds for every seek, forward or back. The Left seeks 10 s back from the mark. |
| FR-21 | Pill width | Replaces the decision 'A steady pill': while the seek pill shows a step and a position, it is as wide as that step with the widest position of the file's time format (006 FR-7): two digits of minutes in `m:ss`, and one digit of hours in `h:mm:ss`. So the pill keeps its width while it shows, across 10:00. A chapter name keeps the width of its text, as before. |
| FR-22 | Quotes in the report | Amends 001 FR-19: a double quote inside a value of any report line is written as `'`, whether or not the value is quoted. A chapter titled `Say "hi"` reads `title="Say 'hi'"`. |
| FR-23 | Every seek but Left ends it | Amends FR-12: a replay ends at once when Right, Up, Down or a skip hint acts during it, wherever its seek lands, also short of the mark and also when Up does not seek. The track that showed before the replay comes back before the seek is asked for, so the new position never shows the replay's subtitles. The `off` line reads `reason=chapter` for Up and Down, and `reason=seek` for Right and a skip hint. Left is the only control that starts a replay (FR-10) and the only seek that keeps one: a further Left keeps the replay and its first mark, so several Lefts keep the subtitles on until playback is back where the first Left was pressed. A replay also ends at its mark and when playback stops, as FR-12 says. |
| FR-24 | Demo film | Amends 016 FR-1, FR-4, FR-5, FR-6 (the film has the size its encoding gives it) and FR-7 (a run keeps the film when it is at its path, whatever its size, and makes it only when it is missing): `cargo xtask demo-library` also builds `Films/Arrival (2016).mkv` in the demo library, a film of 5 minutes (016 FR-6) and of the size its encoding gives it. It is in the demo library only, not in the test library's list, so no UI test shows it. It has the picture of 016 FR-3 and the sound of 016 FR-4, but its audio track is tagged English. Its one subtitle track is tagged English and titled `Full Subtitles`, as 016 FR-5 says, but is not the default, so it does not show when the film starts (002). It holds one cue every 3 s, each for 3 s, reading the film's name without its extension, a middle dot and the cue's start in 006 FR-7's format: `Arrival (2016) · 1:42`. |

### Errors and edge cases

| Case | Behaviour |
| --- | --- |
| Down from 11:40 to a chapter at 1:30, then Left before mpv reports 1:30 | The mark is 1:30 and Left seeks to 1:20. The replay ends at 1:30 (FR-20). |
| Right from 5:00, then Left before mpv reports 5:10 | The mark is 5:10 and Left seeks to 5:00 (FR-20). |
| A seek that never reports a landing, such as Left at 0:00 | It counts as landed 2 s after its press, as 'A replay waits for its seek' says. A Left after that marks the position mpv reports. |
| Left from 10:05 to 9:55, the pill showing | The pill keeps its width (FR-21). |
| A file under an hour, position 0:05 | The pill keeps room for two digits of minutes (FR-21). |
| Duration unknown, a seek across 1:00:00 | The position's format changes from `m:ss` to `h:mm:ss` (006 FR-7), so the pill widens once. |
| A file over ten hours | The pill widens for the extra hour digit. No such file is expected. |
| A shelf name or track title holding `"` | Written with `'` in its report line, as a chapter title is (FR-22). |
| Left at 5:00, then Right | The subtitles go off at once, and Right seeks to 5:00 without them (FR-23). |
| Left at 5:00, then Down or Up | The subtitles go off at once, before the chapter move or the 60 s seek (FR-23). |
| `Skip Intro` pressed during a replay | The subtitles go off at once, wherever the skip lands (FR-23). |
| Left, Left from 5:00 | Subtitles show from 4:40 and go off at 5:00, the first mark (FR-23). |
| Left, Right, then Left from 5:00 | Right ends the first replay. The second Left starts a new one, its mark where Right landed (FR-20, FR-23). |
| Up from 0:30 to a chapter at 1:30, mpv reports 1:30, then Left at 1:31.4 | The Up has landed: the mark is 1:31.4 (FR-20). |
| Down, then Down again before mpv reports the first landing, at 11:40 in a chapter that starts at 11:14 | The first restarts that chapter; the second goes to the chapter before (FR-7). |
| Down to a chapter at 1:30, then Left at once, and mpv reports 1:30 before it reports 1:20 | The 1:30 is where the Down lands. The Left is still under way, so the replay goes on, and ends when playback is back at 1:30 (FR-20). |
| Right from 5:00, then Left at once, and mpv reports 5:10 before it reports 5:00 | The 5:10 is where the Right lands. The Left is still under way, so the replay goes on to its mark at 5:10 (FR-20). |
| `Next Episode`, or the hint that leaves playback, pressed during a replay | The file stops, so the `off` line reads `reason=stop` and mpv is told nothing (FR-12). |
| Left in the demo film at 1:45 | The film's English subtitles show from 1:35, cue `Arrival (2016) · 1:33` first, and go off at 1:45 (FR-24). |

### Changes to other documents

Made in the same change as the implementation:

- **`rules/architecture.md`, RULE-001:** the line '`segments`: finding a file's recap, intro and
  credits from its chapters' becomes '`segments`: a file's chapters, the chapters Up and Down move
  between, and the recap, intro and credits found from them'.
- **`rules/diagnostics.md`, RULE-002:** add the sentence 'A value that holds a space is written in
  double quotes, and a double quote inside a value is written as `'`
  (`specs/027-chapter-seeks.md`, FR-22).'
- **`AGENTS.md`, the paragraph on `cargo xtask demo-library`:** after the three full-length
  episodes, add 'and a film in English whose English subtitles do not show at first, for trying
  the replay subtitles of Left by hand (`specs/027-chapter-seeks.md`)'.

### UI tests

No state is added. The states `seek-pill`, `seek-pill-replay`, `seek-pill-paused` and
`seek-pill-scope` show a position in `m:ss`, so their pills may widen to the room of FR-21. Their
pixel hashes change with it, and no other state's. Run `cargo xtask ui-diff` before updating them.

### Acceptance criteria

**Automated** (the verification command of AGENTS.md)

- Through `App::handle` and `App::tick`, with positions driven by the test: Down from 700 s to a
  chapter at 90 s, then Left with no new position, starts a replay with its mark at 90 and seeks
  to 80. Right from 300, then Left with no new position, marks 310. Left at 0 with no new
  position for 2 s, then Left, marks the reported position (FR-20).
- The seek pill is equally wide at 9:55 and 10:05, at 0:05 and 59:59 in a file under an hour, and
  at 0:59:55 and 1:00:05 in a file of an hour or more (FR-21).
- A `chapter` line for a chapter titled `Say "hi"` reads `title="Say 'hi'"`, and a value without a
  space holding `"` is written with `'` (FR-22). The report's reader in xtask reads each field of
  such a line whole.
- The four seek pill states pass UT-43 at every profile, and `cargo xtask ui-diff` shows each
  changed render differs only in the pill's width.
- With a replay on from a Left at 300: a Right, an Up that seeks, an Up that does not seek, a
  Down and a skip hint press each give the commands that bring back the track before the replay
  ahead of the seek, and an `off` line with FR-23's reason. A Right that lands at 300 and one
  that lands at 310 end it alike. Two Lefts from 300 keep the subtitles on until 300 (FR-23).
- Tests of `demo-library`, with a stand-in `ffmpeg` and a temporary folder as in 016, check that
  the demo film is built at its path with English audio, an English `Full Subtitles` track that is
  not the default, and a cue every 3 s naming its start, and that a second run does not build it
  again (FR-24).

**On a device** (verified by the owner)

- In the demo film, with `cargo xtask demo`: Left turns the English subtitles on from 10 s back,
  showing the cue at the landing at once, and they go off where Left was pressed. Right, Up or
  Down during the replay turns them off at once.

### Decisions

- **Left alone turns subtitles on, and Left alone keeps them.** The replay answers one
  question, 'what was said just now?'. Any other seek says the viewer has moved on, so the
  subtitles go at once, not when playback reaches the mark (owner, 27 Dec 2026).
- **Several Lefts run to the first mark.** As Apple TV's 'What did she say?' and tvOS's
  subtitles on skipping back do, the subtitles last until playback is past where the viewer
  was. A second Left means the line began earlier, not that the viewer wants less of it (owner,
  27 Dec 2026).
- **A demo film for the replay.** The owner tries the replay by hand in `cargo xtask demo`. A
  cue every 3 s that names its time shows where the replay starts and ends at a glance. It stays
  out of the test library, so no UI state or pixel hash changes (owner, 27 Dec 2026).
- **The mark is where the viewer was going.** A Left right after a seek means the viewer missed
  what was said where that seek landed, not where they were before it. Taking the old position
  left the subtitles on for up to the length of a chapter (owner, 27 Dec 2026).
- **One width for a file.** A pill whose edges move once while it shows reads as a glitch. The
  extra room for short positions is at most a digit (owner, 27 Dec 2026).
- **`'` for `"`.** The report is read by people and by xtask. Escaping would make every reader
  handle it; a `'` loses nothing a reader needs (owner, 27 Dec 2026).
- **`segments` holds the chapters.** Skip hints and chapter moves both start from a file's
  chapter list, which `segments` reads, so the moves stay there and the rule's line grows to
  name them (owner, 27 Dec 2026).
- **The two mixed commits stay.** The first build's commits that move code out of a file over
  the size limit and add behaviour at once are left as they are: the code is the same either way
  (owner, 27 Dec 2026).
- **Seeks land in the order asked.** mpv carries out the seeks it is asked for one after another.
  So a seek counts as under way while a seek asked before it is under way, whatever position mpv
  reports. The position a seek was asked from (FR-20) is where the seek before it lands, while
  that seek is under way, and the position mpv last reported otherwise. One reported position can
  land several seeks, the earliest first. Without this, the 1:30 that mpv reports after Down, then
  Left, would count as the Left's landing and end the replay at once; and after Right, then Left,
  from 5:00, the 5:00 that mpv still reports would count as the Left's landing, and the 5:10 that
  follows would end the replay. Assumption: mpv never reports where a later seek lands before it
  reports where an earlier one lands, unless it carries both out as one seek (plan, 27 Dec 2026).
- **The pill reads the landing while a seek is under way.** FR-13's 'until mpv reports it' ends
  when FR-20's 'under way' ends. A seek back past 0:00 lands at 0:00 (plan, 27 Dec 2026).
- **`position` is what mpv last reported.** This holds for every `replay` line, also for the `on`
  line of a replay whose mark is where a seek under way lands: its `mark` and `position` then
  differ (plan, 27 Dec 2026).
- **A hint that stops the file is a stop.** FR-23's `reason=seek` is for the hints that seek:
  recap, intro and credits. `Next Episode` and the hint that leaves playback stop the file, for
  which FR-12 already ends the replay with `reason=stop` (plan, 27 Dec 2026).
