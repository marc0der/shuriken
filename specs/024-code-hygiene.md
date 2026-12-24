---
id: "024"
title: "Code Hygiene"
status: implemented
created: 2026-12-23
---

# 024: Code Hygiene

Dec 23, 2026 · @Marco Vermeulen

## Summary

`rules/code-quality.md` states limits that no tool checks yet, and waives its RULE-001, RULE-002
and RULE-005 until the tools exist. This spec builds them: the lint table of RULE-001 with its
thresholds, a marker on every breach today's code holds (RULE-002), and `cargo xtask hygiene`,
which checks each file's size against a baseline (RULE-005) and runs the `rg` checks that the
Quality Gates of the other rules list. The verification command runs it, and the waiver goes.

Nothing a user sees, hears or finds in the session report changes. The debt is marked, not paid.

This spec overrides nothing, and needs no other spec implemented first.

## Scope

**In scope**

- The lint table, `clippy.toml`, and the fixes and markers that turning the table on needs (FR-1
  to FR-5).
- `cargo xtask hygiene`, its baseline and its tests (FR-6 to FR-10).
- The verification command in `AGENTS.md` (FR-11).

**Out of scope**

- Paying any debt: no split, new type, phase enum or signature change beyond the fixes of FR-2
  and FR-5.
- Running `cargo xtask hygiene` in CI (Decisions, 'Not in CI').
- Any lint outside RULE-001's table.

## Terms

- **Breach:** a place in today's code where a lint of RULE-001's table fires.
- **Debt marker:** `#[expect(<lint>, reason = "debt: <what fixing it takes>")]` (RULE-002).
- **Production lines:** the lines RULE-005 counts in a file (FR-7).
- **Baseline:** `xtask/hygiene-baseline.txt`.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Lint table | The root `Cargo.toml` holds RULE-001's lints, each at `warn`: `unreachable_pub` under `[workspace.lints.rust]`, the rest under `[workspace.lints.clippy]`. `shuriken` and `xtask` both opt in with `[lints] workspace = true`. `clippy.toml` at the root holds RULE-001's four thresholds and nothing else. |
| FR-2 | Fixes | A breach whose fix `cargo clippy --fix` applies on its own is fixed by it, not marked. Today these are the breaches of `unreachable_pub` and `redundant_clone`. |
| FR-3 | Markers | Every other breach gets a debt marker on the smallest item that holds it: a function, method, constant, static, struct, enum or impl. No marker goes on a module, a file or the crate, and no `#[allow]` is added. The reason names the fix, such as `TryFrom` with its error handled, a split, or an enum of phases. |
| FR-4 | Exceptions | A breach that the Exceptions & Waivers of `rules/code-quality.md` allow gets an `#[expect]` whose reason says why the code is right, without `debt:`. These are the bools of a track's flags from mpv, the yes/no fields of the `platform:` report line, the facts a Layer A test reads from Slint's item tree, a test that walks a spec's table row by row, and RULE-003's own named helper, `whole_seconds`. |
| FR-5 | No item to mark | Code Slint generates holds `pub` items in its own modules and takes no attribute. It sits in a module of its own, whose `#[expect(unreachable_pub)]` says Slint generates it: the one lint silenced on a module. A module's `//!` doc that breaks `too_long_first_doc_paragraph` is fixed: its first paragraph becomes one sentence of at most 200 characters, the most the lint allows, and the rest follows a blank `//!` line. |
| FR-6 | Command | `cargo xtask hygiene` checks the size of each file (FR-7, FR-8) and runs the searches (FR-9), and reports every failure of both. A case of Errors and edge cases that exits 1 ends the command at once: it reports that error alone. It takes no arguments. With any, it prints the usage and exits 2, as the other commands do. |
| FR-7 | Count | It counts every `.rs` file below `src/` and `xtask/src/` but `tests.rs`, `test_support.rs` and any file below a folder named `tests`. A file's tests module is a line `mod tests {`, with or without a visibility such as `pub(crate)`, directly after a line `#[cfg(test)]`, both at the start of their lines. Its production lines are the lines above that `#[cfg(test)]`. A file without such a module, one that declares `mod tests;` included, counts all its lines. |
| FR-8 | Baseline | The baseline holds `#` comment lines, which may stand on any line, and one line for each listed file: its path from the repository root, a space, and its count. The command fails for a file of over 500 production lines that the baseline does not list, for a listed file whose count is not exactly its listed count, for a listed file of 500 production lines or fewer, and for a listed file that does not exist. The committed baseline lists every file over the limit, with its count once FR-1 to FR-5 are in place. |
| FR-9 | Searches | From the repository root, it runs the `rg` commands that the Quality Gates of `rules/architecture.md`, `rules/platform.md`, `rules/design.md` and `rules/specs.md` list, with their patterns, flags and paths. It judges each by the result its rule states. The architecture search finds nothing. The platform search finds both `BLOCK_FOR_TARGET_TIME` and `ADVANCED_CONTROL`. The three design searches find nothing, the first ignoring lines whose text starts with `//`. The specs search counts three matches, all in `specs/001-steel-thread.md`. A path that ends in `*` stands for the entries of its folder whose names begin with the text before the `*`, as the shell expands it. |
| FR-10 | Report | It writes each failure to standard error, starting a new line with `hygiene: ` and then the failure. A size failure names the file, its count, and the listed count or the limit. A search failure names the rule file and what `rg` printed, or what it did not find. The command exits 0 when nothing fails and 1 otherwise. |
| FR-11 | Verification | The verification command in `AGENTS.md` ends with `&& cargo xtask hygiene`. `shell.nix` provides `rg`. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| `rg` is missing | The command exits 1, naming `rg` and `shell.nix`. |
| `rg` ends with an error, such as a path that does not exist | The command exits 1, naming the rule and what `rg` wrote to standard error. |
| A path ending in `*` matches nothing | It goes to `rg` as written, as the shell passes it, and `rg` ends with an error. |
| The baseline is missing or unreadable, or a counted file is not UTF-8 | The command exits 1, naming the file. |
| A baseline line is not a path, a space and a number, or names a file twice | The command exits 1, naming the line's number. |
| A listed file shrinks but stays over 500 lines | The command fails until the baseline's count is lowered to match. |

