---
id: "016"
title: "Demo Library"
status: implemented
created: 2026-12-19
---

# 016: Demo Library

Dec 19, 2026 · @Marco Vermeulen

## Summary

The owner can try Shuriken on a laptop with a library that looks like the one the tests browse,
and in which every file plays. Today the test library of `specs/003-ui-test-harness.md` exists
only inside a test run, and its files are empty, so nothing in it plays but the one clip Layer B
installs (`specs/006-playback-overlays.md`).

Two new commands:

- **`cargo xtask demo-library`** builds the demo library in `~/Videos/Demo`: every file of the
  test library's list, at the same path and the same size, each one a short video that plays.
- **`cargo xtask demo`** starts Shuriken on the demo library, with its own data folder, so watch
  progress and the session report of a demo never mix with the owner's own.

This spec overrides nothing. It reads the test library's list of 003 FR-2 and FR-3 and leaves it,
and both test layers, as they are.

## Scope

**In scope**

- Building the demo library from the test library's list, and building it again after a change
  to that list or an interrupted run (FR-1 to FR-7).
- Starting Shuriken on the demo library with a data folder of its own (FR-8 to FR-10).

**Out of scope**

- Any change to Shuriken itself, to the test library's list, or to Layer A or Layer B.
- Removing the demo library. The owner deletes `~/Videos/Demo` by hand.
- Removing files that a later list no longer names. They stay until the owner deletes them.
- Copying the demo library to a device, or running it inside Gamescope or the Flatpak.
- Any real media. Every picture and sound is generated (`rules/testing.md`, RULE-003).

## Terms

- **Test library's list:** the fixed list of files, with their paths and sizes, that 003's
  generator builds the test library from (003 FR-2 and FR-3).
- **Demo library:** the folder `cargo xtask demo-library` builds, `~/Videos/Demo` unless the
  command names another.
- **Demo data folder:** the folder Shuriken keeps its watch progress, session report and mpv log
  in while `cargo xtask demo` runs it, below the repository's `target/` folder.
- **Film:** for this spec's lengths only, a file of the list at the top of the folder, or in a
  folder whose name ends in a year in brackets, such as `Spirited Away (2001)`. Every other file
  is an **episode**. Shuriken itself treats only a folder named `Movies` as films (`specs/007-watch-progress.md`, FR-14), and the list holds none.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Build | `cargo xtask demo-library [<folder>]` builds the demo library in `<folder>`, or in `~/Videos/Demo` when no folder is named, creating the folder and its parents. It holds one file for each entry of the test library's list, at the same path below the folder. |
| FR-2 | Playable | Every file of the demo library plays in Shuriken from start to end: it has a picture, one audio track and one subtitle track. |
| FR-3 | Picture | The picture is 1280×720 at 24 frames a second, in H.264. It shows the time played, in hours, minutes, seconds and milliseconds, large and centred, and a square that moves across the lower part of the picture, so a seek, a resume point and an uneven frame rate are easy to see. |
| FR-4 | Sound | The audio track is tagged Japanese. It is silent but for a short beep at every whole ten seconds of the time played, so sound and its sync with the picture can be checked. |
| FR-5 | Subtitles | The subtitle track is tagged English, titled `Full Subtitles` and the default. One cue shows the file's name, without its extension, for the whole file, in a font that draws Japanese. |
| FR-6 | Length and size | An episode lasts 3 minutes and a film 5 minutes. Each file has the size the list gives it, while taking little more disk than its video needs, so Shuriken shows the same sizes as for the test library. |
| FR-7 | Build again | Run again on the same folder, the command keeps each file that already has its listed size and makes only the others: files missing after a change to the list or an interrupted run, and files of the wrong size. It never changes, moves or deletes a file it did not make. A file counts as made by it when any earlier run wrote it into this folder, whether or not the list still names it. The command keeps that knowledge inside the demo library folder, out of Shuriken's sight, so it survives `cargo clean`, a change to the list and a move of the folder. Its own unfinished files from an interrupted run also count as made by it, and the next run removes them before it builds. |
| FR-8 | Start | `cargo xtask demo [<folder>]` builds Shuriken from the checked-out commit and starts it on the demo library, `~/Videos/Demo` unless the command names another folder, as Shuriken starts on any desktop. The command ends when Shuriken quits, with Shuriken's exit status. |
| FR-9 | Own data | While `cargo xtask demo` runs it, Shuriken keeps its watch progress, session report and mpv log in the demo data folder, never in the owner's own data folder. Watch progress made in one demo shows in the next, until the owner deletes the demo data folder or runs `cargo clean`. |
| FR-10 | Library missing | When the demo library does not exist, `cargo xtask demo` starts nothing and says to run `cargo xtask demo-library` first. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| The folder holds files the command did not make | `cargo xtask demo-library` stops before writing anything, naming the folder and saying it holds files it did not make. A folder holding only what an earlier run made, or nothing, is built in. |
| The folder is the owner's Videos folder itself, or holds it | The same: it holds files the command did not make, so the command stops. |
| `ffmpeg` is missing | `cargo xtask demo-library` stops before writing anything, naming `ffmpeg` and `shell.nix`, as Layer B's check of its tools does. |
| Encoding or writing a file fails | The command stops, naming the file and the error. Files it finished stay; the next run makes the rest (FR-7). No half-written file is left at a listed path. |
| The run is interrupted | As a failed run: finished files stay and the next run makes the rest. |
| The disk fills | As a failed write. |
| `~/Videos/Demo` is inside the owner's Videos folder | Shuriken started without a folder on the owner's library shows `Demo` as one more folder of it, with the demo library's series and films inside. The owner names another folder to both commands to avoid it. |
| Shuriken fails to build | `cargo xtask demo` ends with cargo's error and starts nothing. |
| `cargo xtask demo` runs while another Shuriken uses the demo data folder | Both run; the last to write the watch progress or the session report wins, as for two runs of Shuriken today. |

