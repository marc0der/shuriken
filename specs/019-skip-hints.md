---
id: "019"
title: "Skip Hints"
status: implemented
created: 2026-12-21
amends: ["005", "006", "007", "012", "018"]
---

# 019: Skip Hints

Dec 21, 2026 · @Marco Vermeulen

## Summary

Playback offers to skip the parts of an episode you have seen before, as Apple TV and Netflix
do. When an intro plays, a white `Skip Intro` pill shows in the bottom right corner, and A skips
to the end of the intro. A recap gets `Skip Recap`. When the credits start, the pill reads
`Next Episode`, and A marks the episode watched and plays the next one. Nothing plays by itself:
ignore the pill and the episode plays out and returns to the browse screen as before. B puts the
pill away.

Shuriken finds these parts from the file's chapter names: `Opening`, `OP`, `Previously On`,
`Ending`, `End Credits` and their kin, in the vocabulary that Jellyfin's Intro Skipper plugin
has refined over many releases. It never guesses from unnamed or numbered chapters. An episode
with no credits chapter still gets `Next Episode`, from the watched point of 007 onwards. A
series' last episode, and a film with a credits chapter, gets `Skip Credits`, which ends
playback.

It needs `specs/007-watch-progress.md`, `specs/012-natural-controls.md` and
`specs/018-steady-hints.md` implemented first. The look follows `rules/design.md` and the tokens
in `ui/theme.slint`.

This spec overrides:

- `specs/005-browse-screen.md`: it amends its Fit rules, 'The focused item is never cut', for the
  skip hint alone: the window may cut the hint's focus shadow (UI tests, Fit rules).
- `specs/006-playback-overlays.md`: it amends FR-14: subtitles are also lifted above the skip
  hint, and stay lifted while it shows after the bottom panel hides (FR-19), and FR-3: a tap on
  the hint never reaches the video, and a tap on the video within 300 ms of a press on the hint
  is ignored (FR-12, Errors and edge cases).
- `specs/007-watch-progress.md`: it replaces the out-of-scope items "Anything new on the playback
  screen: no 'resumed at' notice, no up-next card, no auto-play of the next episode", for the
  skip hint alone (a resume notice, an up-next card and auto-play stay out of scope), and
  "Detecting intros and outros from chapters or content", for chapters (FR-1 to FR-8). It amends
  its decision "Percent thresholds, not chapters": the thresholds of FR-3 stand, and chapters now
  place the hints. It amends FR-3: pressing `Next Episode`, or the `Skip Credits` of the end,
  counts as the file playing to its end (FR-15, FR-16).
- `specs/012-natural-controls.md`: it amends FR-1 and FR-2 (A while a hint shows presses it,
  FR-12), FR-5 (the A hint's label while a hint shows, FR-17) and FR-7 (B dismisses a hint
  first, FR-13), and the A, Enter, Space and B, Esc, Backspace rows of its Controls by screen
  table (Controls by screen below), and its decision 'B peels one layer': B first dismisses a
  showing hint (FR-13).
- `specs/018-steady-hints.md`: it amends Terms, 'Widest label of a slot': in the bottom panel
  rows, A's widest label is the widest of Resume, Pause and the four hint labels (FR-17).

## Scope

**In scope**

- Reading a file's chapters, and finding its recap, intro and credits from their names.
- The `Next Episode` point of an episode with no credits chapter.
- The skip hint: its look, its place, when it shows, and what A, B and a tap on it do.
- Playing the next episode from the hint, and marking the current one watched.
- The A hint of the bottom panel while a skip hint shows.
- The session report's lines for segments and hints.

**Out of scope**

- Auto-play: a countdown, or the next episode starting by itself.
- An up-next card with the next episode's name or picture, and any change to the browse screen.
- Finding intros or credits from the picture or the sound, such as matching the audio of a
  season's episodes (a later spec).
- Guessing from chapters that have no name, or a generic one such as `Chapter 01` or `Scene 4`.
- Skipping previews, commercials or logos on their own. A preview is only skipped as part of
  the end (FR-5).
- Skipping by itself, without a press.
- Settings: the vocabulary and the times are fixed.
- Writing chapters into files.
- Chapter marks on the scrubber (006, out of scope).

## Terms

- **Chapter:** a part of a file as mpv reports it: a title, possibly empty, and a start time.
  Chapters are taken in order of their start. Each runs from its start to the next chapter's
  start, and the last to the end of the file. A chapter that lasts under 1 s is left out before
  kinds and runs are worked out.
- **Kind:** what a chapter's title says it is, by the vocabulary of FR-1: recap, intro, credits,
  preview, or none.
