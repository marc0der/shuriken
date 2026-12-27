# AGENTS.md

The runbook for agents working in this repository: what it holds, how to verify a change, and
where the rules live. It does not describe how the code works: read the code, `specs/` and the
rules for that.

## What this is

Shuriken is an opinionated, gamepad- and touch-first media player for Linux handhelds and TV PCs.
It plays a local folder of videos in Steam Gaming Mode (Gamescope), with no server. It is a Rust
application with a Slint UI, libmpv for playback and gilrs for gamepads.

What to build is in `specs/`, starting with `specs/001-steel-thread.md`. How to build it is in
`rules/`.

## Verify

The full verification command:

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check && cargo xtask hygiene
```

The build needs Rust 1.96 or newer, `pkg-config`, and the libmpv, fontconfig and libudev
development files, which `shell.nix` provides (`nix-shell --run "<command>"`). `shell.nix` also
provides Gamescope, `xdotool`, `ffmpeg` and Mesa, which `cargo xtask ui-check` and
`cargo xtask ui-evidence` need, and `rg`, which `cargo xtask hygiene` runs.

`shell.nix` also provides `flatpak-builder` for `cargo xtask flatpak`, which builds the Flatpak
bundle. CI builds the bundle; the verification command does not. After any change to
`Cargo.lock`, regenerate the Flatpak crate list with `cargo xtask flatpak-sources`, whose tools
`shell.nix` provides.

CI also lints the workflows under `.github/workflows/` with `actionlint`, and the scripts under
`flatpak/` with `shellcheck`, both of which `shell.nix` provides: run `nix-shell --run actionlint`
after changing a workflow, and `nix-shell --run "shellcheck flatpak/*.sh"` after changing a script.

The suite proves the testable core only. Hardware decoding, Gamescope behaviour and frame timing
are verified by the owner on a device, from the session report (`rules/platform.md`, Quality
Gates). Never claim them as verified from a test run.

`cargo xtask demo-library` and `cargo xtask demo` let the owner try Shuriken by hand
(`specs/016-demo-library.md`). The first builds a library of short playable videos, and also three
full-length episodes with named chapters, for trying the skip hints by hand
(`specs/022-skip-countdown.md`), and a film in English whose English subtitles do not show at
first, for trying the replay subtitles of Left by hand (`specs/027-chapter-seeks.md`). The second starts Shuriken on it with a data folder of its own.
They need `shell.nix` and are no part of the verification command. Agents never run them unless the
owner asks, because `demo-library` writes to the owner's home folder, `~/.cache/shuriken-demo` by
default.

## Release

Only the owner releases Shuriken, by starting the `Release` workflow on GitHub
(`specs/010-versioned-releases.md`). Agents never tag, change the version in `Cargo.toml` or
edit the `<releases>` of the metainfo by hand: the workflow does all three. Nothing but the
workflow's release commit reaches `main` without a pull request, because the release notes
GitHub generates list only pull requests.

The `Release` workflow also publishes the release to Shuriken's Flatpak repository on GitHub
Pages, through the `Repository` workflow (`specs/011-flatpak-repository.md`). Agents never deploy
the site by hand and never handle the signing key: only the owner creates or replaces it, and its
private half exists only as the secret `FLATPAK_GPG_KEY`.

Every green push to `main` publishes a development build on the Flatpak branch `devel`, through
the `Devel` workflow (`specs/014-devel-channel.md`). Agents never start `Devel`: it starts itself
once CI passes on `main`. The `devel` tag and the `devel` prerelease belong to that workflow
alone. `devel` moves with every green push, so a clone fetches tags with
`git fetch --tags --force`, and nobody pushes a `devel` tag.

## UI changes

A change to `ui/`, or to what the core hands the UI, is not done until you have looked at it.
Run `cargo xtask ui-evidence`, open every image under `target/ui-evidence/`, compare it with the
specs and rules, fix what is wrong and run it again. Record what you looked at in the progress
log. How is in `rules/ui-testing.md`.

When a Layer A comparison fails, or before you update a pixel hash, run `cargo xtask ui-diff` and
open the images under `target/ui-diff/`.

## Rules

The rules directory is `rules/`. Read every file there before you change anything:

- `rules/specs.md`: specs as an append-only log, and how a spec names what it overrides
- `rules/architecture.md`: modules, actions, state ownership, the testable core
- `rules/rust.md`: language conventions, errors, `unsafe`
- `rules/code-quality.md`: the lint table, file size limits, and the shape of state, numbers,
  visibility and test code
- `rules/platform.md`: mpv, Slint, OpenGL and Gamescope integration learnings
- `rules/testing.md`: what tests cover and what only a device can prove
- `rules/diagnostics.md`: the session report and its format
- `rules/ui.md`: controls, focus and layout
- `rules/ui-testing.md`: the display profiles, the two layers of UI tests and how to gather
  screenshot evidence
- `rules/design.md`: colour, type, shape, focus look and overlays, with the tokens in `ui/theme.slint`

Cite a rule as `rules/<file>.md, RULE-NNN`. Must Have rules (001-099) block progress; Should
Have (101-199) and Could Have (201-299) do not.

## Design reference

Before changing anything under `ui/`, look at the mockups in `docs/design/` (index in
`docs/design/README.md`). They show what the specs and `rules/design.md` describe. Where a
picture and the text disagree, the text and `ui/theme.slint` win.