## Non-functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| NFR-1 | Build time | On the owner's laptop, a first `cargo xtask demo-library` finishes within 5 minutes, and a run that finds every file in place within 10 seconds. |
| NFR-2 | Disk | The demo library takes at most 2 GB of disk, whatever sizes the list gives its files. |
| NFR-3 | Isolation | `cargo test` still needs no display, GPU, gamepad, audio, network or `ffmpeg` (`rules/testing.md`, RULE-001). No test writes to the owner's home folder. |

## Changes to other documents

Made in the same change as the implementation:

- **`AGENTS.md`:** under Verify, a paragraph names `cargo xtask demo-library` and
  `cargo xtask demo`, says they are for the owner to try Shuriken by hand, need `shell.nix`, and
  are no part of the verification command. It says agents never run them unless the owner asks,
  since `demo-library` writes to the owner's home folder.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- Tests, with a stand-in `ffmpeg` and a temporary folder in place of `~/Videos/Demo`, check that
  `demo-library` makes one file for each entry of the list, at its path and listed size; that
  films and episodes get their lengths of FR-6; that a second run makes only missing files and
  files of the wrong size; that a folder holding a file the command did not make stops the run
  before anything is written; and that a missing `ffmpeg` stops it naming `shell.nix`.
- Tests check that `demo` passes the folder to Shuriken, gives it the demo data folder, and
  starts nothing when the folder does not exist.

**By the owner, on the laptop, in `nix-shell`**

- `cargo xtask demo-library` finishes within NFR-1's time, and `du -sh ~/Videos/Demo` prints at
  most 2 GB.
- `cargo xtask demo` shows the series and films of the test library, with their listed sizes.
  An episode and a film each play to their end: the clock counts up, the square moves, a beep
  sounds at each ten seconds, and the subtitle names the file.
- Stopped partway, an episode shows its progress in the next `cargo xtask demo`, and
  `~/.local/share/shuriken/progress.json` is unchanged.

## Decisions

- **Every file plays, short.** The owner tries playback, progress and seeking by hand, which
  empty files cannot show. Lengths of 3 and 5 minutes keep the first build within minutes and
  the library small, and let an episode be watched to its end. Chosen over realistic lengths of
  24 minutes and 1 h 50, which took about 8 minutes to build and 2.5 GB (owner, 19 Dec 2026).
- **`~/Videos/Demo` by default.** Where the owner looks for videos on the laptop. Chosen over a
  folder below `target/`, which `cargo clean` would remove with a slow build. Named `Demo` after
  the commands, over `Test`, which a first implementation used (owner, 19 Dec 2026).
- **Data below `target/`.** A demo never touches the owner's own progress, and `cargo clean`
  resets it. Chosen over the owner's own data folder (owner, 19 Dec 2026).
- **xtask commands, not scripts.** They share the test library's list and Layer B's tools and
  checks, and are tested like the other xtask commands (owner, 19 Dec 2026).
- **The names `demo-library` and `demo`.** Chosen over `test-library` and `run-test-library`, which
  are easy to confuse with the test layers (owner, 19 Dec 2026).
- **Matroska inside every file.** Every file of the demo library is a Matroska file, whatever its
  extension, so each one carries its subtitles with a font that draws Japanese (FR-5), the `.mp4`
  film of the list included. Chosen over an MP4 file for that film, whose text subtitles carry no
  font. Assumption: mpv reads a file by its content, not its extension, and Shuriken lists a file
  by its extension alone (plan, 19 Dec 2026).
