---
id: "003"
title: "UI Test Harness"
status: implemented
created: 2026-12-09
---

# 003: UI Test Harness

Dec 9, 2026 · @Marco Vermeulen

## Summary

Shuriken's screens are built by agents that cannot see them. The browse screen of a later spec
passed every test and review, then looked broken on the Legion Go 2: the screen draws at a scale
factor of about 2.67 there, and nobody had looked at it at any scale but 1. This spec gives agents
eyes, and gives the build loop back pressure on how the UI looks.

It adds two layers of UI testing, both driven by a list of display profiles that cover the popular
handhelds and TVs at their real resolutions and scale factors:

- **Layer A, renders in `cargo test`:** the UI is drawn off screen at a profile's size and scale,
  checked for layout faults, and compared with a reference image kept in the repository.
- **Layer B, the real stack:** Shuriken runs in headless Gamescope over X11, as in Steam Gaming
  Mode, is driven by key presses, and leaves a screenshot of each step.

On `main` the only screen is the list of `specs/001-steel-thread.md`, and it is known to break at
handheld scale factors (rows overlap at 2.67). This spec does not fix that. It proves the harness
with one steel-thread test per layer, and makes every profile available as evidence. Fixing the
layout at each profile is later work, which this harness makes checkable.

It also adds one key to the session report, so a device run shows the scale factor it drew at.

## Scope

**In scope**

- The display profiles.
- Layer A: off-screen renders, layout checks and reference images, inside `cargo test`.
- Layer B: runs in headless Gamescope with screenshots, as a blocking check on the default profile
  and as evidence on every profile.
- Two developer commands for Layer B, kept out of the binary that ships.
- A generated test library for both layers.
- The scale factor in the session report.
- One steel-thread test per layer, and tests that prove the harness catches what it claims to.
- The documents that tell agents how to use the harness.

**Out of scope**

- Changing how any screen looks, including the list's overlap at handheld scale factors. The one
  exception is the font (FR-5).
- The list's known faults at handheld profiles are waived from `rules/ui.md`, RULE-006 and
  `rules/ui-testing.md`, RULE-002 until a later spec fixes them; agents record them in the progress
  log and do not fix them.
- Reference images or layout checks for every profile. Later specs add them per screen.
- Playback, video frames and mpv output in screenshots. Layer B shows the UI only.
- Touch and gamepad input in Layer B. Keys drive it; touch and gamepad stay covered by the
  testable core (`rules/testing.md`, RULE-002).
- Proving Gamescope behaviour, hardware decoding or frame timing (`rules/testing.md`, RULE-005).
- CI. Both layers must be able to run there, but setting it up is later work.

## Display profiles

A profile is a name, a screen size in physical pixels, and a scale factor. The scale factors are
the ones winit computes on X11 from each panel's pixel density, rounded to twelfths. Profiles are
defined once and used by both layers. The **default profile** is `legion-go-2`.

