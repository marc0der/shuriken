---
id: "017"
title: "OSD Timeout"
status: implemented
created: 2026-12-20
amends: ["012"]
---

# 017: OSD Timeout

Dec 20, 2026 · @Marco Vermeulen

## Summary

The playing OSD stays up for 5 s instead of 3 s. On a device, 3 s felt too quick: the panel went
while you were still reading it. Everything else about the playing OSD stays as 012 defines it.

It needs `specs/012-natural-controls.md` implemented first.

This amends the term **OSD timeout** of `specs/012-natural-controls.md` (Terms), whose 3 s
becomes 5 s while input stays as 006 FR-15 defines it, and replaces its decision '3 s'. It amends
the In scope item 'The bottom panel while playing', FR-3, FR-4, the edge case 'A volume press
while the playing OSD shows' and the acceptance criteria of 012: wherever they say 3 s, the time
is now 5 s (FR-1).

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Timeout | The OSD timeout is 5 s without input while the playing OSD shows. Every input while it shows starts the 5 s again, as 012 FR-3 and FR-4 define it. |

## Changes to other documents

- **`rules/ui.md`, Core Principles 3:** 'A or a seek shows the bottom panel for 3 s' becomes 'A or
  a seek shows the bottom panel for 5 s'.

## Acceptance criteria

**Automated** (the full verification command)

- 012's automated criteria for the playing OSD pass with 5 s in place of 3 s: the OSD shown by A,
  a seek or a resume hides 5 s after the last input and not before, and every input while it
  shows starts the 5 s again.

**On a device** (verified by the owner)

- On the Legion Go 2, A during an episode shows the bottom panel, and it hides about 5 s later.

## Decisions

- **5 s.** Replaces 012's decision '3 s'. 5 s was among the owner's choices of 3, 5 or 8 s in 012,
  and B still hides the panel at once for anyone who wants it gone sooner (owner, 20 Dec 2026).
