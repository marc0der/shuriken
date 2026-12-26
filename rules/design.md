# Visual Design

How Shuriken looks: colour, type, shape, focus and overlays. The look is a dark, Apple TV-like
"10-foot" interface: big rounded shapes, one clear focus, and a quiet monochrome frame around the
content.

## Context

*Applies to:* `ui/*.slint`, and any data the core prepares only for display (labels, tint indexes)
*Level:* Tactical
*Audience:* Developers and coding agents

## Core Principles

1. *Content is the colour:* the interface is monochrome; colour comes from series and film tiles today and artwork later.
2. *One focus look:* the focused thing lifts, scales and turns white (or gains a white ring); the skip hint is white only for the time left in its segment (RULE-003), the same way everywhere.
3. *Sized from the window:* every size scales with the window's height, so 1280×800 (Steam Deck), 1920×1080 (ROG Ally, 1080p TV) and 1920×1200 (Legion Go 2) all match the reference.
4. *Only what Slint draws well:* the design uses solid fills, rounded rectangles, drop shadows and scale, all of which femtovg renders cheaply.

## Rules

### Must Have (Critical)

- *RULE-001:* Every colour, font size, weight, spacing, radius, size and duration comes from the `Theme` global in `ui/theme.slint`. Other `.slint` files contain no colour literals and no length literals other than `0px` and `1px`. A value the design needs that `Theme` lacks is added to `Theme` first, with a comment saying where it is used.
- *RULE-002:* `AppWindow` writes its own height to `Theme.window-height`, and nothing else does. Sizes come from `Theme`, whose values are the 1280×800 reference multiplied by `Theme.scale`; components never compute a scale of their own.
- *RULE-003:* Focus looks the same everywhere. The focused item scales to `Theme.focus-scale` and gets a drop shadow (`focus-shadow-blur`, `focus-shadow-y`, `shadow`). Episode cards, season pills and on-screen buttons also fill with `focus-fill` and switch their text to `focus-ink` and `focus-ink-secondary`. Series and film tiles keep their tint and gain a `focus-ring` border in `focus-fill`, because white text on a white tile would vanish. The skip hint keeps the scale and shadow, but is white only for the time left in its segment, with its label in `focus-ink` over the white and `text` over the rest. Unfocused items have no ring, shadow or scale.
- *RULE-004:* Anything drawn over video (OSD panel, info panel, Back button, paused glyph) is a solid `Theme.overlay` fill, except the skip hint, which has the focus look of RULE-003 and is white for the time left in its segment, as it holds A. No blur, no gradients. *Why:* femtovg has no backdrop blur, and a solid 78 % fill reads well over any frame.
- *RULE-005:* Text is set in Inter, from `ui/fonts/`, at the roles below. Never use SF Pro or any other Apple font. *Why:* Apple licenses SF Pro for Apple platforms only and forbids embedding it.

  | Role | Size at 800 px | Weight | Use |
  |---|---|---|---|
  | display | 44 | 800 | Series name on the series page |
  | title | 32 | 800 | Episode title in the OSD |
  | headline | 24 | 700 | Series tile and episode card titles |
  | control | 20 | 600 | Season pills, row headings, wordmark |
  | body | 18 | 400 or 600 | Series meta line, Back button, skip hint (600) |
  | caption | 16 | 400 or 600 | Meta, hints, info rows, chips |

  Display and title use their `-tracking` value as `letter-spacing`.

### Should Have (Important)

- *RULE-101:* Each kind of shape has one radius: series and film tile `tile-radius`, episode card `card-radius`, overlay panel `panel-radius`, chip `chip-radius`. Pills, round buttons and controller glyphs are fully round (radius = height / 2).
- *RULE-102:* Tiles lie in the home screen's rows and the shelf grid, `tiles-per-row` across the window inside `page-x`. A series tile is 2:3 (`tile-aspect`), with the title bottom-left in headline, at most three lines and then elided, over a caption meta line, and a film tile has the series tile's shape. The shape stays 2:3 so artwork can replace the tint without a layout change.
- *RULE-103:* Text never overflows its box: single lines elide; only tile and card titles wrap, to the line limit the spec gives. Numbers that change while you watch (times, counters) use a fixed width so the layout does not jitter. A row of hints whose controls stay the same, in the same order, while their labels change, such as the bottom panel's hints or the grid's X Watched and X Unwatched, keeps every control in its place: each takes the width of the widest label it can show in that row. A change of focus that changes which controls show may move them.
- *RULE-104:* The hint bar shows only controls that act on the current screen and focus, as a round controller glyph (A, B, X, Y) or a pill glyph (LB RB, View, arrows) followed by a caption label. Order: A, arrows, LB RB, Y, X, View, B.
- *RULE-105:* Icons are Slint `Path` elements stroked or filled with a `Theme` colour. No emoji, icon fonts or image icons.
- *RULE-106:* Secondary text uses the secondary colour for its surface: `text-secondary` on background and surfaces, `text-on-overlay` on overlays, `text-on-tile` on tiles, `focus-ink-secondary` on a focused fill. These pairs keep at least 4.5:1 contrast.
- *RULE-107:* Anything you can tap has a touch area of at least `touch-target` in both directions, centred on what is drawn, even when the drawn shape is smaller (a season pill is `pill-height` tall). The touch area never changes the layout (`rules/ui.md`, RULE-101).