| Profile | Devices | Screen | Scale |
| --- | --- | --- | --- |
| `deck-lcd` | Steam Deck LCD, 7.0" | 1280x800 | 2.25 |
| `deck-oled` | Steam Deck OLED, 7.4" | 1280x800 | 2.0833 |
| `legion-go-2` | Lenovo Legion Go 2, 8.8" | 1920x1200 | 2.6667 |
| `legion-go-s` | Lenovo Legion Go S, MSI Claw 8, 8.0" | 1920x1200 | 2.9167 |
| `ally` | ASUS ROG Ally, Ally X, Xbox Ally, MSI Claw 7, 7.0" | 1920x1080 | 3.25 |
| `legion-go` | Lenovo Legion Go (first generation), 8.8" | 2560x1600 | 3.5833 |
| `tv-720` | 720p screen | 1280x720 | 1 |
| `tv-1080` | 1080p TV | 1920x1080 | 1 |
| `tv-4k` | 4K TV | 3840x2160 | 1 |
| `tv-4k-2x` | 4K TV with desktop scaling | 3840x2160 | 2 |

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Profiles | The profiles above, and which one is the default, are defined in one place in Rust, used by both layers, and listed by name in error messages and reports. Adding a profile, or changing the default, is a change in that one place. |
| FR-2 | Test library | A generator builds a media folder of empty video files from a fixed list in the repository, the same on every run. It never uses real media (`rules/testing.md`, RULE-003). |
| FR-3 | Test library | The library holds at least 20 series; series with several seasons; a season of more than 50 episodes; a single film; loose files at the top of the folder; a name long enough to need eliding at every profile; a name with no spaces; and names in Japanese and with accented letters. Each file reports a realistic size (for example `1.4 GB`) without using that much disk. |
| FR-4 | Layer A | A test can draw any Shuriken window, in any state the testable core can reach, at any profile's size and scale, with no display, GPU or Gamescope (`rules/testing.md`, RULE-001). The renderer that draws it is compiled into tests only; the binary that ships keeps Slint's OpenGL renderer alone (`rules/platform.md`, RULE-006). |
| FR-5 | Layer A | Renders use only fonts shipped with Shuriken, never system fonts, so a render is the same on every machine. Shuriken itself draws with the same fonts: Inter for Latin, Greek and Cyrillic text and Noto Sans JP for Japanese, so every name in the test library draws with a shipped font. |
| FR-6 | Layer A | A test can compare a render with a reference image kept in the repository. When they differ beyond the tolerance in `rules/ui-testing.md`, the test fails and names the profile and the screen, and the actual image and a difference image are written under `target/` for an agent to look at. |
| FR-7 | Layer A | Running the tests with `SHURIKEN_UPDATE_SNAPSHOTS=1` writes each render as its new reference image instead of comparing. A missing reference image fails the test, unless that variable is set. |
| FR-8 | Layer A | A test can run layout checks on a render's element tree. Each failure names the profile, the screen, the check and the elements involved. The checks are: **clipped** (an element's text or content extends outside its parent or the window, unless its parent clips it and the test names it as allowed to be cut, such as the list's partly visible last row); **overlap** (two elements that are siblings in a layout cover each other); **elided** (a text the test names as must-fit is cut short or wrapped); **touch target** (an element that takes taps is smaller than the minimum in `rules/ui.md`, RULE-101, in logical pixels (physical pixels divided by the window's scale factor)). Test builds compile Shuriken's UI with Slint's element debug info; the binary that ships does not. A check fails when the tree it inspects is empty or lacks a named must-fit text. |
| FR-9 | Layer B | `cargo xtask ui-check` runs Shuriken from the current build in headless Gamescope at the default profile, on the test library, plays the steel-thread steps (FR-14), and exits non-zero when any step fails. It is part of the full verification command. |
| FR-10 | Layer B | `cargo xtask ui-evidence [<profile>...]` does the same at each named profile, or at every profile when none is named, and never fails because of how a screen looks. It fails only when the harness itself cannot run a step. |
| FR-11 | Layer B | Both Layer B commands are Rust, run through a cargo alias, and live outside the Shuriken binary, so neither they nor their dependencies ship to a device. They use the FR-1 profiles directly. They drive Gamescope, `gamescopectl`, `xdotool` and `xrdb` as external tools. |
| FR-12 | Layer B | Shuriken runs as on a Legion Go 2 in Gaming Mode: on X11 inside Gamescope (`SHURIKEN_X11=1`), with the window fitted to the screen. The commands set `Xft.dpi` to the profile's scale times 96 in the X server's resource database before Shuriken starts. A device takes the scale from the panel's physical size instead; FR-18 confirms the device's value. |
| FR-13 | Layer B | Each run writes, for each profile, one PNG per step and that run's session report and `mpv.log` to `target/ui-evidence/<profile>/`, replacing the previous run's files. Step images are named by their order and step name (for example `02-move-down.png`). |
| FR-14 | Layer B | The steps are listed in a plain text file in the repository, one per line: a step name and the keys to press. Later specs add steps by adding lines. The steel-thread steps are: `start` (no keys), `move-down` (Down), `page-down` (Page Down) and `move-up` (Up). |
| FR-15 | Layer B | A step is taken when Shuriken has handled its keys and any animation has finished: for `start`, at least 300 ms after the session report gains its `startup` line (the first frame that shows the finished scan), and at least 300 ms after the last key otherwise. A step fails when Shuriken has exited, or when the screenshot is not the profile's screen size. |
| FR-16 | Layer B | A run never touches the developer's own session: it uses its own runtime and data folders, never attaches to another Gamescope, and stops every process it started, also when a step fails or the run is interrupted. |
| FR-17 | Layer B | Layer B needs no GPU. It uses Mesa's software Vulkan driver, because the screenshot path crashes on some GPU drivers (Intel's `anv`, 9 Dec 2026). |
| FR-18 | Report | The `window` line of the session report gains a `scale` key: the window's scale factor when it was fitted, with up to four decimals (for example `scale=2.6667`). It is `unknown` when no window was created. |

## Steel-thread tests

