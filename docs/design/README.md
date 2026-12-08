# Design reference

Mockups of Shuriken's interface at the 1280×800 reference size (Legion Go 2), set in Inter from
`ui/fonts/`. They show what `specs/004-browse-screen.md` and `specs/005-playback-overlays.md`
describe, with the labels of `specs/003-library-grouping.md`, and what `rules/design.md` governs.

**The text wins.** Where a picture and the spec, the rules or `ui/theme.slint` disagree, follow
the text and the tokens. Never measure pixels or pick colours off these images: take every value
from `Theme`.

| Screen | File | Shows |
| --- | --- | --- |
| Browse, series focused | ![](browse-series.png) | Header, series row with the focused tile (ring, scale, shadow), selected series, season pills, first row of episodes, hint bar. Spec 004, Layout and FR-12. |
| Browse, episode focused | ![](browse-episodes.png) | The screen scrolled down: series row off screen, name and pills on one line, episode grid with a focused card (white fill), position and hints. Spec 004, Layout and FR-1 to FR-8. |
| Paused OSD | ![](playback-paused.png) | Back button, paused glyph and the bottom panel: heading, track chips, scrubber, hints. The background stands in for video. Spec 005, FR-1 to FR-9. |
| Info panel | ![](playback-info.png) | Heading and label and value rows in an overlay panel top-right, with X and Y hints, during playback. Spec 005, FR-10 to FR-12. |
| Tokens | ![](tokens.png) | Colours, type roles, radii and the focused, active and idle states. `rules/design.md` and `ui/theme.slint`. |

## Updating

The owner keeps the editable source in a design canvas. Export new images only when the design
changes, at 1280×800 with Inter, optimised (for example with `oxipng -o 4 --strip all`), and
replace the files in place under the same names.
