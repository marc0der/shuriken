# Code Quality

How Shuriken's source stays easy to read and change as features land: the lints that guard it,
how large a file may grow, and the shape of state, numbers, visibility and test code. It sits
between `rules/rust.md` (the language) and `rules/architecture.md` (where code belongs).

## Context

*Applies to:* all Rust code in `src/`, `tests/` and `xtask/`
*Level:* Tactical
*Audience:* Developers and coding agents

## Core Principles

1. *Tools hold the line:* a tool checks every limit it can; review covers only what no tool sees.
2. *Debt is listed and only shrinks:* existing breaches are marked where they are and counted in
   one baseline. A change may shorten the list, never lengthen it.
3. *Types carry meaning:* which states can occur, what unit a number holds and who may call what
   live in the types, not in comments.
4. *Tidy apart from features:* a refactor gets a commit of its own, never mixed with new behaviour.

## Rules

### Must Have (Critical)

- *RULE-001:* The root `Cargo.toml` holds a `[workspace.lints]` table, and both packages,
  `shuriken` and `xtask`, opt in with `[lints] workspace = true`. Beyond Clippy's defaults it sets
  these to `warn`, which the verification command's `-D warnings` turns into errors. Thresholds go
  in `clippy.toml` at the root, defaults included, so one file states every limit.

  | Lint | Threshold in `clippy.toml` | Guards |
  |---|---|---|
  | `cast_possible_truncation`, `cast_possible_wrap`, `cast_sign_loss`, `cast_precision_loss` | | RULE-003 |
  | `struct_excessive_bools`, `fn_params_excessive_bools` | `max-struct-bools = 3`, `max-fn-params-bools = 3` | RULE-004 |
  | `too_many_lines` | `too-many-lines-threshold = 80` | short functions |
  | `too_many_arguments` | `too-many-arguments-threshold = 5` | short parameter lists |
  | `cognitive_complexity` | `cognitive-complexity-threshold = 25` | shallow branching |
  | `needless_pass_by_value`, `unnecessary_wraps`, `redundant_clone` | | honest signatures |
  | `too_long_first_doc_paragraph` | | RULE-107 |
  | `unreachable_pub` (rustc, under `[workspace.lints.rust]`) | | RULE-102 |

- *RULE-002:* When a lint joins the table, each existing breach gets
  `#[expect(<lint>, reason = "debt: <what fixing it takes>")]` on the smallest item that
  holds it (`rules/rust.md`, RULE-005). Only the change that turns a lint on adds `debt:` markers.
  A change that touches an item with one fixes it when the fix fits in the change.
- *RULE-003:* No `as` between numeric types that can truncate, wrap, lose the sign or lose
  precision. Use `From` when the conversion is lossless, `TryFrom` with the error handled when it
  can fail, or a named helper that says how it rounds and clamps, as `whole_seconds` in `app` does.
  Such a helper is the one place its unit's lossy `as` lives. *Why:* `as` truncates and saturates
  without a word, so a NaN position or a negative chapter start silently becomes 0.
- *RULE-004:* A value with phases is an enum with one variant per phase, each holding only the
  data that phase has. Never encode phases as `bool`s and `Option`s that must agree with each other.
  *Why:* `Playback` holds 8 `bool`s and 10 `Option`s, and which combinations can occur is written
  only in their comments.
- *RULE-005:* A file's production code, every line above its `#[cfg(test)] mod tests` (or the
  whole file when its tests live elsewhere), stays at or under 500 lines. `cargo xtask hygiene`
  counts every `.rs` file under `src/` and `xtask/src/` but the test-only `tests.rs` and
  `test_support.rs`, and fails for a file over the limit unless `xtask/hygiene-baseline.txt` lists
  it with exactly its current count. Never raise a count or add a file to the baseline; a count
  falls as its file shrinks, and its line goes once the file is under the limit. *Why:* six files
  hold 530 to 1,300 lines of production code each, and features keep landing in them.

### Should Have (Important)

- *RULE-101:* Before adding to a file in the baseline, or pushing a file past the limit, split it,
  by concern (`rules/architecture.md`, RULE-201), in a commit that changes no behaviour and no
  test's assertions. Splitting by line count alone (`browse_2.rs`) is not a split.
- *RULE-102:* Every item starts private. Widen it only as far as its callers need: `pub(super)` for
  the parent module, `pub(crate)` for the rest of the library, `pub` only for what another crate
  uses (`main.rs`, `tests/` or `xtask`).
- *RULE-103:* A struct with more than 12 fields groups them by concern into smaller structs, each
  with the methods that keep it consistent. *Why:* `App`, `Playback` and `main.rs`'s `Shell` hold 21
  or 22 fields each; `App`'s mix the skip hint, subtitles, overlays and progress.
- *RULE-104:* A fixture, fake or helper that tests in more than one module use lives in a
  `#[cfg(test)]` test-support module of their nearest common parent (`src/app/test_support.rs`,
  `src/test_support.rs`), or in `tests/common/` and `tests/ui/harness.rs` for integration and UI
  tests. A test never imports from another module's `tests`.
- *RULE-105:* When a file's `mod tests` passes 500 lines, it moves to a file of its own, declared
  `#[cfg(test)] mod tests;` (`src/app/browse/tests.rs` for `src/app/browse.rs`). A
  test file that passes 1,500 lines splits into sub-modules by the behaviour they cover.