- **Run:** one chapter, or adjacent chapters of the same kind taken together (FR-2).
- **Segment:** a part of the file that gets a hint: the recap, the intro, an inner credits run,
  and the end (FR-3 to FR-6). Each has a start and an end.
- **End:** the segment from which `Next Episode` or `Skip Credits` shows until the file's end
  (FR-5, FR-6).
- **Hint:** the pill that offers to skip a segment (FR-9).
- **Next episode:** the episode after the playing one in series order (007 FR-9), across seasons.
  The last episode of a series, and any film in Movies (007 FR-14), has none.
- **Watched point:** as 007 defines it: 90 % of the duration, or 5 minutes before the end when
  that is later.

## Functional requirements

### Segments

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Vocabulary | A chapter's kind comes from its title alone, ignoring case, by the default patterns of Jellyfin's Intro Skipper plugin 12.0.8 for its chapter analyzer (Decisions, 'Intro Skipper's vocabulary'). **Intro:** Intro or Introduction; or a title starting with OP (OP, OP2), Opening, Abertura, オープニング, or (Main) Title(s), optionally followed by Theme, Song, Music, Credits, Titles, Sequence or Start. `Opening Credits` and `Title Sequence` are intros; `Opening Night` and `Photo Op` are not. **Credits:** a title starting with (The) Credits, ED (ED1, ED2v2), Ending, Outro, Closing, Cast List, Abspann, Encerramento or エンディング, optionally followed by Theme, Song, Music or Start; or End, Ending, Closing, Early or Final Credits or Titles anywhere in it. `Happy Ending`, `Ed Gein` and `Post Credits Scene` are not credits. **Recap:** Recap, Previously (On, In), Previous Episode, Summary, Earlier, Last Time (Week, Episode, Season), Catch Up, or (The) Story or Road So Far, at the start of the title or after a separator. **Preview:** Preview, PV, Sneak Peek, Coming Up, Coming Soon, Next Time, Next On, Next Episode, Extra, Teaser or Trailer as a word. A title that fits more than one kind takes the first of intro, credits, recap and preview. A chapter with an empty title, or any other title, is of no kind. |
| FR-2 | Runs | Adjacent chapters of the same kind form one run, from the first one's start to the last one's end: `Opening Credits` followed by `Title Sequence` is one intro. A chapter of no kind ends a run. |
| FR-3 | Recap, intro | The recap is the first recap run, and the intro the first intro run, that lasts at least 20 s and at most 120 s. A file has at most one of each. |
| FR-4 | Inner credits | A credits run that lasts at least 20 s and at most 450 s, or 900 s in Movies, and that is followed by a chapter of no kind or by an intro or recap, is an inner credits segment. A file may have several. |
| FR-5 | End, chapters | The end run is the file's last chapters, taken back from the last one for as long as each is a credits or a preview chapter. When it holds at least one credits chapter, or is a single preview run, and lasts at least 20 s and at most 450 s, or 900 s in Movies, the end starts where the end run starts. A preview between credits chapters is part of the end run. Credits followed by a chapter of no kind are not: the chapter after them plays, and they are an inner credits segment when FR-4 allows. |
| FR-6 | End, fallback | An episode outside Movies that has a next episode and no end by FR-5 has its end at the watched point, once its duration is known, or, when that is later, at the start of the last chapter of no kind that comes after a credits chapter, whatever the length of those credits and whether a preview lies between them, so a scene after the credits is never skipped. A film in Movies with no end by FR-5 has none. An episode with no known duration has none. |
| FR-7 | When | The segments are worked out once per file, once its chapter list has been read after `file-loaded` and its duration is known, and never change while it plays. A file with no chapters has only the end of FR-6. |
| FR-8 | Order | When two segments overlap, the later-starting one ends the earlier one, so at most one hint applies at any position. |

#### The patterns of FR-1

FR-1's vocabulary is these four patterns: the plugin's defaults at the commit that Decisions,
'Intro Skipper's vocabulary', names, copied unchanged. A title is of a kind when the kind's
pattern matches anywhere in it, ignoring case. `\uXXXX` stands for the character with that code:
`\u266A` is ♪, `\u2013` and `\u2014` are the en and the em dash, `\u2026` is the ellipsis,
`\u30AA\u30FC\u30D7\u30CB\u30F3\u30B0` is オープニング and `\u30A8\u30F3\u30C7\u30A3\u30F3\u30B0` is
エンディング.

Intro:

```text
(^[\s0-9.\u266A-]*|/\s*)((Intro|Introduction)(\s+Start)?:?$|(OP[0-9]*|Opening|Abertura|\u30AA\u30FC\u30D7\u30CB\u30F3\u30B0|(Main\s+)?Titles?)(\s+(Theme|Song|Music|Credits|Titles?|Sequences?|Start))?(?![\s:]+End)\s*($|[-\u2013\u2014/:(]))
```

Credits:

```text
(^[0-9.\s\u266A]*|[+,;:]\s*)((The\s+)?Credits?|(Mixed\s+)?(ED[0-9]*(v[0-9]+)?|Ending)|Outro|Closing|Cast\s+List|Abspann|Encerramento|\u30A8\u30F3\u30C7\u30A3\u30F3\u30B0)(\s+(Theme|Song|Music|Start))?(?![\s:]+End)\s*($|:|[-\u2013\u2014]\s)|(^|[^a-z])(End|Ending|Closing|Early|Final)\s+(Credits?|Titles?)(?![a-z])(?![\s:]+End)
```

Recap:

```text
(^|[-\u2013\u2014|:.()\[\]])\s*(Recap(?![a-z])(?![\s:]+End)|(Last(\s+(time|week|episode|season))?|Catch[ -]?up),?\s+on(?![a-z])|(Summary|Previously|Previous\s+episode|Earlier|Last\s+(time|week|episode|season)|Catch[ -]?up|(The\s+)?(Story|Road)\s+so\s+far)(?![\s:]+End)\s*($|[-\u2013\u2014|:.()\[\]\u2026]))|(^|\s)Previously,?\s+(on|in)(?![a-z])
```

Preview:

```text
(^|\s)(Preview|PV|Sneak\s?Peek|Coming\s?(Up|Soon)|Next\s+(time|on|episode)|Extra|Teaser|Trailer)(?![\s:]+End)(\s|:|$)
```

#### Titles that pin the patterns

The tests of FR-1 give each of these titles its kind: the titles of FR-1, of the plugin's
documentation and tests, and of the chapter survey (Decisions).

| Kind | Titles |
| --- | --- |
| Intro | `Opening`, `OPENING`, `OP`, `OP2`, `♪ OP`, `Intro`, `Intro:`, `01 Intro`, `Introduction`, `Opening Theme`, `Opening Credits`, `Opening - Koi Kaze`, `Main Titles`, `Logos/Main Title`, `Title Sequence`, `Abertura`, `オープニング` |
| Credits | `Credits`, `The Credits`, `ED`, `ED1`, `ED2v2`, `ED - Song`, `Ending`, `Ending Theme`, `Outro`, `Closing`, `Closing Credits`, `Cast List`, `Abspann`, `Encerramento`, `エンディング`, `End Credits`, `END CREDITS`, `End Titles`, `Final Credits`, `Epilogue/End Credits`, `Main Episode; Credits` |
| Recap | `Recap`, `(Recap)`, `Show - Recap`, `Show – Recap`, `Chapter 01: Recap`, `Previously`, `Previously...`, `Previously On`, `Previously on Lost`, `Previous Episode`, `Summary`, `Earlier`, `Last Time`, `Last time…`, `Last season on Lost`, `Catch Up`, `The Story So Far`, `The Road So Far` |
| Preview | `Preview`, `PV`, `Sneak Peek`, `Coming Up`, `Coming Soon`, `Next Time`, `Next On`, `Next Episode`, `Extra`, `Teaser`, `Trailer` |
| None | the empty title, `Prologue`, `Avant`, `Part A`, `Part B`, `Main Theme`, `Chapter 01`, `Scene 4`, `Opening Night`, `Grand Opening`, `Photo Op`, `Tokyo OP`, `Introduction to Tosca`, `Happy Ending`, `Alternate Ending`, `Ed Gein`, `Meet Ed`, `Credit Card`, `ED-209`, `Post Credits Scene`, `The Last Supper`, `Earlier That Day`, `2023 Recap`, `Recapture`, `Previously Unreleased`, `Intro: End`, `Credits: End`, `Recap End`, `Preview: End` |

### The hint

| ID | Area | Requirement |
| --- | --- | --- |
| FR-9 | Look | A pill `back-height` tall with the on-screen button look and focus look of `rules/design.md`, RULE-003 (the focused quit dialog button of 012 FR-12): `focus-fill`, its label in body and `focus-ink`, `back-padding-x` either side, scaled to `focus-scale` with the focus shadow. It has no controller glyph. Its label is `Skip Recap` for the recap, `Skip Intro` for the intro, `Skip Credits` for an inner credits segment, and at the end `Next Episode` when there is a next episode, or `Skip Credits` when there is none. |
| FR-10 | Place | Its right edge lies on the overlay frame's right edge and its bottom on the frame's bottom edge (006 FR-18 to FR-21), moved clear of the picture's edges as 006 FR-21 moves the bottom panel. While the bottom panel shows, its bottom lies `info-gap` above the panel's top. It moves with the panel and the picture at once, with no animation. It never moves another overlay; the info panel and the volume pill draw over it where they meet. |
| FR-11 | When | While the video plays, the hint shows from its segment's start until 3 s before its end, unless dismissed (FR-13). It appears and goes at once, with no animation, also when a seek lands inside or outside a segment. While paused, no hint shows; on resume, the hint of the segment the position is in shows again, unless dismissed. |
| FR-12 | A | While a hint shows, A, Enter or Space presses it, also while the playing OSD shows, and never shows the OSD or pauses. A tap on the hint presses it, within its touch area (`rules/design.md`, RULE-107); the tap never reaches the video, as a tap on the paused glyph does not (006 FR-3). Pressing is input for 012 FR-3. |
| FR-13 | B | While a hint shows, B, Esc or Backspace dismisses it, also while the playing OSD shows, which then stays. The next B hides the OSD (012 FR-7), and the one after leaves playback. A dismissed hint stays away for its segment until the file closes, also when a seek leaves the segment and comes back. Other segments' hints still show. Dismissing is input for 012 FR-3. |
| FR-14 | Skip | Pressing `Skip Recap`, `Skip Intro` or the `Skip Credits` of an inner credits segment seeks to the segment's end, and the hint goes. When the playing OSD shows, it stays and its timeout starts again. |
| FR-15 | Next | Pressing `Next Episode` marks the playing episode watched as if it had played to its end (007 FR-3): its saved position is cleared and it becomes last played. Then the next episode plays, as if chosen in the grid: from its saved position by 007 FR-8, with its tracks chosen by 002, and the info panel and the OSD hidden. Back from it returns to the browse screen as 005 FR-10 and 007 FR-15 say for that episode. |
| FR-16 | Leave | Pressing the `Skip Credits` of the end does what the end of the file does: the episode or film is marked watched, and the browse screen returns with the focus of 007 FR-14 and FR-15. |
| FR-17 | A hint | Amends 012 FR-5: while a skip hint shows and the playing OSD shows, the bottom panel's A hint reads the skip hint's label, such as `A Skip Intro`, in place of `A Pause`. Amends 018, Terms: the A slot's widest label is the widest of Resume, Pause, Skip Recap, Skip Intro, Skip Credits and Next Episode, so no glyph or label of the bottom panel's hints moves when it changes (018 FR-2). |
| FR-18 | End of file | With or without a hint, an episode that plays to its end returns to the browse screen as 007 FR-15 says. Nothing plays by itself. |
| FR-19 | Subtitles | While the hint shows, subtitles that mpv places at the bottom of the picture are drawn above the hint's top edge, as 006 FR-14 lifts them above the bottom panel, and return when it goes. While both show, they sit above the higher of the two. |

### Diagnostics

| ID | Area | Requirement |
| --- | --- | --- |
| FR-20 | Segments | When a file's segments are worked out (FR-7), the report records a `segments` line with `chapters=<n>`, `recap=<s>-<e>`, `intro=<s>-<e>` and `credits=<s>-<e>[,<s>-<e>…]` for the inner credits segments, `end=<s>`, each `none` when absent, and `end_source=chapters` (FR-5), `end_source=watched-point` (FR-6, at the watched point), `end_source=inner-credits` (FR-6, at the end of the last inner credits segment) or `end_source=none`. Times are whole seconds. |
| FR-21 | Hints | Each press and each dismissal records a `hint` line with `kind=recap`, `kind=intro`, `kind=credits`, `kind=next` or `kind=leave`, `action=pressed` or `action=dismissed`, and `position=<s>`. Each time a hint shows or goes, the report records a `hint` line with `action=shown` or `action=hidden`, the segment's start or end, and `position` to a hundredth of a second. Every `hint` line holds the same keys: `kind`, `action`, `start`, `end` and `position`, where `start` and `end` are the segment's and all three times are seconds to a hundredth. A pressed or a dismissed hint records its `pressed` or `dismissed` line and then its `hidden` line (Decisions, 'One format for `hint` lines'). |

### Controls by screen

These rows amend the playback column of 012's table, while a skip hint shows. The others are
unchanged.

| Control | Playback, a hint showing |
| --- | --- |
| A, Enter, Space | Press the hint (FR-12) |
| Tap the hint | Press the hint (FR-12) |
| B, Esc, Backspace | Dismiss the hint; then as 012 FR-7 (FR-13) |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| No chapters, or only unnamed or numbered ones (`Chapter 01`, `Scene 4`) | No recap, intro or inner credits. An episode gets `Next Episode` at the watched point (FR-6); a film gets nothing. |
| A title card shorter than 20 s | No intro (FR-3). |
| A credits chapter shorter than 20 s | No inner credits segment. The end comes from the later chapters, or from the watched point. |
| Two chapters that start at the same time | Each chapter runs to the next one's start (Terms), so the first of them lasts no time and the second runs on. A chapter that overlaps the next one ends where the next one starts. |
| A chapter mark at or just before the file's end | Left out (Terms); the end run is taken from the chapters before it. |
| Credits, a preview, then credits again | One end run: the end starts at the first credits chapter (FR-5). |
| A preview alone at the end | It is the end when it lasts 20 s or more (FR-5); a shorter one leaves the end at the watched point. |
| A scene after the credits, before the file ends (a mid- or post-credits scene) | The credits before it are inner credits when FR-4 allows, and `Skip Credits` lands on the scene. The end comes from the chapters after the scene, or else from the watched point, but never before the scene starts (FR-6). |
| The last chapters have names of no kind (an ending song named after the song) | No end by FR-5: the end is the watched point. |
| The end starts before the watched point | `Next Episode` shows from the end's start, and pressing it marks the episode watched (FR-15). Stopping before the watched point without pressing saves the position, as 007 FR-3 says. |
| Credits shorter than the distance from the watched point to the end, with no credits chapter | `Next Episode` shows before the credits start (FR-6). Pressing it skips the last of the story, so it marks the episode watched as for any end. |
| The recap or intro is inside the first 5 % | Pressing skips it; the position after the skip counts by 007 FR-3 as any other. |
| Resuming inside a segment (007 FR-8) | The hint shows from the first position, as for a seek. |
| A segment entered with less than 3 s of it left | No hint (FR-11). |
| Seeking while paused into a segment | No hint while paused; it shows on resume (FR-11). |
| Two quick taps on the hint | The first presses it. The second lands on the video after the hint has gone, within 300 ms, and is ignored, as after a tap on the paused glyph (006 FR-3). |
| The moments between a press of a skip and mpv landing on the segment's end | No hint: a pressed hint goes at once (FR-14) and stays away until the position has left its segment. |
| A seek back into a segment whose hint was pressed | The hint shows again: only B keeps a hint away (FR-13). |
| The report at a press of `Next Episode` | The pressed episode gets its `progress` line and its `stop` line, and the next one its `tracks`, `segments` and playback lines, as for an episode stopped and another chosen in the grid (`rules/diagnostics.md`, RULE-004, RULE-007 and RULE-008). |
| A press of `Next Episode` while the info panel shows | The next episode starts with the info panel hidden, as any new playback (`rules/ui.md`, RULE-004). |
| The next episode fails to play | As for any episode chosen in the grid (005, Errors and edge cases). The pressed episode stays watched. |
| The last episode of a series, or a film | The end's hint reads `Skip Credits` and leaves playback (FR-16). No wrap to the first episode. |
| A series with one video | It has no next episode: `Skip Credits` only from a credits chapter (FR-5). |
| The duration is unknown | No hint shows until mpv reports it (FR-7). A file whose duration never comes, such as a stream, has no segments. |
| A hint shows while the paused OSD's idle hide would act | Cannot happen: no hint shows while paused (FR-11). |
| A volume press while a hint shows | The volume changes as 012 FR-16 says; the hint stays. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Timing | A hint shows within 250 ms of its segment's start while the video plays, and goes within 250 ms of 3 s before its end. |
| NFR-2 | Render cost | 006 NFR-1 holds with a hint showing, with and without the playing OSD. |
| NFR-3 | Responsiveness | Reading the chapters keeps `ui_ticks/s` at 100 or more (001 NFR-3), and never uses a waiting call on the UI thread (006 FR-8). |
| NFR-4 | UI check | 012 NFR-2 still holds: `cargo xtask ui-check` takes under 75 s on a warm build, and `cargo xtask ui-evidence` finishes all 10 profiles within 6 minutes. |

## UI tests

These tests use the harness, profiles, test library, states and fit rules of 003, 005, 006, 007,
012, 015 and 018, unchanged except where this section adds to them. Layer B adds no step: the
clip has no chapters, and no step reaches its watched point.

### States

Layer A draws these states through the testable core, playing 葬送のフリーレン's first episode:

| State | What it shows |
| --- | --- |
| `skip-intro` | Playing, no OSD, the `Skip Intro` hint in the overlay frame's bottom right corner. |
| `skip-intro-osd` | `skip-intro` with the playing OSD: the hint `info-gap` above the bottom panel, the panel's A hint reading `A Skip Intro`. |
| `next-episode` | Playing, no OSD, the `Next Episode` hint. |
| `next-episode-letterbox` | `next-episode` with a 16:9 picture: the hint inside the picture's bottom right, by 006 FR-18. |
| `next-episode-info` | `next-episode` with the playing OSD and the info panel. |
| `skip-credits-scope` | Playing, no OSD, the `Skip Credits` hint, with a 2.39:1 picture. |

### Fit rules

Added to the earlier ones: **Must fit whole:** each hint's label, and the bottom panel's A hint
with each label of FR-17. **May be cut by the window:** the hint's focus shadow. For the hint,
the clipped check tests its rectangle grown by `Theme.focus-scale` alone, in place of 005's
rule for a focused item (Decisions, 'The window may cut the hint's shadow').

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-26 | A | Each state above, drawn at every profile, passes every layout check with the fit rules and matches its reference image at that profile. |
| UT-27 | A | In every state above, at every profile, the hint sits where FR-10 places it, does not overlap the bottom panel, and passes the touch-target check of 005's override of 003 FR-8. |
| UT-28 | A | In `skip-intro-osd`, `next-episode-info` and `playing-osd`, each glyph and label of the bottom panel's hints starts at the same place, and the row is as wide (018 FR-2, FR-17). |
| UT-29 | A | 005's, 006's, 007's, 012's, 015's and 018's Layer A tests still pass. A reference image changes only where the A slot's new width (FR-17) moves the bottom panel's hints, and each changed image is opened and justified as `rules/ui-testing.md`, RULE-005 requires. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/ui.md`, RULE-002:** a new row: Skip intro, recap or credits; next episode (playback,
  while the hint shows), A, Enter and Space, tap the hint. The Back row becomes 'Back; dismiss
  the hint, then hide the OSD, while playing'.
- **`rules/ui.md`, Core Principles 3:** add 'A skip hint shows during a file's intro, recap and
  credits, and A presses it.'
- **`rules/design.md`, RULE-004:** add 'except the skip hint, which has the focused button look
  of RULE-003, as it holds A'.
- **`rules/diagnostics.md`:** a rule for the `segments` and `hint` lines of FR-20 and FR-21.
- **`rules/architecture.md`:** RULE-001's module list names the module that finds a file's
  segments from its chapters, and RULE-004 and its check take that module in.
- **`README.md`:** a "Skips intros and credits" line under What it does, naming the chapter
  names it reads, and the Controls table as `rules/ui.md`, RULE-002.

For the owner, outside the change: a mockup of the hint, alone and above the bottom panel, in
`docs/design/`. Until then, this spec wins.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-26 to UT-29 pass, and `cargo xtask ui-evidence` gives the screenshots of 005, 006, 007 and
  012 at every profile, opened and recorded as `rules/ui-testing.md`, RULE-002 and RULE-003
  require. No step shows a hint; UT-26 to UT-28 and the device checks cover it.
- FR-1 is tested with every title Intro Skipper's documentation gives as a match or a miss
  (`Opening Credits`, `Opening Night`, `Photo Op`, `Happy Ending`, `Ed Gein`), with each title
  of the chapter survey (Decisions), and with an empty title.
- FR-2 to FR-8 are tested on chapter lists of the common layouts (Decisions, 'The survey behind
  the numbers'): a cold open, an opening, parts, an ending and a preview; a scene list with a
  recap, a short title card and end credits; a sparse list with only an intro and credits;
  adjacent intro chapters; credits, a preview and credits again; credits, a scene, then
  credits; a preview alone at the end; chapters that start at the same time; numbered and
  unnamed chapters; and no chapters. Each gives the segments FR-2 to FR-8 and the Errors and
  edge cases table name.
- The bounds of FR-3 to FR-5 are tested just under, at and over 20 s, 120 s, 450 s and 900 s.
- Through `App::handle`, with positions driven by the test: a hint shows from its segment's start
  and goes 3 s before its end; not while paused, and again on resume; A, Enter, Space and a tap
  press it, with and without the playing OSD, and never pause or show the OSD; B dismisses it,
  then hides the OSD, then leaves; a dismissed hint stays away after a seek out and back, and
  another segment's hint shows; a skip seeks to the segment's end.
- `Next Episode` marks the episode watched and plays the next one, also across a season, from
  its saved position; `Skip Credits` at the end of a series' last episode and of a film returns
  to the browse screen with the focus of 007 FR-14 and FR-15; the end of the file without a
  press does the same as before.
- The bottom panel's A hint reads the skip hint's label while both show (FR-17).
- Through `App::handle` and `App::tick`, with positions driven by the test: the subtitles move
  above the hint when it shows, stay there when the playing OSD hides, sit above the hint while
  both show, and return to their usual place, or to the bottom panel's lift, when the hint goes
  (FR-19).
- The `segments` and `hint` lines of FR-20 and FR-21 are tested, with every key on every line.
- The chapter list is read at `file-loaded`, and a list from an earlier load is dropped.

**On a device** (verified by the owner)

- On the Legion Go 2, an anime episode with a cold open, `Opening` and `Ending` chapters:
  `Skip Intro` shows when the opening starts, after the cold open, and A lands where the
  opening ends. At the ending, `Next Episode` shows, and A plays the next episode.
- An episode with adjacent intro chapters: `Skip Intro` covers both.
- An episode with a scene after its credits: the scene plays, then `Next Episode` shows.
- An episode with no chapters: `Next Episode` shows at the watched point, and no
  `Skip Intro`.
- A film with a credits chapter: `Skip Credits` shows and returns to the browse screen; a film
  without one shows no hint.
- B dismisses, a seek back into the intro keeps it dismissed, and the OSD's A hint reads
  `A Skip Intro` while the OSD and hint show together.
- A subtitle at the bottom of the picture is lifted above the hint while it shows.
- NFR-1 holds in the `hint` lines; NFR-2 and NFR-3 hold in the playback lines.

## Decisions

- **Chapters first, names only.** A chapter named `Opening` says what it is; a chapter named
  `Chapter 01` only says where it is, and a 90 s cold open looks the same as a 90 s opening song.
  A wrong skip throws away story, while a missing hint costs nothing that today does not. 002
  found chapter names unreliable for a different question, whether a file is anime. A library with numbered
  chapters can be fixed once in the files (owner, 21 Dec 2026).
- **Intro Skipper's vocabulary.** A name list built from one library would fit that library. The
  chapter analyzer of Jellyfin's Intro Skipper plugin (`intro-skipper/intro-skipper`, version
  12.0.8, commit `d1fab53`, 17 Dec 2026) has defaults refined over many releases from a large
  user base, in several languages, and documents its edge cases. Run on the owner's library,
  which never shaped them, they agreed with a list made from that library on every title but two,
  `Introduction` and `Main Theme`, and the owner chose the plugin's answer for both: the rules
  follow the general vocabulary, not one library (owner, 21 Dec 2026). Its maxima stand: 120 s for an intro and a recap, 450 s
  for credits, 900 s in a film. Its minimum of 15 s becomes 20 s.
- **20 s at least.** A title card of a few seconds would show a hint that goes as you read it.
  In the survey, 8 in 10 recognised intros lasted 61 to 94 s, and recaps 44 to 106 s; the
  title cards below 20 s lasted 6 to 19 s (owner, 21 Dec 2026).
- **Runs, not single chapters.** Intro Skipper drops a match next to another match as ambiguous.
  Two adjacent intro chapters, such as `Opening Credits` and then `Title Sequence`, are one
  intro to a viewer, so they join.
- **The last credits lead to the next episode.** `Next Episode` shows only from credits that run
  to the file's end, as Intro Skipper scans credits from the end. A scene after the credits is
  never skipped by accident: earlier credits get `Skip Credits`, which lands on the scene, and
  the fallback end waits for it (FR-6) (owner, 21 Dec 2026).
- **A preview is part of the end.** Many episodes close on credits and a preview of the next
  episode, sometimes with the preview between two parts of the credits. A preview shows the
  episode `Next Episode` leads to, so `Next Episode` skips it with the credits. A preview alone
  at the end is the end too (owner, 21 Dec 2026).
- **The watched point when no chapter says.** In the survey, the end of 8 in 10 files with an
  end by FR-5 began 1:40 to 3:10 before the file's end, the shortest 0:22 and the longest 6:00.
  007's watched point lies 2:18 before the end of a 23-minute episode and 5:00 before the end of
  an hour, so the one rule follows the episode's length with no genre to guess (002, 'No anime
  detection'), and `Next Episode` shows exactly when stopping would count the episode watched.
  Where the credits are shorter, it shows before they start; the press then skips the last of
  the story, which is what stopping there already counts as (owner, 21 Dec 2026).
- **No intro guess.** An intro's start cannot be told from time: in one series of the survey
  it started anywhere from 0:00 to 5:05 into the episode, after a cold open of varying length
  (owner, 21 Dec 2026).
- **No fallback for films.** A film's credits run 5 to 10 minutes, and its last scene can fall
  inside the last 5. A `Skip Credits` there would only do what B already does at the watched
  point (owner, 21 Dec 2026).
- **No auto-play.** Shuriken makes the next episode one press away and leaves the choice to you.
  The end of a file returns to the browse screen with next up focused, as before (owner, 21 Dec
  2026).
- **`Next Episode` marks watched.** Credits can start before the watched point: long credits
  of an hour-long episode start more than 5 minutes before its end. A press says you are done with the episode, so it counts as played to its end
  (owner, 21 Dec 2026).
- **Last episodes and films leave.** 007's next up wraps to the first episode, but a `Next
  Episode` that started the series over would surprise. `Skip Credits` ends playback as the end
  of the file would (owner, 21 Dec 2026).
- **A presses the hint, always.** As on Apple TV and Netflix, the hint holds the focus. A that
  sometimes skipped and sometimes paused, by whether the OSD shows, could not be learnt by feel.
  To pause during a hint, B dismisses it first (owner, 21 Dec 2026).
- **B dismisses the hint before the OSD.** The hint is what the press is about; the OSD is a
  glance at the time. A dismissal holds for the segment, so a seek around the credits does not
  bring it back (owner, 21 Dec 2026).
- **Hidden while paused.** A paused hint would leave A meaning skip rather than resume. Pausing
  inside a segment needs a seek while paused or a touch pause, so the hint returns on resume
  (owner, 21 Dec 2026).
- **A focused white pill, without a glyph.** It reads as the one thing A presses, as on Apple TV,
  and as the focused cards do on the browse screen. It breaks `rules/design.md`, RULE-004's
  overlay fill on purpose, so that rule gains the exception (owner, 21 Dec 2026).
- **The A hint follows the hint.** `A Pause` would be wrong while A skips. 018 gives the A slot
  the width of its widest label, so the longer labels move no other hint (owner, 21 Dec 2026).
- **A fixed `Next Episode`.** It never elides and keeps the slot steady. Where it leads is next
  up, which the browse screen names (owner, 21 Dec 2026).
- **3 s before the end.** A hint for the last moments of a segment would go before it could be
  pressed.
- **Subtitles above the hint.** The fallback end can fall inside dialogue, and a pill in the
  bottom right corner covers the end of a long subtitle line. Lifting them as 006 FR-14 does
  keeps them whole. Assumption: the lift is acceptable for the length of an intro or the end.
  Assumption: the hint's top edge is the pill's own, as FR-10 places it, before `focus-scale`
  grows the pill by under 2 px at the reference; the lift rounds down to a whole percent of the
  window's height, as 006 FR-14's does.
- **Chapters from mpv.** Assumption: mpv reports a file's chapters, each with a title and a start
  time and no end, in order of their start (its `chapter-list` property, mpv 0.42, 21 Dec 2026),
  and Shuriken reads the list when mpv reports `file-loaded` for that file, off the UI thread,
  as 002 reads the tracks, and drops a list read for an earlier load. A chapter that overlaps the next one
  then ends where the next one starts, so it can fall below a minimum and get no hint.
- **The patterns, copied.** FR-1 names the plugin's defaults, so the spec holds them as they
  stand at that commit ('The patterns of FR-1'), and no build depends on reading them from the
  plugin's repository. Assumption: a title is matched as mpv gives it, with no trimming, as the
  plugin matches Jellyfin's.
- **The window may cut the hint's shadow.** FR-10 puts the hint `overlay-inset` inside the
  window's edges, 40 px at the reference, and the focus shadow of FR-9 reaches 66 px below the
  pill and 44 px beside it, so 005's fit rule for a focused item cannot hold for it. Moving the
  hint inwards would take it off the overlay frame, and dropping the shadow would break the one
  focus look. Assumption: a shadow that fades out at the window's edge is not seen as cut.
- **One format for `hint` lines.** `rules/diagnostics.md` keeps every key on every line of a
  kind, so all four actions carry the segment's start and end and the position. NFR-1 is read
  from these lines, so their times are to a hundredth of a second, where the `segments` line
  keeps whole seconds. Assumption: a hint that goes because it was pressed or dismissed records
  both lines, so every `shown` has its `hidden`; a hint that still shows when its file closes
  records `hidden` then, at the last position seen.
- **No audio matching yet.** Jellyfin's Intro Skipper and Plex find intros by comparing the audio
  of a season's episodes. That finds intros with no chapters at all, but needs the audio of every
  episode decoded in the background and a store of fingerprints. Chapters cover most of the
  owner's library today; audio matching is a later spec (owner, 21 Dec 2026).
- **The survey behind the numbers.** The owner's library on the Legion Go 2, 21 Dec 2026, is
  evidence for the rules, not their target: no rule names a title or a time from it. 423 of 670
  videos had chapters (4,017 in all), and 352 had at least one that FR-1 recognises. Four layouts
  covered them: anime releases with named parts, about 250 files (`Prologue` or `Avant`,
  `Opening`, `Part A`, `Part B`, `Ending`, `Preview`); streaming releases with scene lists of 17
  to 62 chapters, with `Previously On`, `Title Sequence` and `End Credits`; sparse lists with
  only `Intro` and `Credits`; and numbered or unnamed chapters, including 12 of 13 films. 247
  files had none.
