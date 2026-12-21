---
id: "020"
title: "Back to Next Up"
status: implemented
created: 2026-12-21
amends: ["005", "007", "012", "015"]
---

# 020: Back to Next Up

Dec 21, 2026 · @Marco Vermeulen

## Summary

B now takes you back to next up. Today, next up holds only until a card gets focus. After that
the series keeps the season and card you last browsed, even once you have left the grid:

1. On Naruto Shippuden's tile, next up is S15, E18. A focuses it.
2. B goes back to the tile. Down, then Right along the pills to Season 20, and A focuses S20, E01.
   Nothing is played.
3. B goes back to the tile, and A focuses S20, E01 again, not S15, E18.

Looking at another season is not a choice to watch it. So from now on, B on the pills or the grid
of a series with a next up selects that series again. Its season becomes next up's season again,
the card you browsed is forgotten, and A on the tile leads to next up once more. Movies, and a
series with no next up, keep the season and card they had, as before.

It needs `specs/007-watch-progress.md`, `specs/012-natural-controls.md` and
`specs/015-steady-grid.md` implemented first.

This spec overrides:

- `specs/005-browse-screen.md`: it amends FR-2: after back to the tile in a series with a next up,
  the selected season is next up's, not the one whose pill last had focus (FR-1).
- `specs/007-watch-progress.md`: it amends FR-10. Next up's season and card apply when a series
  is selected, and again each time B returns the focus from its pills or grid to its tile (FR-1).
- `specs/012-natural-controls.md`: it amends FR-11. For a series with a next up, other than
  Movies, B in the pills or the grid also selects next up's season, as well as moving the focus to
  the selected series tile (FR-1).
- `specs/015-steady-grid.md`: it amends FR-1, its amendment of 007 FR-10, and its edge case 'The
  same series selected again': back to the tile selects a series with a next up again, and when next
  up's season already shows, the grid slides to next up's row (FR-1, FR-3).

## Scope

**In scope**

- What B, Esc, Backspace and a tap on the selected series' name do to the selected season, the
  remembered card and the grid's scroll when they move the focus from the pills or the grid to the
  series tile.

**Out of scope**

- How next up is worked out (007 FR-9) and what marks do to it (007 FR-16).
- Movies (007 FR-14) and series with no next up. They keep 005 FR-5's remembered card and the
  selected season when the focus returns to their tile.
- Up from the pills, or from the grid's top row to the series row. It moves the focus within the
  screen and keeps the season and card, as before.
- A tap on a tile, including the selected series' own tile (015, Errors and edge cases, 'The same
  series selected again').
- The screen after playback (005 FR-10, 007 FR-15): B there leaves playback as before. Only B
  pressed later, on the browse screen, does what this spec says.
- Any change to the look, layout, hints or animations of the browse screen.

## Terms

- **Back to the tile:** B, Esc or Backspace while the pills or the grid have focus, or a tap on
  the selected series' name (005 FR-9, 012 FR-11). Each of these moves the focus to the selected
  series tile.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Reset | Amends 007 FR-10 and 012 FR-11: back to the tile in a series with a next up, other than Movies, moves the focus to the series tile and also selects the series again as 007 FR-10 does when a series is selected. Its selected season becomes next up's season, the card focused since it was selected is forgotten, and its grid scrolls so next up's card shows. A on the tile then focuses next up's card. So does Down, through next up's pill when the series has several seasons. |
