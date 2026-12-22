---
id: "022"
title: "Skip Countdown"
status: draft
created: 2026-12-22
amends: ["019"]
---

# 022: Skip Countdown

Dec 22, 2026 · @Marco Vermeulen

## Summary

The skip hint counts down. Today it is a small white pill that hugs its label. From now on every
hint is one wider pill, and its white part is the time left in its segment: when an intro starts,
`Skip Intro` shows all white; as the intro plays, a dark part grows from the left, and the pill is
all dark when it goes, 3 s before the episode proper starts. `Next Episode` counts down the same
way to the end of the credits and any preview after them, and `Skip Recap` and `Skip Credits` to
the end of their own segments. The label stays readable throughout: dark over the white part,
light over the dark part, split where the two meet.

It is the progress pill of Apple TV and Netflix, turned to Shuriken's use. Theirs counts to the
next episode starting by itself; nothing here plays by itself, so there is no counter in seconds,
and the count shows only how much of the part you might skip is left.

It needs `specs/019-skip-hints.md` implemented first. The look follows `rules/design.md` and the
tokens in `ui/theme.slint`.

This spec overrides:

- `specs/019-skip-hints.md`: it amends FR-9: the hint has one fixed width, and its fill and its
  label's colour follow the time left in its segment (FR-1 to FR-5). It amends the Fit rules of
  its UI tests: the label fits whole inside the fixed width (UI tests, Fit rules), and its States:
  each state shows a fixed time left (UI tests, States). It amends its decision 'A focused white
  pill, without a glyph': the pill is white only for the time left, and keeps the rest of the
  focus look (FR-4). It amends its Scope, out-of-scope item 'Auto-play: a countdown, or the next
  episode starting by itself': a count of the time left in a segment is in scope (FR-1 to FR-7);
  auto-play stays out.

## Scope

**In scope**

- The hint's width, its fill, the colour of its label, and how the fill follows the position.

**Out of scope**

- A counter in seconds, or any other change to the hint's labels (019 FR-9).
- Auto-play, and anything that happens when the count runs out other than the hint going, as
  019 FR-11 already says.
- When a hint shows and goes, where it sits, and what A, B and a tap do (019 FR-10 to FR-16).
- The bottom panel's A hint and its slot (019 FR-17).
- The subtitle lift (019 FR-19): the hint keeps its height.
- The session report: no new line or key.
- Any animation of the fill other than following the position.

## Terms

- **Count:** the stretch of a segment over which a hint counts down: from the segment's start to
  3 s before its end, the stretch over which 019 FR-11 shows the hint.
- **Time left:** the share of the count still to play at the position: 1 at the count's start,
  0 at its end, (count end − position) / (count end − count start) in between, and never below 0
  or above 1.
- **Edge:** the vertical line in the pill between the dark part on its left and the white part on
  its right.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Width | Amends 019 FR-9: every hint is `skip-hint-width` wide, a new token of 240 px at the reference, whatever its label, and `back-height` tall as before. Its label is centred in it, in body. The touch area covers the whole pill, and at least `touch-target` in both directions (`rules/design.md`, RULE-107). |