- *RULE-106:* The third copy of the same logic, or of the same test setup, is extracted into one
  function before it lands. Two copies may stay. Code that looks alike but changes for different
  reasons is not a copy.
- *RULE-107:* A comment that cites a spec names the file and the clause, as rules are cited:
  `specs/019-skip-hints.md, FR-20`, never a bare `FR-20`, which every spec has. It says why the
  code does what it does and leaves the requirement's wording to the spec. A doc comment's first
  paragraph is one sentence; detail follows after a blank `///` line.

### Could Have (Preferred)

- *RULE-201:* A quantity with a unit that crosses a module boundary gets a type of its own, such
  as `Seconds(f64)` for media time or `Px(f32)` for physical pixels, with `Duration` for time
  wherever it fits. Conversions between units are `From` impls or named methods, the only places
  RULE-003's casts live.

## Patterns & Anti-Patterns

### ✅ Do This

```rust
// One lossy cast, in the helper that owns it, saying how it rounds
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss,
         reason = "finite and non-negative; rounds down, saturates at u32::MAX")]
fn whole_seconds(seconds: f64) -> Option<u32> {
    (seconds.is_finite() && seconds >= 0.0).then_some(seconds as u32)
}

// Phases as one enum (a sketch): each state is a variant, none can disagree
enum Osd { Hidden, Playing, Paused, PausedIdle }
```

### ❌ Don't Do This

```rust
start: segment.start as u32,                    // NaN or negative becomes 0 without a word
playing_osd: bool, idle_hidden: bool,           // flags whose valid combinations live in comments
app.set_tracks(osd::tests::japanese_tracks());  // a fixture borrowed from another module's tests
/// The FR-19 playback keys in order            // FR-19 of which spec?
```

## Decision Framework

*When rules conflict:*
1. `rules/architecture.md` wins: a split never moves logic out of the testable core, nor `unsafe`
   out of `video` and `player`.
2. Readability wins over a count: never cram lines, shorten names or drop comments to pass a limit.
   Split the code instead.

*When facing edge cases:*
- A new lint joins the table when a real bug or review finding shows its worth, with its debt
  marked in the same change (RULE-002). The `pedantic`, `nursery` and `restriction` groups stay off
  as a whole: on this code `pedantic` and `nursery` alone raise about 370 warnings, mostly churn as
  `missing_const_for_fn`, `suboptimal_flops` and `use_self`, and `redundant_pub_crate` contradicts
  `unreachable_pub`.
- Unsure whether two bools are phases or independent facts? Ask whether every combination of them
  can occur. If not, they are phases (RULE-004).

## Exceptions & Waivers

*Valid reasons for exceptions:*
- Independent facts read from outside may stay `bool`s, such as a track's `default`, `forced`,
  `external` and `hearing_impaired` flags from mpv, or the yes/no fields of a report line.
- A test that walks a spec's table row by row (`states_match_the_spec_table`) may pass
  `too_many_lines`.
- An urgent fix may raise a count in the baseline with the owner's approval; the next change to
  that file splits it.
- Until the lint table and `cargo xtask hygiene` exist, RULE-001, RULE-002 and RULE-005 are checked
  by review.

*Process for exceptions:*
1. Put the reason on the item, in `#[expect(..., reason = "...")]`. A debt marker's reason starts
   with `debt:`; any other reason says why the code is right as it is.
2. Mention the exception in the progress log.

## Quality Gates

- *Automated checks:* Clippy in the verification command enforces the table, and fails on an
  `#[expect]` whose lint no longer fires (`unfulfilled_lint_expectations`), so fixed debt drops
  its marker. `cargo xtask hygiene` enforces RULE-005, runs the `rg` checks that the Quality Gates
  of the other rules list, and joins the verification command when it exists. `rg -c 'reason = "debt:' src tests xtask` and `xtask/hygiene-baseline.txt` list the
  debt; both only shrink.
- *Code review focus:* a raised count or a new file in the baseline; a `debt:` marker added outside
  the change that turned its lint on; flags or `Option`s that must agree; `pub` wider than its
  callers; a fixture imported from another module's `tests`; a bare FR id; a refactor and a
  behaviour change in one commit.
- *Testing requirements:* `cargo xtask hygiene`'s counting and baseline check have tests, as the
  other `xtask` commands do. A refactor leaves every test's assertions as they were.

## Related Rules

- rules/rust.md - language conventions, and how a lint is silenced (RULE-005)
- rules/architecture.md - where code belongs, and when a module becomes a folder (RULE-201)
- rules/testing.md - what tests cover, and where unit tests live (RULE-101)
- rules/specs.md - the specs and clause ids that comments cite

## References

- [Clippy lints](https://rust-lang.github.io/rust-clippy/master/index.html) - every lint and its group
- [Clippy configuration](https://doc.rust-lang.org/clippy/lint_configuration.html) - the `clippy.toml` thresholds
- [The `[lints]` section](https://doc.rust-lang.org/cargo/reference/manifest.html#the-lints-section) - workspace lint tables

---

## TL;DR

*Key Principles:*
- Tools check every limit they can; review covers the rest.
- Debt is marked where it is and only shrinks.
- Types say which states, units and callers are possible.

*Critical Rules:*
- Must keep the lint table on and mark existing breaches `debt:`
- Must not use a lossy `as` outside a named conversion helper
- Must model phases as enums, not agreeing flags
- Must keep a file's production code at or under 500 lines, or shrinking in the baseline

*Quick Decision Guide:*
When in doubt: split it, type it, and put the tidy-up in its own commit.
