# UI Testing

How Shuriken's screens are tested and inspected: the display profiles every screen must work at,
the two layers of UI tests, and how agents gather and use screenshot evidence. Introduced by
`specs/003-ui-test-harness.md`.

## Context

*Applies to:* `ui/*.slint`, the `ui` module, code that hands state to the UI, UI tests, the hash
files of Layer A renders, and the `xtask` commands `cargo xtask ui-check`,
`cargo xtask ui-evidence` and `cargo xtask ui-diff`
*Level:* Tactical
*Audience:* Developers and coding agents

## Core Principles

1. *Look before you claim:* a UI change is done when its screens have been seen at every
   profile, not when the tests pass.
2. *Real devices, real scales:* a screen must work at each target's resolution; its layout follows
   the physical size, never the scale factor.
3. *Fast checks block, slow checks inform:* Layer A and the default Layer B profile gate every change;
   evidence at every profile guides the fix.

## Rules

### Must Have (Critical)

- *RULE-001:* The display profiles are defined once, in the place `specs/003-ui-test-harness.md`
  FR-1 names, and both layers use them. Never hard-code a profile's size or scale in a test or
  script.
- *RULE-002:* A change to `ui/`, or to what the core hands the UI, runs `cargo xtask ui-evidence`
  over every profile, and the agent opens every image under `target/ui-evidence/` before claiming
  the change works. Anything wrong is fixed and the evidence run again.
- *RULE-003:* The progress log entry for such a change lists the profiles and steps looked at, and
  what was wrong and fixed. "Looks fine" without a list of profiles is not evidence.
- *RULE-004:* Layer A tests run inside `cargo test` and keep `rules/testing.md`, RULE-001: no
  display, GPU, Gamescope or system fonts.
- *RULE-005:* Never update a pixel hash to make a failing test pass without running
  `cargo xtask ui-diff`, opening the before, after and difference image of every changed state,
  and saying in the progress log why each new render is correct. Never update the hash of a
  state that ui-diff lists as drawn differently on this machine.
- *RULE-006:* Layer B screenshots are evidence of what a screen looks like. They never prove
  Gamescope behaviour, hardware decoding or frame timing (`rules/testing.md`, RULE-005).
- *RULE-007:* A screen added or changed by a spec gets Layer A layout checks and a recorded
  pixel hash at every profile that spec says the screen must support.
- *RULE-008:* A Layer B step sends its keys one per `xdotool key` call, then waits
  `BUFFER_EXPIRY_TIME` (1.5 s), or `PILL_WAIT` (3 s) when its keys hold `Left`, `Right`, `Up` or
  `Down` during playback, which is when the session report holds more `tracks` lines than `stop`
  lines before its keys. It then waits until the session report holds a `first_frame` line for each `tracks`
  line, and when a `first_frame` line came since its keys, waits `BUFFER_EXPIRY_TIME` again. Then
  it asks Shuriken to redraw through `SHURIKEN_TEST_REDRAW` twice, waiting for each redraw's
  `redraw` report line, then waits `DISPLAY_TIME` (1 s) and takes its screenshot. While the
  screenshot is all black or has the pixels of an earlier step's, the step takes it again, waits
  and redraws included, with `BUFFER_EXPIRY_TIME` as the first wait, at most `STALE_RETAKES` (2)
  times, then fails. Never shorten a wait or skip a redraw. While `SHURIKEN_TEST_REDRAW` is set, Shuriken writes the info
  panel's rows when the panel appears and on each redraw request, not every second, so the
  panel's refresh does not keep Xwayland from freeing its buffers. *Why:* without a GPU,
  Xwayland draws into shared-memory buffers, reuses them and frees one only after 1 s idle,
  while Gamescope keeps the texture it copied from a buffer when it first saw it. A frame drawn
  into a reused buffer screenshots as that buffer's first frame, so a key that draws several
  frames, such as a Slint `animate`, leaves stale pixels.
  The first wait lets Xwayland free its idle buffers, and the first redraw then draws the step's
  state once more. An arrow seeks during playback and shows the seek pill for 1.5 s, so a step
  that presses one during playback waits the pill out, then `BUFFER_EXPIRY_TIME` after the frame
  that hides it (`specs/027-chapter-seeks.md`, Layer B). In browse an arrow moves the focus and
  shows no pill, so its step keeps the shorter wait. A key that starts playback draws frames until the
  first video frame, which can come after the first wait, so the step waits for that frame and
  then for Xwayland again.
  Gamescope shows an Xwayland frame only once the next frame arrives, so the second redraw brings
  the first one on screen. At 4K it gets there some time after the `redraw` line, which
  `DISPLAY_TIME` waits out. Even so, Gamescope at times still shows an earlier step's frame, or
  none at all, which a retake replaces.
