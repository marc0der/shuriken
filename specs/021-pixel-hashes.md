---
id: "021"
title: "Pixel Hashes"
status: implemented
created: 2026-12-22
amends: ["003"]
---

# 021: Pixel Hashes

Dec 22, 2026 · @Marco Vermeulen

## Summary

Layer A compares each render with a reference image kept in the repository. There are 390 of
them today, 10 profiles of 39 states, and most UI specs remake a large share: 019 remade 130 and
added 60. Images make up 122 MB of the 171 MB that has ever entered the repository, and every UI
change adds more. Git is for text that people review, not for binary files that only grow.

From now on, the repository keeps a hash of each render's pixels in place of the image itself. A
render matches when its hash matches, exactly. The images are still there when someone needs to
look: `cargo xtask ui-diff` draws the before and after of every state that changed, with a
difference image, and CI attaches the same images to each pull request that changes a hash.

This works because Layer A draws the same pixels on every machine. A spike on 22 Dec 2026 drew
all 390 states on the development machine and on three GitHub runners with two kinds of
processor: every image had the same pixels. 55 of the PNG files had different bytes, so the hash
is of the pixels, never of the file.

The images already in history stay there. This spec stops the growth; it does not rewrite
history.

It needs `specs/003-ui-test-harness.md` implemented first, which it is.

This spec overrides:

- `specs/003-ui-test-harness.md`: it replaces FR-6 and FR-7 (FR-1 to FR-6 here) and HT-1 (HT-5 to
  HT-8), amends its Decisions, 'Where the harness lives', for where the hashes live (Decisions,
  'Where the hashes live'), and amends its Scope, 'Layer A: off-screen renders, layout checks and
  reference images', for hashes in place of images. Its NFR-2 stands, and this spec rests on it.

## Scope

**In scope**

- Recording, comparing and updating a hash of each Layer A render in place of its image.
- Taking the reference images out of the repository's tree.
- A command that draws the before, after and difference image of each changed state.
- A CI job that attaches the same images to pull requests that change a hash.
- The rules on reviewing a changed render.

**Out of scope**