These prove the harness end to end on `main`'s list screen. They test the harness, not the
screen's design.

| ID | Layer | Test |
| --- | --- | --- |
| ST-1 | A | The list, built from the test library through the testable core with the first row focused, is drawn at `tv-1080`, passes every layout check with the names of the drawn rows as must-fit texts; the fixed list places the FR-3 long name beyond the first page at every profile, and the checks find one file-name text per drawn row, and matches its reference image. |
| ST-2 | B | `cargo xtask ui-check` passes: at the default profile each steel-thread step leaves a PNG of that profile's screen size; `move-down` differs from `start`, and `move-up` differs from `page-down`; and the session report's `window` line has `screen` and `after` equal to the profile's screen size and `scale` equal to its scale factor (today `1920x1200` and `2.6667`). |

These tests prove each check can fail. They draw small test-only windows, never Shuriken's screens:

| ID | Layer | Test |
| --- | --- | --- |
| HT-1 | A | A window with one pixel changed by more than 2 in a colour channel fails the reference comparison, and the same window with one pixel changed by 1 passes it and writes a difference image. |
| HT-2 | A | Each FR-8 check fails on a window built to break it (a clipped text, two overlapping siblings, a must-fit text too long for its box, a tap area under the minimum), and passes on the same window fixed. |
| HT-3 | A | The same window drawn at `tv-1080` and at `legion-go-2` draws a fixed-size element whose pixel size, measured in the two rendered images, is in the ratio of the two scale factors, within 1 pixel, so a profile's scale reaches the render. |
| HT-4 | A | Every profile in FR-1 draws ST-1's screen without error. No layout check or reference image is applied (see Out of scope). |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| Gamescope, `xdotool` or the software Vulkan driver is missing | `cargo xtask ui-check` and `cargo xtask ui-evidence` stop before starting anything and name the missing tool and the `shell.nix` that provides it. |
| Shuriken is not built | Both commands build it first, as `cargo run` would. |
| Shuriken exits or crashes during a run | The step fails, its session report is kept in the evidence folder, and every process is stopped. |
| A profile name is unknown | The script stops and lists the valid profile names. |
| Another Gamescope is running | The run is unaffected and leaves it running (FR-16). |
| A key press reaches no window | The step fails when `xdotool` reports an error or the Shuriken window does not hold keyboard focus when the keys are sent. An unchanged screen is not a failure; ST-2 checks that its own steps change the screen. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Speed | Layer A adds under 5 s to `cargo test` on the development machine. `cargo xtask ui-check` takes under 30 s. `cargo xtask ui-evidence` over every profile takes under 3 minutes. |
| NFR-2 | Determinism | Layer A gives the same pixels on every run and machine. Layer B gives the same steps and image sizes on every run; its pixels are evidence, not compared. |
| NFR-3 | Isolation | `cargo test` still needs no display, GPU, gamepad, audio or network (`rules/testing.md`, RULE-001). |

## Changes to other documents

`rules/ui-testing.md` is new, and `rules/testing.md` (RULE-005), `rules/ui.md` (RULE-006 and
Quality Gates) and `rules/diagnostics.md` (RULE-003) already follow this spec. The implementation
also makes these changes, in the same change as the commands, so the documents never name a command
that does not exist on `main`:

- **`AGENTS.md`, Verify:** the full verification command becomes
  `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`,
  and the paragraph after it says that `shell.nix` also provides Gamescope, `xdotool` and Mesa.
- **`AGENTS.md`, new section "UI changes"** after Verify, with this text:

  > A change to `ui/`, or to what the core hands the UI, is not done until you have looked at it.
  > Run `cargo xtask ui-evidence`, open every image under `target/ui-evidence/`, compare it with the
  > specs and rules, fix what is wrong and run it again. Record what you looked at in the progress
  > log. How is in `rules/ui-testing.md`.

- **`AGENTS.md`, Rules:** add `rules/ui-testing.md` to the list: "the display profiles, the two
  layers of UI tests and how to gather screenshot evidence".
- **`rules/architecture.md`:** amend the module list if the implementation adds a module.
- **`shell.nix`:** add `xdotool`, `xrdb` and Mesa's software Vulkan driver.
- **`rules/rust.md`:** if the workspace gains a crate for the commands, say that the rules apply to
  it too.
- **`.gitignore`:** nothing to add; `target/` is already ignored.

## Acceptance criteria

**Automated** (the full verification command, including `cargo xtask ui-check`)

- ST-1, ST-2 and HT-1 to HT-4 pass.
- The FR-18 `scale` key is tested from the report line's format, including `unknown`.
- The test library generator is tested: the same files on every run, and every kind in FR-3
  present.