- *RULE-009:* Every Layer A render also checks that the window states no minimum or maximum size
  (`specs/023-desktop-window.md`, UT-33). *Why:* Layer A's off-screen window and Gamescope both
  ignore the limits, so nothing else sees them before a desktop compositor does.

### Should Have (Important)

- *RULE-101:* Judge each screenshot against the spec, `rules/ui.md` and, where they exist, the
  design rules and mockups. Check at least: text cut off or broken mid-word, elements overlapping
  or outside the window, focus not visible, empty space where content belongs, and text too small
  or too large for the screen.
- *RULE-102:* Compare profiles with each other, not only one at a time. A screen that breaks at
  one profile and not at another of the same aspect ratio usually has a size that does not come
  from `Theme`.
- *RULE-103:* A render matches its state when its pixel hash equals the recorded one, exactly.
  Layer A draws the same pixels on every machine, so a difference is a change to review, never
  noise to allow.
- *RULE-104:* Name must-fit texts in layout checks explicitly: titles, labels and hints that lose
  meaning when cut short.
- *RULE-105:* Keep Layer B steps short and named for what they show (`move-down`, not `step3`).
  Add steps for new states instead of new commands.

### Could Have (Preferred)

- *RULE-201:* When a layout fault shows at one profile, add a Layer A layout check at that profile
  that fails before the fix and passes after it.

## Patterns & Anti-Patterns

### ✅ Do This

```text
PROGRESS.md
Evidence: cargo xtask ui-evidence, all 10 profiles, steps start, move-down, page-down, move-up.
Fixed: row text overlapped the next row at legion-go-2, legion-go-s, ally and legion-go
(row height did not come from `Theme`). Now clear at every profile.
```

### ❌ Don't Do This

```text
PROGRESS.md
UI updated. Tests pass. Looks good.          <- no profiles, nothing looked at
SHURIKEN_UPDATE_SNAPSHOTS=1 cargo test        <- hashes replaced to silence a failure
```

## Decision Framework

*When rules conflict:*
1. What the screenshots show wins over what the code suggests should happen.
2. The handheld profiles win over the TV profiles when a fix cannot serve both; then raise it with
   the owner.

*When facing edge cases:*
- A fault you cannot fix in the item at hand: add it to the implementation plan with the profile,
  step and image path.
- A screenshot you cannot judge (for example, a choice of spacing): describe it in the progress log
  for the owner rather than guessing.

## Exceptions & Waivers

*Valid reasons for exceptions:*
- A change that touches no screen (for example a report line) needs no evidence run.
- A spec that limits a screen to some profiles: RULE-007 then applies to those profiles only.
- While `specs/003-ui-test-harness.md` is being built and the commands do not exist yet, RULE-002
  and RULE-003 do not apply.

*Process for exceptions:*
1. Say in the progress log why no evidence was gathered.

## Quality Gates

- *Automated checks:* `cargo test` (Layer A) and `cargo xtask ui-check` (Layer B at the default profile) in
  the full verification command.
- *Code review focus:* a UI change without an evidence entry naming every profile; hash lines
  changed without a reason in the progress log; profile values outside the one definition.
- *Testing requirements:* reviewers run `cargo xtask ui-evidence` themselves and open the images, and
  file findings against what they see, citing the profile and step. For a pull request that changes
  a hash, they also open the `ui-diff` artifact.

## Related Rules

- rules/testing.md - the suite these tests join, and what only a device proves
- rules/ui.md - the layout rules the screenshots are judged against
- rules/platform.md - why Gamescope runs Shuriken over X11
- rules/diagnostics.md - the session report kept with each evidence run

---

## TL;DR

*Key Principles:*
- A UI change is done when it has been seen at every profile.
- Test at real resolutions and real scale factors.
- Layer A and the default profile block; evidence at every profile guides.

*Critical Rules:*
- Must run `cargo xtask ui-evidence` and open every image after a UI change
- Must list the profiles looked at in the progress log
- Must not update a pixel hash without opening its before, after and difference image

*Quick Decision Guide:*
When in doubt: open the screenshot at `legion-go-2` and at `tv-4k`.