| FR-2 | Fill | Amends 019 FR-9: the pill's right part, the time left times its width, is `focus-fill`. Its left part is `overlay` with `overlay-chip` over it, as a track chip of the bottom panel. The edge is a straight vertical line; both parts are clipped to the pill's round shape, so at a small time left the white part is a sliver inside the right end. The pill is all white when the time left is 1 and all dark when it is 0. |
| FR-3 | Label | Amends 019 FR-9: where the label lies over the white part it is `focus-ink`, and where it lies over the dark part it is `text`. The edge splits the label at its own place, so a letter can be part dark and part light. |
| FR-4 | Focus look | The hint keeps the rest of 019 FR-9's focus look: it is scaled to `focus-scale` with the focus shadow, whatever the time left. It has no controller glyph. |
| FR-5 | Follows the position | The time left comes from the playback position, never from a timer started when the hint shows. A hint that shows partway through its count, after a resume (007 FR-8), a seek or a resume from pause (019 FR-11), shows the time left at that position at once. A seek within the count moves the edge at once. The edge never animates. |
| FR-6 | Smoothness | While the video plays and a hint shows, the edge is never more than one physical pixel from where the position puts it, so it moves without visible steps. |
| FR-7 | Every hint | FR-1 to FR-6 apply to every hint of 019 FR-9: `Skip Recap` and `Skip Intro` count to the end of the recap or intro, where the episode goes on; the `Skip Credits` of an inner credits segment to the scene after it; `Next Episode` and the `Skip Credits` of the end to the end of the file, a preview after the credits included. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| Resuming 60 s into a 90 s intro | `Skip Intro` shows at once with about a third of it white (FR-5). |
| A seek back into a segment whose hint was pressed | The hint shows again, as 019 says, with the time left at the new position. |
| A seek inside a segment while its hint shows | The edge jumps to the new position, with no animation (FR-5). |
| A long end, such as the fallback end of an hour-long episode | The count is up to 297 s (897 s for a film's longest credits); the edge moves under 1 px a second at the reference, and still never lags more than one pixel (FR-6). |
| A short segment: the fallback end of a short episode (019 FR-6), or a segment cut short by a later one (019 FR-8) | The count may be a few seconds; the edge crosses the pill in that time. |
| A press with the pill all dark, just before it goes | It presses as at any other moment (019 FR-12). |
| Paused inside a segment | No hint, as 019 FR-11 says; on resume it shows with the time left at the position. |
| The window or the picture changes size while a hint shows | The pill takes its new size from the tokens and keeps its time left. |
| The info panel or the volume pill draws over the hint | As 019 FR-10 says; the fill goes on beneath them. |
| The label at the smallest profile | It fits whole inside the pill (UI tests, Fit rules): the width and the type scale together. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Render cost | 006 NFR-1 holds with a hint showing and its edge moving, with and without the playing OSD. |
| NFR-2 | Responsiveness | Following the position for the hint keeps `ui_ticks/s` at 100 or more (001 NFR-3). |
| NFR-3 | UI check | 019 NFR-4 still holds: `cargo xtask ui-check` takes under 75 s on a warm build, and `cargo xtask ui-evidence` finishes all 10 profiles within 6 minutes. |

## UI tests

These tests use the harness, profiles, test library, states and fit rules of 003, 005, 006, 007,
012, 015, 018 and 019, unchanged except where this section changes them. Layer B adds no step,
as in 019.

### States

The six states of 019 stay, each with a fixed time left, so that together they show the pill all
white, all dark, and the edge through the label:

| State | Time left |
| --- | --- |
| `next-episode` | 1: all white, as when the hint has just shown. |
| `next-episode-info` | 0.75 |
| `skip-intro` | 0.5: the edge runs through the label. |
| `skip-intro-osd` | 0.5 |
| `skip-credits-scope` | 0.25 |
| `next-episode-letterbox` | Within one physical pixel of 0, at a position just before the count's end: all dark, as just before the hint goes. |

### Fit rules

Added to 019's: **Must fit whole:** each hint's label inside the pill's `skip-hint-width`, with
at least `back-padding-x` either side. **May be cut by its part of the pill:** each copy of the
label that FR-3 draws in one colour, provided the copies together draw the label whole inside
`skip-hint-width`.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-31 | A | In every state above, at every profile, the hint is `skip-hint-width` wide and `back-height` tall before `focus-scale`, whatever its label; its white part starts at the time left's place across it, to within one physical pixel; and the label fits whole. |
| UT-32 | A | 019's UT-26 to UT-29 still pass. The pixel hash of every one of the six states changes, at every profile, and `cargo xtask ui-diff` shows each render changed only at the hint; its before, after and difference images are opened and each new render justified in the progress log, as `rules/ui-testing.md`, RULE-005 requires. No other pixel hash changes. |

## Changes to other documents

Made in the same change as the implementation:

- **`rules/design.md`, RULE-003:** add 'The skip hint keeps the scale and shadow, but is white
  only for the time left in its segment, with its label in `focus-ink` over the white and `text`
  over the rest.'
- **`rules/design.md`, RULE-004:** the exception becomes 'except the skip hint, which has the
  focus look of RULE-003 and is white for the time left in its segment, as it holds A'.
- **`rules/design.md`, Core Principles 2 and TL;DR:** after 'turns white (or gains a white
  ring)' add '; the skip hint is white only for the time left in its segment (RULE-003)', and the
  TL;DR's 'One focus look: lift, scale, white' gains the same exception.
- **`ui/theme.slint`:** the `skip-hint-width` token, 240 px at the reference, with a comment
  naming this spec.
- **`README.md`:** the "Skips intros and credits" line under What it does adds 'The hint counts
  down what is left of the part it skips.'

For the owner, outside the change: a mockup of the counting hint, all white, half and all dark,
in `docs/design/`. Until then, this spec wins.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- UT-31 and UT-32 pass, and `cargo xtask ui-evidence` gives the screenshots of 005, 006, 007 and
  012 at every profile, opened and recorded as `rules/ui-testing.md`, RULE-002 and RULE-003
  require.
