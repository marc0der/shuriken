# User Interface

How Shuriken's interface behaves for gamepad, touch and keyboard users on handhelds and TVs.

## Context

*Applies to:* `ui/*.slint`, the `ui` and `input` modules, and action handling in `app`
*Level:* Tactical
*Audience:* Developers and coding agents

## Core Principles

1. *Controller first, touch equal:* every action works from a gamepad; touch works wherever it makes sense; keyboard mirrors the gamepad.
2. *Always know where you are:* exactly one thing has focus, and it is always on screen.
3. *Get out of the way:* while watching, the screen shows the video and nothing else unless asked. A shows the bottom panel for 5 s; a seek shows only a small pill at the top; it never stays up while playing without input. A skip hint shows during a file's intro, recap and credits, and A presses it.
4. *Any screen:* the layout fits handheld and TV screens at their native size.

## Rules

### Must Have (Critical)

- *RULE-001:* Every action is reachable by gamepad and by keyboard. Touch covers at least: scrolling and choosing on the home screen and the series page, play and pause, the info panel, and back.
- *RULE-002:* Use this fixed control mapping:

  | Action | Gamepad | Keyboard | Touch |
  |---|---|---|---|
  | Move (home screen and series page) | D-pad, left stick | Arrows | Drag a row, the page or the episodes, tap a series or season |
  | Page (home screen and series page) | LB / RB | Page Up / Page Down | |
  | Play (home screen and series page) | A | Enter, Space | Tap an episode or a film |
  | Show the OSD, then pause / resume (playback) | A | Enter, Space | Double tap the video / tap the paused glyph |
  | Skip intro, recap or credits; next episode (playback, while the hint shows) | A | Enter, Space | Tap the hint |
  | Seek 10 s (playback), with a pill; Left turns subtitles on for the replay | Left, Right | Same arrows | |
  | Next / previous chapter, or 60 s without chapters (playback), with a pill | Up, Down | Same arrows | |
  | Volume (playback) | LB / RB | -, = | |
  | Info panel | Y | y | Tap the video |
  | Snapshot to report | View | x | |
  | Mark watched or unwatched | X | w | Long press an episode or a film |
  | Back; dismiss the hint, then hide the OSD, while playing | B | Esc, Backspace | Back button |
  | Quit | B on the home screen, then Quit | q | Quit in the quit dialog |

- *RULE-003:* On the home screen and the series page, exactly one item has visible focus, and moving the focus scrolls it into view.
- *RULE-004:* The info panel is hidden when playback starts; Y or a tap on the video toggles it, except that the first input after the paused OSD's idle hide only brings the OSD back.
- *RULE-005:* The on-screen Back button shows only while playback is paused.
- *RULE-006:* Layout follows the window's physical size. Never hard-code a screen size, aspect ratio or scale; the OS scale factor changes only how sharp the screen is, never its layout, and the UI must read correctly at every display profile in `rules/ui-testing.md`.

### Should Have (Important)

- *RULE-101:* Primary text (the display, title and headline roles of `rules/design.md`, RULE-005) is at least 24 px and secondary text (body and caption) at least 16 px; touch targets are at least 48 px in both directions. These sizes are reference pixels at 1280×800, which scale with the screen (`rules/design.md`, RULE-002).
- *RULE-102:* Left-stick auto-repeat, up and down as well as sideways: first move at once, repeat after 350 ms, then every 110 ms. Dead zone: half of the stick's travel. On a diagonal, only the direction pushed farther counts, and a change of direction starts the repeat again.
- *RULE-103:* No interaction depends on mouse hover.
- *RULE-104:* Dark theme only, with high contrast between text and background.

### Could Have (Preferred)

- *RULE-201:* Animations last at most 150 ms and never delay the response to an input.

## Patterns & Anti-Patterns

### ✅ Do This

```slint
// Size from the window, not from constants
Rectangle { width: root.width; height: root.height * 0.1; }
```

### ❌ Don't Do This

```slint
Rectangle { x: 1116px; } // breaks on any screen except one
```

## Decision Framework

*When rules conflict:*
1. The gamepad experience wins; touch and keyboard follow it.
2. Less on screen during playback wins over more information.

*When facing edge cases:*
- A new action needs a gamepad button before it ships; if no button fits, put it behind an existing menu, never touch-only.
- Changing a mapping in RULE-002 changes the README too.

## Exceptions & Waivers

*Valid reasons for exceptions:*
- Text input (for example a folder path), when added, may need the on-screen keyboard Steam provides.

*Process for exceptions:*
1. Record the exception and the reason in the progress log.

## Quality Gates

- *Code review focus:* hard-coded positions or sizes; actions missing a gamepad path; the info panel or Back button visible when it should not be.
- *Testing requirements:* action mapping and panel and button visibility are tested through `App::handle` (see `rules/testing.md`); look and feel are checked at every display profile with screenshot evidence (`rules/ui-testing.md`), and on a device.

## Related Rules

- rules/architecture.md - actions and the single owner of state
- rules/testing.md - how visibility and mapping are tested
- rules/ui-testing.md - the display profiles and how screens are checked at each
- rules/design.md - how it looks: colour, type, shape and the focus look

---

## TL;DR

*Key Principles:*
- Everything by gamepad; touch and keyboard follow.
- One visible focus, always on screen.
- Video only while watching.

*Critical Rules:*
- Must use the fixed control mapping
- Must hide the info panel by default and show Back only while paused
- Must never hard-code screen sizes

*Quick Decision Guide:*
When in doubt: can you do it from the couch with only a controller?