**By the owner**

- `cargo xtask ui-evidence` with no arguments leaves images for all ten profiles, and the
  `legion-go-2` images show the list's rows overlapping, as on the device.
- On the Legion Go 2, the session report's `window` line has a `scale` key. Its value confirms or
  corrects the `legion-go-2` profile.

## Decisions

- **Two layers.** Layer A is fast and runs anywhere, so it gives the loop back pressure on every
  iteration. Layer B is the real binary, window path and Gamescope, so it shows what a device
  shows, including faults Layer A cannot see, such as how the scale factor reaches the window.
  Assumption: an agent can read PNG images.
- **Scale factors from winit's X11 formula.** Gaming Mode shows Shuriken only over X11
  (`docs/legion-go-2.md`), where winit takes the scale factor from `Xft.dpi` or from the screen's
  physical size. Headless Gamescope reports no physical size, so Layer B must supply it. The
  profile values are computed, not measured; FR-18 lets a device run confirm them. Assumption:
  Gamescope's Xwayland reports the panel's physical size on a device.
- **One blocking profile.** `cargo xtask ui-check` runs the default profile only, to keep every
  verification quick. Evidence covers every profile.
- **`legion-go-2` is the default, for now.** The owner is the only user, on a Legion Go 2, so
  early UI work gets feedback on the screen it will be used on. The default moves to `deck-lcd`,
  the most common handheld, once Shuriken has other users; that is a one-line change (FR-1).
- **Commands in Rust.** The commands share the profiles with Layer A without a second
  definition or a second language, and the cargo `xtask` convention keeps them out of the
  shipped binary. The steps stay in a text file, because later specs add steps often and a line
  of text is the smallest change.
- **Layer B is evidence.** Its pixels depend on Gamescope, Mesa and Xwayland versions, so they are
  never compared with reference images. It fails only when it cannot run.
- **Steel thread at `tv-1080`.** The list is known to break at handheld scale factors. ST-1 uses a
  profile where it draws correctly, so the steel thread proves the harness, and the fault stays
  visible in the evidence until a later spec fixes it.
- **Bundled fonts.** Reference images are only comparable when the same font draws them, and a
  device has different system fonts from a development machine. Assumption: Inter, chosen by the
  design work in progress, is the font Shuriken ships. Noto Sans JP adds several megabytes to the
  binary's assets; that is the cost of drawing Japanese names the same way in tests and on a device.
- **Keys, not gamepad.** Gamescope's Xwayland accepts synthetic key presses, and keys map to the
  same actions as the gamepad (`rules/ui.md`, RULE-002), so steps reach the same code.
- **Software Vulkan.** Gamescope's screenshot crashes in Intel's Vulkan driver on the development
  machine (9 Dec 2026, `anv_AllocateMemory`). Mesa's software driver works and needs no GPU, so
  the same run works in a sandbox or in CI. For the same reason Layer B runs Shuriken on Mesa's
  software OpenGL (`LIBGL_ALWAYS_SOFTWARE=1`).
- **Where the harness lives.** The profiles are `PROFILES` in `xtask/src/profiles.rs`: that is the
  one place FR-1 and `rules/ui-testing.md`, RULE-001 mean. The test library's fixed list is
  `xtask/test-library.txt`. Both sit in the `xtask` crate's library, which Shuriken's tests use as
  a dev-dependency, so neither ships to a device. The FR-14 steps are in `xtask/ui-steps.txt`,
  Layer A's tests in `tests/ui/`, and reference images in `tests/snapshots/<profile>/<screen>.png`.
- **Element tree from Slint's item tree.** Layer A reads a render's element tree through
  `i-slint-core`, Slint's internal crate, as a dev-dependency. Slint's public testing API gives no
  parent, no clip and no natural text size, and the FR-8 checks need all three. The fork in
  `Cargo.toml` pins Slint, so that internal API changes only with a Slint upgrade.
- **Debug info in every debug build.** Builds with debug assertions, which include `cargo test`
  and the build Layer B runs, compile the UI with element debug info. Release builds, the ones that
  ship, do not. `slint!` windows in tests get it from `SLINT_EMIT_DEBUG_INFO` in
  `.cargo/config.toml`.
- **System fonts last.** Shuriken keeps the system's fonts behind Inter and Noto Sans JP, so a
  script neither covers, such as Korean, still draws on a device. Layer A turns system fonts off,
  so its renders use the shipped fonts alone (FR-5).