## Tests

`cargo xtask hygiene`'s count, its baseline check, the expansion of its paths and its judgement of
each search's output have tests, in temporary folders, as the other `xtask` commands do. Every
existing test keeps its assertions.

## Changes to other documents

Made in the same change as the implementation:

- **`AGENTS.md`, Verify:** the verification command ends with `&& cargo xtask hygiene`, and the
  paragraph on `shell.nix` says it provides `rg`, which `cargo xtask hygiene` runs.
- **`rules/code-quality.md`, Exceptions & Waivers:** the waiver 'Until the lint table and
  `cargo xtask hygiene` exist, ...' is removed.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings &&
cargo test --workspace && cargo xtask ui-check && cargo xtask hygiene`)

- The command passes.
- `rg -c 'reason = "debt:' src tests xtask` lists every debt marker, and the baseline lists seven
  files: `xtask/src/run.rs`, `src/player.rs`, `src/app.rs`, `src/main.rs`, `src/app/browse.rs`,
  `src/diag.rs` and `src/video.rs`.
- `rg -n '#!?\[allow|#!\[expect' src tests xtask` finds nothing.

**On a device** (verified by the owner)

- `src/video.rs`, `src/player.rs` and `src/platform.rs` gain attributes and doc lines only. A
  session on the Legion Go 2 still reports, during 1080p playback, `hwdec=vaapi`, 0 dropped
  frames, `ui_ticks/s` of at least 100 and `avg_render_ms` under 2 (`rules/platform.md`, Quality
  Gates).

## Decisions

- **Fix what Clippy fixes.** RULE-002 fixes, rather than marks, a breach whose fix Clippy applies
  on its own. `cargo clippy --fix` applies the suggestions of `unreachable_pub` and
  `redundant_clone`. It applies none of the other lints' suggestions, which need a person's
  judgement (plan, 23 Dec 2026).
- **Generated code in a module of its own.** rustc ignores a lint attribute on a macro call such
  as `slint::include_modules!()`, and Slint has no setting for the visibility of what it
  generates. Chosen over silencing `unreachable_pub` on the whole `ui` module, and over leaving the
  lint out of the table (plan, 23 Dec 2026).
- **Module docs fixed, not marked.** Six `//!` docs in `xtask/src` break
  `too_long_first_doc_paragraph`, and the smallest item that holds each is its module, which takes
  no marker (FR-3). Cutting a doc's first paragraph changes no code. The lint counts the first
  paragraph's characters, so a single sentence over 200 characters still breaks it, and five of the
  six need a shorter first sentence, not only a split (plan, 23 Dec 2026).
- **Exceptions are not debt.** The rule's Exceptions & Waivers allow mpv's track flags, the yes/no
  fields of a report line and the tests that walk a spec's table. A `debt:` marker on them would
  ask later work to remove what the rule allows. The facts a Layer A test reads from Slint's item
  tree are of the same kind as mpv's track flags. The overlay flags a Layer A test reads from `App`
  mirror its phase flags, so they stay debt (plan, 23 Dec 2026).
- **`rg` runs as a tool.** The searches run the rules' own `rg` commands, as Layer B runs
  `ffmpeg`. A regex crate would need a reason under `rules/rust.md`, RULE-106, and could match
  differently from the commands the rules give. The design search's `grep -vP` step becomes the
  same filter inside the command, so it needs no `grep` with PCRE (plan, 23 Dec 2026).
- **The specs search counts matches.** One of the three waived notes in 001 spans two lines, so
  `rg -n` prints four lines for three notes. Counting matches checks 'only the three waived lines'
  exactly (plan, 23 Dec 2026).
- **Not in CI.** This spec adds `cargo xtask hygiene` to the verification command only, and CI's
  Check job stays as it is. Assumption: a later change adds it to CI if the owner wants it there
  (plan, 23 Dec 2026).