- Through `App::handle` and `App::tick`, with positions driven by the test: the time left a hint
  hands the UI is 1 at its segment's start, 0.5 halfway through its count, and within one physical pixel of
  0 just before 3 s before its end, where the hint goes, for a recap, an intro, an inner credits segment and the end; a hint that shows after a
  seek or a resume into its segment shows the time left at that position; a seek within the
  segment changes it at once.
- Through `App::tick`, with the window at a scale factor other than 1, such as legion-go-2's
  2.6667: while a hint shows and the video plays, the time left the UI shows is updated whenever
  the position moves the edge by one physical pixel or more (FR-6).

**On a device** (verified by the owner)

- On the Legion Go 2, an episode with an `Opening` chapter: `Skip Intro` shows all white when the
  opening starts, darkens from the left as it plays, and is all dark as it goes; the label stays
  readable throughout, also where the edge splits it.
- At the ending, `Next Episode` counts down to the end of the file, a preview included; nothing
  plays by itself when it runs out.
- Resuming inside an intro shows the pill partly dark at once.
- The edge moves without visible steps on a long fallback end and on a short recap.
- NFR-1 and NFR-2 hold in the playback lines.

## Decisions

- **The look of Apple TV and Netflix, without the auto-play.** Both show a pill that fills over
  time; theirs counts to the next episode starting by itself. Shuriken never plays by itself
  (019, 'No auto-play'), so the count shows how much of the skippable part is left. Apple's
  Human Interface Guidelines document no such pill: Apple TV draws it in its own player. Its
  playback guidance for tvOS prefers translucent to bright, opaque overlays over video, against
  image retention, which the dark part follows (owner, 22 Dec 2026).
- **White is the time left.** A pill that filled with white would be dark when a skip saves the
  most, at the start of an intro, and brightest in its last seconds, when it saves almost
  nothing. White for the time left makes the pill strongest when the press is worth the most,
  shows it as 019 did when it appears, and lets it fade before it goes (owner, 22 Dec 2026).
- **No counter in seconds.** A counter belongs to something that happens when it reaches zero,
  and here nothing does: digits would promise the auto-play that does not exist, and a count of
  five minutes at a fallback end is clutter the bottom panel's remaining time already shows
  (owner, 22 Dec 2026).
- **The auto-play reading is accepted.** Someone used to Netflix may expect the next episode when
  the count runs out, and gets the end of the file and the browse screen with next up focused,
  one press away. The count is true to what plays, so the cost is small (owner, 22 Dec 2026).
- **Full when the hint goes.** The count ends 3 s before the segment, where 019 FR-11 hides the
  hint, so the pill is seen all dark rather than going at a few percent left. It runs 3 s ahead
  of the segment's true end (owner, 22 Dec 2026).
- **The position, not a timer.** The time left is where you are in the segment, so a resume or a
  seek shows it truly at once, with no animation that would show a moment that is not
  (owner, 22 Dec 2026).
- **Every hint counts.** One look for all four, so there is nothing to learn per hint
  (owner, 22 Dec 2026).
- **One fixed width.** A pill that hugs its label is too short for a count to read: the edge of a
  90 s intro would move about 1.4 px a second. At 240 px it moves about 2.7, and every hint has
  the same shape, so a change of hint moves nothing (owner, 22 Dec 2026).
- **A track chip's dark.** `overlay` under `overlay-chip` is the bottom panel's chip, solid enough
  to read on a bright frame, and needs no new colour. `overlay-chip` alone over the video would
  lose the label on snow (owner, 22 Dec 2026).
- **The label split at the edge.** Two colours cut at the edge keep every letter on a background
  it reads on, at every time left. A label that flipped at half would sit on the wrong background
  for a while either side (owner, 22 Dec 2026).
- **A straight edge.** A rounded white part would have to squash or jump once it is narrower than
  the pill is tall; a straight edge clipped to the pill shrinks to nothing (owner, 22 Dec 2026).
- **The focus look stays.** The hint still holds A, so it keeps the scale and shadow that say so
  (019, 'A presses the hint, always') (owner, 22 Dec 2026).
- **One pixel, not every frame.** The edge of a long end moves under a pixel a second; updating
  the UI at every frame would redraw for changes nobody sees. Updating whenever the edge moves a
  pixel looks continuous at every count. Assumption: 006 NFR-1's render cost holds at that rate,
  as it does for the scrubber while the bottom panel shows.