### Could Have (Preferred)

- *RULE-201:* Focus changes and the scroll that keeps the focus in view animate over `focus-duration` with `ease-out`, and the action they follow takes effect at once (`rules/ui.md`, RULE-201). A scroll slides only items that stay in the same list: a new series' or season's items show in their places at once. A sliding item never draws outside its zone.

## Patterns & Anti-Patterns

### ✅ Do This

```slint
import { Theme } from "theme.slint";

Rectangle {
    border-radius: Theme.card-radius;
    background: card.focused ? Theme.focus-fill : Theme.surface;
    transform-scale: card.focused ? Theme.focus-scale : 1.0;
    drop-shadow-blur: card.focused ? Theme.focus-shadow-blur : 0px;
    drop-shadow-offset-y: Theme.focus-shadow-y;
    drop-shadow-color: Theme.shadow;
    animate transform-scale { duration: Theme.focus-duration; easing: ease-out; }
}
```

### ❌ Don't Do This

```slint
Rectangle {
    background: #1f5fbf;          // colour literal: use Theme
    border-radius: 12px;          // length literal: use Theme
    font-size: root.height * 0.03; // ad-hoc scale: Theme already scales
}
```

## Decision Framework

*When rules conflict:*
1. Readability from the couch wins: contrast and size before decoration.
2. One focus look wins over a nicer local variation.
3. Render cost wins over an effect: if the session report shows `avg_render_ms` rising with an effect, drop the effect.

*When facing edge cases:*
- A new kind of element: build it from existing tokens; add a token only when none fits.
- Long names: elide; never shrink the type to fit.

## Exceptions & Waivers

*Valid reasons for exceptions:*
- `theme.slint` itself holds literals by definition.

*Process for exceptions:*
1. Add a one-line comment at the exception naming the rule and the reason.
2. Record it in the progress log.

## Quality Gates

- *Automated checks:* these three commands return nothing. The first ignores `//` comment lines, where colour names appear in prose.

  ```bash
  rg -nP '#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsva?)\s*\(|(?<!-)\b(?:white|black|red|green|blue|gr[ae]y|yellow|orange|purple|pink|cyan|magenta)\b(?!-)' ui --glob '*.slint' --glob '!theme.slint' | grep -vP '^\S+:\d+:\s*//'
  rg -nP '(?<![\w.#-])(?!(?:0|1)px\b)\d+(?:\.\d+)?(?:px|phx|rem|pt|mm|cm|in)\b' ui --glob '*.slint' --glob '!theme.slint'
  rg -nP '(?<![\w.#-])\d+(?:\.\d+)?m?s\b|font-weight\s*:\s*\d' ui --glob '*.slint' --glob '!theme.slint'
  ```

- *Code review focus:* literals outside `theme.slint`; a focus look that differs from RULE-003; blur, gradients or images over video; text that can overflow.
- *Testing requirements:* the look is checked against `docs/design/` on the Legion Go 2 at 1920×1200, and at 1280×800 and 1920×1080 on a device with that screen or in Gamescope at that output size (for example `gamescope -W 1280 -H 800`). Display data prepared by the core (labels, tint index, episode numbers) is unit-tested like any other core logic.

## Related Rules

- rules/ui.md - controls, focus behaviour and layout rules this look sits on
- rules/platform.md - femtovg on winit, and the render-cost budget
- rules/architecture.md - `.slint` files hold presentation only

## References

- `ui/theme.slint` - the tokens
- `docs/design/` - mockups of every screen at 1280×800; the text and tokens win where they disagree
- [Apple Human Interface Guidelines: tvOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-tvos) - the focus-and-lift model this look follows
- [Inter](https://rsms.me/inter/) - the typeface, SIL Open Font License (`ui/fonts/LICENSE-Inter.txt`)

---

## TL;DR

*Key Principles:*
- Monochrome frame; colour comes from content.
- One focus look: lift, scale, white; the skip hint is white only for the time left in its segment (RULE-003).
- Everything scales from the window's height.

*Critical Rules:*
- Must take every visual value from `Theme`
- Must use the one focus look
- Must draw overlays as solid `Theme.overlay`, never blurred, except the skip hint
- Must use Inter, never Apple's fonts

*Quick Decision Guide:*
When in doubt: does it read from the couch, and is the value in `Theme`?