| FR-2 | Next up now | FR-1 uses the series' next up at the moment of back to the tile, so a mark made in the grid just before (007 FR-16) counts. |
| FR-3 | Grid | When next up's season differs from the season the grid showed, FR-1 is a season change (015, Terms) and shows next up's season at once (015 FR-1). When the season is the same, the grid's move to next up's row is a scroll within one season (015 FR-2). |
| FR-4 | Unchanged | Back to the tile in Movies, or in a series with no next up, keeps the selected season and the card last focused in it, as before (005 FR-5, 007 FR-14). |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| B in the grid with next up's card focused | The focus moves to the tile and the card is forgotten (FR-1). When another row is on top, as after Up and Down or near the season's end, the grid scrolls to next up's row (FR-3); otherwise it stays. |
| B in the grid after moving away from next up within its season, for example to S15, E30 | The grid scrolls back to next up's row (FR-3), and A on the tile focuses next up's card again. |
| B in the pills on another season, without entering its grid | The selected season goes back to next up's season (FR-1). |
| Up from the pills on Season 20 to the tile | Season 20 stays selected, and A enters its grid on its remembered card or first card (out of scope, as before). |
| X in the grid marks next up watched, then B | Next up has moved past the mark (007 FR-16), so B selects the new next up's season and A focuses its card (FR-2). |
| Every episode watched, next up wrapped to S1, E1 (007 FR-9) | B selects Season 1, and A focuses S1, E1. |
| B in the grid of Movies on another season | The season and its last focused film stay selected (FR-4). |
| B on the series tile | It opens the quit dialog as before (012 FR-11). The season and card do not change. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Responsiveness | 005 NFR-1 still holds: the second `snapshot` line shows `ui_ticks/s` of 100 or more. |

## UI tests

No new screenshot state and no new reference image. The states of 005, 006, 007 and 012
look as before. `cargo xtask ui-evidence` gives their screenshots unchanged.

### Tests

| ID | Layer | Test |
| --- | --- | --- |
| UT-30 | A | Halfway through `focus-duration` after B in the grid of a season other than next up's: the grid shows next up's season, every card in its final place within the grid area, while the page scroll between 005's layouts runs on (015, Errors and edge cases), and no drawn part of a card lies outside the grid area (015 FR-1, FR-4). After B from a card three rows below next up in next up's season, the cards are between their old and new rows (015 FR-2). |

## Changes to other documents

None. `README.md` already says Shuriken 'puts you on the next episode of each series', and its
Controls table already reads 'Back to the series' for B.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings &&
cargo test --workspace && cargo xtask ui-check`)

- Through `App::handle`, the Summary's case: next up in one season, A, B, Down, Right to another
  season, A, B, A focuses next up's card in next up's season.
- Through `App::handle`: B from the pills on another season selects next up's season again; a
  tap on the selected series' name does what B does; Esc and Backspace do what B does; B after
  moving away from next up within its season, then A, focuses next up; X marking next up, then B
  and A, focuses the new next up (FR-2); after B, and after a tap on the series name, the grid's top
  row is next up's row, both from another season and from a card several rows below next up in its
  season.
- Through `App::handle`: in Movies and in a series with no next up, B, then A, focuses the card
  last focused in the season it showed (FR-4).
- Through `App::handle`, in a series whose next up is in another season: Up from that season's pill,
  and Up from the grid's top row of a one-season series with a card other than next up focused, keep
  the season and card, and A then focuses the remembered or first card.
- UT-30 passes, and `cargo xtask ui-evidence` gives the screenshots of 005, 006, 007 and 012,
  opened and recorded as `rules/ui-testing.md`, RULE-002 and RULE-003 require.

**On a device** (verified by the owner)

- On the Legion Go 2, with Naruto Shippuden's next up at S15, E18: A, B, Down, Right to Season
  20, A, B, A focuses S15, E18.
- In Movies, browsing to another season's film, B, then A, returns to that film.

## Decisions

- **B resets, A alone does not.** A on the tile could jump to next up while B left the browsed
  season showing. But then the tile would show Season 20's pills and grid while A led to Season
  15. Resetting on B keeps what the screen shows and where A goes in step, and Down leads to next
  up too (owner, 21 Dec 2026).
- **Browsing is not a choice to watch.** Next up follows plays and marks (007 FR-9, FR-16). Only
  playing or marking an episode moves it. Looking at a season and backing out does not.
- **Movies stays as it is.** Movies has no next up, and its remembered film is a place you chose,
  not a suggestion (owner, 21 Dec 2026).
- **Series without a next up stay as they are.** There is nothing to return to, so the
  remembered season and card of 005 FR-5 are the more useful place. Assumption: the owner's
  report concerns only series with a next up.
- **Up keeps the browse.** Up is a move within the screen: Up then Down should return you to where
  you were. B is the way back. Assumption: the owner asked for B only.
- **The tap on the series name is B.** 005 FR-9 makes it 'as B does', so it resets too, and touch
  gets the same way back to next up.
