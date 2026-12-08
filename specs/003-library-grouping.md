---
id: "003"
title: "Library Grouping"
status: draft
created: 2026-12-08
amends: ["001"]
---

# 003: Library Grouping

Dec 8, 2026 · @Marco Vermeulen

## Summary

Shuriken stops thinking in files and starts thinking in shows. After a scan, the core groups the
videos into series and seasons from their folders, reads an episode number from each file name,
and prepares the labels the new interface shows: episode titles, meta lines and a tint for each
series.

This spec is core only. Nothing on screen changes: the flat list of 001 stays until
`specs/004-browse-screen.md` replaces it, and `specs/005-playback-overlays.md` uses the episode
labels in the OSD. Both depend on this spec.

It replaces the out-of-scope item "series grouping or episode parsing" of
`specs/001-steel-thread.md`.

## Scope

**In scope**

- Grouping the scanned videos into series, seasons and episodes.
- Reading an episode number from a file name.
- The display data derived from the grouping: episode titles and overlines, meta lines, and a
  series' tint index.
- `App` building the grouped library when a scan finishes, and exposing it read-only.

**Out of scope**

- Any change to what is drawn. The 001 list, its focus and its controls stay as they are.
- Artwork, online metadata, episode titles from the file's tags, and durations (see Decisions).
- Watch progress or marking episodes watched.
- Parsing series or season names out of file names.

## Functional requirements

All of this lives in `library` or `app`, without Slint, mpv or gamepad types
(`rules/architecture.md`, RULE-004), and is tested from fixture folders (`rules/testing.md`,
RULE-003).

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Series | Each folder directly inside the media folder that holds at least one video, at any depth, is a series, named after the folder. A video directly inside the media folder is a series of its own, named after its file name without the extension. |
| FR-2 | Seasons | Inside a series folder, each subfolder that holds at least one video, at any depth, is a season, named after the subfolder. Videos directly inside the series folder form one more season, named `Episodes`. Videos deeper inside a season's folder belong to that season. A video that is a series of its own (FR-1) has one season, named `Episodes`. |
| FR-3 | Order | Series and seasons are sorted in natural order: ignoring case, and comparing runs of digits by their numeric value, so `Season 9` comes before `Season 10`. The `Episodes` season comes before the named seasons. Episodes are sorted by file name within their season, in the same order. |
| FR-4 | Episode number | An episode's number is read from its file name without the extension, ignoring case, after removing every bracketed group (`[...]` and `(...)`). The first of these forms that matches gives the number: `S<digits>E<digits>` (the second number); `E` or `EP` followed directly by digits, as a whole word; ` - ` followed by digits, optionally followed by `v` and one digit, ending at a word boundary. A run of more than four digits never matches. `[SubsPlease] Frieren - 05 (1080p) [ABCD1234].mkv` is 5; `Show (2019) - 03.mkv` is 3. |
| FR-5 | Episode label | An episode with a number has the title `Episode <n>`, without leading zeros, and the overline `EP <nn>`, with at least two digits. An episode without a number has its file name without the extension as its title, and no overline. |
| FR-6 | Meta | A series has a meta line, `<s> seasons · <e> episodes` when it has more than one season and `<e> episodes` otherwise, and a short meta, `<s> seasons` when it has more than one season and `<e> episodes` otherwise. `1 season` and `1 episode` are singular. An episode's meta line is its file size, in the format the 001 list uses (`1.4 GB`: 1024-based units from B to TB, one decimal from KB up), from the same formatter. |
| FR-7 | Tint | A series' tint index is the 32-bit FNV-1a hash of its name's UTF-8 bytes, modulo 8 (the length of `Theme.series-tints`). The UI turns the index into a colour; the core never holds a colour. |
| FR-8 | App | When a scan finishes, `App` builds the grouped library from the same videos the 001 list shows, and exposes it read-only. Grouping never touches the file system: it works from the scanned paths alone. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| Only loose videos in the media folder | Each is a series of one, with one `Episodes` season holding that video. |
| A series folder with no subfolders | One season, `Episodes`. |
| A series folder with videos both loose and in subfolders | An `Episodes` season first, then the named seasons. |
| A season folder nested several levels deep (`Show/Season 1/Disc 2/x.mkv`) | The video belongs to `Season 1`. |
| A file name with several number forms | The first form in FR-4's order wins: `Show S02E03 - 07.mkv` is 3. |
| A file name with only a year or a resolution | No number: brackets remove `(2019)` and `[1080p]`, and a bare `1080p` matches no form. |
| An empty scan | An empty library; no series. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Startup | 001 NFR-6 still holds with grouping included: `list_ready_ms` under 1000 for a 500-file folder. |

## Changes to other documents

Made in the same change as the implementation, so the documents never disagree with the code on
`main`:

- **`specs/001-steel-thread.md`:** mark the out-of-scope item "Posters, metadata, series grouping
  or episode parsing" as replaced, for grouping and episode parsing, by this spec.
- **`rules/architecture.md`:** amend RULE-001's module list, and the RULE-004 check, if grouping
  gets its own module.

## Acceptance criteria

**Automated** (`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`)

- FR-1 to FR-3 are tested from fixture folders: a series with seasons, a series without, loose
  videos at the root and inside a series, a season nested several levels deep, and natural order
  of series, seasons and episodes.
- FR-4 has a test for each form, for bracketed groups, years, resolutions and a five-digit run,
  and a property test that a number from 0 to 9999 written into each form is read back
  (`rules/testing.md`, RULE-201).
- FR-5 and FR-6 have tests, including the singular forms and a file without a number.
- FR-7 has a test with a fixed name whose index is known, and a test that the index is below 8.
- FR-8 has a test through `App` that a finished scan yields the grouped library, and every row of
  Errors and edge cases has a test.

**On a device:** nothing to check; this spec changes nothing on screen.

## Decisions

- **Folders, not names, make series.** Grouping by folder is predictable and needs no guessing.
  Confirmed by the owner: the library is one folder per series, with a subfolder per season.
- **Size instead of duration.** A duration needs mpv to open every file, which would slow the scan
  past NFR-1. Confirmed by the owner. The episode's meta line becomes a running time when metadata
  arrives.
- **Labels in the core.** Titles and meta lines are text the UI shows, but deciding them is logic,
  so they are built and tested in the core (`rules/design.md`, Quality Gates), and the UI only
  places them.