- Layer B. Its screenshots are evidence and never compared (003, Decisions, 'Layer B is
  evidence'), and they never enter the repository.
- Rewriting history to remove the images already committed (Decisions, 'History stays').
- A tolerance. A render matches exactly or not at all (Decisions, 'Exact, not close').
- Comments on pull requests. CI attaches the images to the run.
- Finding lines that no test draws during `cargo test`. `cargo xtask ui-diff` lists them (FR-9).
- Any change to how a screen looks. Every hash recorded by this change matches the image it
  replaces (Acceptance criteria).

## Terms

- **State:** one Layer A render that is compared: a screen in one state at one profile, named as
  its reference image was named, such as `seasons` at `tv-1080`.
- **Pixel hash:** a hash of a render's width, height and the red, green, blue and alpha values
  of every pixel, row by row from the top left.
- **Hash file:** the file that records the pixel hash of each state of one profile.
- **Base:** the commit a change is compared with: by default, where the branch left `main`.

## Functional requirements

### Hashes

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Hash files | Replaces 003 FR-6, first sentence: the repository holds one hash file per profile. It has one line per state of that profile, the state's name and its pixel hash in lower-case hexadecimal, separated by one space, sorted by name, with no other content. |
| FR-2 | Pixel hash | The pixel hash is SHA-256 over the render's width and height, each as four bytes, most significant first, then every pixel's red, green, blue and alpha bytes, row by row. It never depends on how an image is encoded in a file. |
| FR-3 | Compare | Replaces 003 FR-6, second sentence: a render matches when its pixel hash equals the line of its state, character for character. When it does not, or the state has no line, the test fails and names the profile, the state, the recorded hash and the actual one, writes the render as `<state>.actual.png` under `target/`, and names `cargo xtask ui-diff` as the way to see the difference. |
| FR-4 | Update | Replaces 003 FR-7: with `SHURIKEN_UPDATE_SNAPSHOTS=1`, each test writes the pixel hash of its render to its state's line, adding the line when it is missing, instead of comparing. The lines of states not drawn in that run stay as they were, so a run of some tests updates those tests alone. |
| FR-5 | Parallel | Updating gives the same hash files whether the tests run in parallel or one at a time, and in any order. |
| FR-6 | No images | The repository's tree holds no reference image. No Layer A test reads an image from the repository, and none writes one there. |

### Review

| ID | Area | Requirement |
| --- | --- | --- |
| FR-7 | Command | `cargo xtask ui-diff [<commit>]` draws every state at the base and at the working tree, uncommitted changes included. The base is `<commit>` when given, or else the merge base of `HEAD` and `origin/main`, or of `HEAD` and `main` when there is no `origin/main`. |
| FR-8 | Images | For each state whose pixels differ between the base and the working tree, it writes `<state>.before.png`, `<state>.after.png` and `<state>.diff.png` to `target/ui-diff/<profile>/`, after deleting the previous run's whole `target/ui-diff/`, so no image of an earlier run survives. The difference image is the after image's size: each pixel that differs in any channel is red, each other pixel black. A state drawn only at the base or only at the working tree gets its one image. |
| FR-9 | Summary | It writes `target/ui-diff/summary.md` and prints the same lines. The summary names the base commit and lists, per profile, the states changed, added and removed, with the share of pixels changed in each, and the lines of the working tree's hash files that no state drew, and, listed first, the states whose render at the base differs from the base's recorded hash, under "drawn differently on this machine (003 NFR-2)". An empty list reads `none`. |
| FR-10 | Base before 021 | When the base predates this spec, its committed reference images are its before images, and the command does not draw the base. |
| FR-11 | Isolation | The command never changes the working tree, the index, the branch or another worktree. It draws the base from its own checkout under `target/`, with its own build folder kept between runs so a later run builds only what changed. |
| FR-12 | Evidence | It exits 0 when it has drawn both sides, whatever changed, and non-zero when it cannot: the base does not exist, or does not build, or a test fails while drawing. Its error names the commit and the step that failed. When the list of states drawn differently on this machine (FR-9) is not `none`, its first printed line says this machine does not draw the base as recorded. |
| FR-13 | CI | For each pull request that changes a hash file, CI runs `cargo xtask ui-diff` on GitHub's merge of the pull request into `main`, against that merge commit's first parent, so the images show the pull request's own changes and nothing merged to `main` since it branched, uploads `target/ui-diff/` as the artifact `ui-diff`, kept for 14 days, and adds the summary to the run's summary page. This job fails only when the command does (FR-12). Pull requests that change no hash file skip it. |
| FR-14 | CI failure | When the CI test step fails, CI uploads the `.actual.png` images written by FR-3 as the artifact `ui-actual`, kept for 14 days. |

### Toolchain

| ID | Area | Requirement |
| --- | --- | --- |
| FR-15 | Toolchain | CI and `shell.nix` build and test with one pinned nixpkgs revision. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| A new state, never updated | The test fails: the state has no line (FR-3). Updating adds it (FR-4). |
| A renamed state | The new name fails until updated. The old line stays until removed by hand. `cargo xtask ui-diff` lists the new state as added and the old line as drawn by no state (FR-9). |
| A removed test | Its lines stay until removed by hand, and `cargo xtask ui-diff` lists them (FR-9). |
| A new profile | Its hash file is new. Every state at that profile is added (FR-9). |
| Two tests update states of the same profile at the same moment | Both lines are written, and neither is lost (FR-5). |
| Two branches change neighbouring lines of a hash file | Git reports a conflict. Take either side's file whole, then run `SHURIKEN_UPDATE_SNAPSHOTS=1 cargo test` and review with `cargo xtask ui-diff` (RULE-005). |
| A Slint upgrade, a font change or a new nixpkgs pin moves pixels | Every state changes. `cargo xtask ui-diff` draws them all, and each is reviewed as any other change (`rules/ui-testing.md`, RULE-005). |
| A render that differs on one machine | The machine's test fails with both hashes, and CI uploads the actual image (FR-14). That breaks 003 NFR-2 and is a fault to fix, not a hash to update. |
| `cargo xtask ui-diff` on `main` with no changes | The base is `HEAD`, nothing differs, and the changed, added and removed lists read `none`; the list of lines no state drew shows any lines left on `main` by hand. |
| The base's build folder is stale or broken | The command fails naming the base (FR-12). Deleting `target/ui-diff-base/` starts it afresh. |
| A pull request from a fork | The `ui-diff` job runs as for any pull request. It needs no secret. |
| A screenshot for the metainfo or the docs | Taken from `target/ui-diff/` or `target/ui-evidence/` and linked at a fixed commit, as the metainfo's screenshot is today. History keeps that link working (Decisions, 'History stays'). |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Speed | Layer A takes no longer in `cargo test` than before this spec on the development machine. |
| NFR-2 | Review speed | With both builds warm, `cargo xtask ui-diff` finishes in under 3 minutes on the development machine. |
| NFR-3 | Size | A UI change adds no binary file to the repository. All hash files together stay under 100 KB at 10 profiles. |
| NFR-4 | CI cost | A pull request that changes no hash file takes no longer in CI than before this spec. |

## Tests

These replace 003's HT-1. Like 003's harness tests, they draw small test-only windows, never
Shuriken's screens.

| ID | Layer | Test |
| --- | --- | --- |
| HT-5 | A | A window with one pixel changed by 1 in one colour channel fails the comparison and writes its actual image. The same window unchanged passes. A window one pixel wider with the same pixels otherwise fails. |
| HT-6 | A | A render's pixel hash is the same after it is written as a PNG and read back, and the same when drawn twice. |
| HT-7 | A | Updating a hash file from several threads at once, each writing a different state, gives the same file as writing the states one at a time; a run that updates one state leaves the other lines unchanged (FR-4, FR-5). |
| HT-8 | A | A hash file with a line out of order, a hash of the wrong length, or a line with other content fails to read, naming the file and the line (FR-1). |

## Changes to other documents

- **`rules/ui-testing.md`:**
  - Context, *Applies to:* 'reference images' becomes 'the hash files of Layer A renders'; add
    `cargo xtask ui-diff` to the commands.
  - RULE-005 becomes: 'Never update a pixel hash to make a failing test pass without running
    `cargo xtask ui-diff`, opening the before, after and difference image of every changed state,
    and saying in the progress log why each new render is correct. Never update the hash of a
    state that ui-diff lists as drawn differently on this machine.'
  - RULE-007: 'a reference image' becomes 'a recorded pixel hash'.
  - RULE-103 becomes: 'A render matches its state when its pixel hash equals the recorded one,
    exactly. Layer A draws the same pixels on every machine, so a difference is a change to
    review, never noise to allow.'
  - Don't Do This: the `SHURIKEN_UPDATE_SNAPSHOTS=1 cargo test` line reads `<- hashes replaced
    to silence a failure`.
  - Quality Gates, *Code review focus:* 'reference images changed' becomes 'hash lines changed';
    *Testing requirements:* reviewers also open the `ui-diff` artifact of a pull request that
    changes a hash.
  - TL;DR: 'Must not refresh reference images without looking at the difference' becomes 'Must
    not update a pixel hash without opening its before, after and difference image'.
- **`rules/testing.md`, Related Rules:** 'UI renders, reference images and screenshot evidence'
  becomes 'UI renders, pixel hashes and screenshot evidence'.
- **`AGENTS.md`, UI changes:** add, after the first paragraph: 'When a Layer A comparison fails, or
  before you update a pixel hash, run `cargo xtask ui-diff` and open the images under
  `target/ui-diff/`.'

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings &&
cargo test --workspace && cargo xtask ui-check`)

- HT-5 to HT-8 pass, and every Layer A test of the earlier specs passes against the hash files.
- The FR-2 hash is tested with a known image and its known hash.
- `cargo xtask ui-diff` is tested on a scratch repository: a changed, an added and a removed state
  and a line no state draws each appear in the summary, with their images (FR-8, FR-9), and the
  working tree, index and branch are unchanged afterwards (FR-11).
- FR-10 is tested with a base that holds reference images and no hash files.
- `git ls-files 'tests/snapshots/*.png'` prints nothing (FR-6).
- On a scratch repository, `cargo xtask ui-diff` takes the merge base with `origin/main` when
  `origin/main` is ahead of `main`, with `main` when there is no `origin/main`, and `<commit>`
  when one is given (FR-7). A missing base, a base that does not build, and a failing test each
  exit non-zero, naming the commit and the step (FR-12).

**Once, in the change that brings this spec**

- Before the images are removed, the pixel hash of each of the 390 committed images equals the
  hash recorded for its state. The progress log records the check. No render changes in this
  change.
- `cargo xtask ui-diff` against the commit before the change reports no changed, added or removed
  state, using FR-10.
- A CI run with one hash line edited by hand uploads `ui-actual`, holding that state's actual
  image (FR-14).

**By the owner**

- A pull request that changes a screen shows the `ui-diff` artifact, and its images show the
  change.
- The repository grows by no image on that pull request.

## Decisions

- **Hashes, not images.** The repository keeps what decides whether a test passes, and nothing
  more. An image is needed only while someone reviews a change, and either side of the change can
  draw it again from its commit (owner, 22 Dec 2026).
- **Pixels, not files.** In the spike of 22 Dec 2026, all 390 renders had the same pixels on an
  Intel Core Ultra 7 165U and on GitHub runners with AMD EPYC 9V74 and 9V45 processors, the
  latter two with AVX-512, which the first lacks. They also had the same pixels with one test
  thread and with `target-cpu=native`. 55 of the PNG files the runners wrote had different bytes
  from the committed ones. A hash of the file would fail where nothing changed. The spike did not
  vary the nixpkgs revision on purpose: the development machine used its system's nixpkgs, with
  glibc 2.44, and the runners nixos-unstable of that day, which may or may not have differed.
- **Exact, not close.** 003 NFR-2 asks for the same pixels on every machine, and the spike found
  them. Exact matching also needs one C library everywhere, because Slint draws path arcs with
  libm's trigonometry. `shell.nix` pins one nixpkgs commit, CI's `nix_path` uses the same pin,
  and moving the pin is reviewed as a Slint upgrade is (Errors and edge cases).
  `rules/ui-testing.md`, RULE-103's tolerance was a margin no render ever used, and a hash cannot
  be compared within a margin (owner, 22 Dec 2026).
- **The first pin.** FR-15's pin starts at commit `dd3cfcafd3168dacca0c76edcb40f60247041ade`
  of the stable branch `nixos-26.11` (3 Dec 2026, glibc 2.44): the development machine's own
  nixpkgs, which drew every committed image, so pinning it moves nothing there. The owner runs
  stable, and CI follows the pin from now on, not `nixos-unstable`. nixos-unstable commit
  `23bf3288` (22 Dec 2026), also glibc 2.44, drew the 390 images byte for byte the same, so
  either would have done (owner, 22 Dec 2026).
- **SHA-256.** It is in the Rust ecosystem's common crates, and a collision between two renders is
  out of the question. The width and height go into the hash, so two images with the same bytes
  and different shapes differ.
- **One hash file per profile.** A pull request's diff then shows which states changed at which
  profile, a line each (owner, 22 Dec 2026).
- **Review images both locally and in CI.** Agents need the images before they update a hash,
  and cannot wait for CI. The owner reviews pull requests on GitHub, and should not need to check
  one out to see it (owner, 22 Dec 2026).
- **The base is where the branch left `main`.** A branch's change is what it adds to `main`.
  `origin/main` comes first, because a worktree made from it may sit beside a local `main` that
  is behind.
- **Hash files decide when CI draws.** Drawing the base costs a second build. A pull request that
  changes a render must change a hash file, or its tests fail, so the hash files say when the
  images are worth drawing.
- **History stays.** Rewriting history would change every commit's hash, and break the release
  tags, the `devel` tag, every clone, and the metainfo's screenshot, which links a reference image
  at a fixed commit. The 122 MB already committed stays. The growth stops (owner, 22 Dec 2026).
- **Lines no test draws are listed, not failed.** `cargo test` with a filter draws some states
  only, so it cannot tell a stale line from one it skipped. `cargo xtask ui-diff` draws them all
  and lists the rest (FR-9).
- **Where the hashes live.** Amends 003, Decisions, 'Where the harness lives': the hash files are
  `tests/snapshots/<profile>.txt`. Assumption: the base's checkout for `cargo xtask ui-diff` is
  `target/ui-diff-base/`, which the edge cases name.
- **How ui-diff draws.** `cargo xtask ui-diff` runs the Layer A tests of each side with
  `SHURIKEN_UI_RENDERS` set to a folder. With it set, each test writes its render there as
  `<profile>/<state>.png` and neither compares nor updates, so a changed render does not stop a
  test at its first profile. Assumption: under `target/ui-diff-base/`, the checkout is
  `checkout/`, a clone that shares the repository's objects and so adds nothing to the
  repository, not even a worktree entry, and the build folder is `target/`.
- **The summary's lists.** The summary holds five lists, in FR-9's order: drawn differently on
  this machine, changed, added, removed, and lines no state drew. Each entry is
  `<profile>/<state>`, sorted by profile, then by state. Assumption: only a changed state carries
  a share, the count of its differing pixels out of the after image's pixels; an added or removed
  state has one image and nothing to compare it with. The line of FR-12 is the first line of
  `summary.md` too, so the file and the printed lines stay the same.
