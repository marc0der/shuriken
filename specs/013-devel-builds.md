---
id: "013"
title: "Devel Builds"
status: draft
created: 2026-12-18
amends: ["011"]
---

# 013: Devel Builds

Dec 18, 2026 · @Marco Vermeulen

## Summary

Every Flatpak bundle that is not a release moves to the Flatpak branch `devel`: the bundles CI
builds for pull requests and pushes to `main`, and the bundle `cargo xtask flatpak` builds
locally. Only the `Release` workflow still builds on `stable`. A development build then installs
next to a release instead of over it, so the owner can test a pull request on the Legion Go 2
from its own Steam shortcut, and a release install keeps its updates from the repository.

It builds on `specs/011-flatpak-repository.md`, which must be implemented first.

This amends `specs/011-flatpak-repository.md`:

- It replaces FR-2: only release bundles are on `stable`; every other bundle is on `devel`
  (FR-1 and FR-2 here). The republishing of a kept release on another branch on `stable` stays as
  011 FR-2 says.
- It amends the first Automated acceptance criterion: CI passes the branch of each build to the
  builder action, and `cargo xtask flatpak` builds and bundles `devel` (Acceptance criteria here).
- It amends the Edge case 'A user installed Shuriken from a bundle, not from the repository':
  a bundle from CI or a local build no longer touches a repository install (FR-3 here). A release
  bundle still does.

## Scope

**In scope**

- The Flatpak branch of each bundle: `devel` for CI and local builds, `stable` for releases (FR-1
  and FR-2).
- Installing a `devel` bundle next to a `stable` install (FR-3).
- The Legion Go 2 guide (Changes to other documents).

**Out of scope**

- Publishing `devel` builds in the repository, or any other channel that updates itself. Spec 010
  keeps one release channel, and a `devel` bundle installs only by hand.
- A separate app ID for development builds. Both branches share the app's data (Errors and edge
  cases).
- Copying bundles to the device or fetching its session report with a command. A later spec can
  add them.
- Naming the Flatpak branch or the commit in the session report.

## Terms

- **Release bundle:** the bundle the `Release` workflow builds for a release tag and attaches to
  the GitHub release (010 FR-4).
- **Devel bundle:** any other bundle: the one CI keeps as an artifact of a pull request's or a
  push's run, and the one `cargo xtask flatpak` writes.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Release branch | Every release bundle is on the Flatpak branch `stable`, as before. The repository (011) holds only `stable`, and the manifest's `default-branch` stays `stable`, the branch Flathub uses. |
| FR-2 | Devel branch | Every devel bundle is on the Flatpak branch `devel`: CI's bundle of each pull request and push to `main`, and the bundle `cargo xtask flatpak` writes, whose path is unchanged. Its contents are what a release of the same commit would hold; only the branch differs. |
| FR-3 | Side by side | Installing a devel bundle with `flatpak install --user <bundle>` installs `io.github.marc0der.Shuriken//devel` and leaves an installed `stable` alone: it stays installed, stays the branch of its Steam shortcut, and keeps its updates from the repository. Installing a newer devel bundle over an older one needs `--reinstall`, as before. A Steam shortcut whose launch options say `--branch=devel` starts the devel install. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| Both branches are installed | Each starts from its own Steam shortcut. They share the app's data folder, `~/.var/app/io.github.marc0der.Shuriken/`: the watch progress, the kept volume and the session report, which the last run of either replaces. |
| `flatpak run io.github.marc0der.Shuriken` without `--branch` | Flatpak starts the branch it marks current, which is the one installed last, or the one `flatpak make-current --user io.github.marc0der.Shuriken <branch>` names. The guide's launch options always name the branch. |
| A devel bundle was built from an older commit than the installed release | It installs and runs as any devel bundle. It may read watch progress or settings that a newer release wrote, as when downgrading. |
| A release bundle is installed over a repository install | Updates from the repository stop until the `.flatpakref` is installed again, as 011 says. |
| A devel bundle is attached to a GitHub release by hand | The `Repository` workflow publishes it on `stable` as 011 FR-2 does for any branch. Only the `Release` workflow attaches bundles, so this needs a person to do it. |

## Non-functional requirements

None. The build's duration and the bundle's size do not change.

## Changes to other documents

Made in the same change as the implementation:

- **`docs/legion-go-2.md`:** the opening says that releases install on `stable` and devel bundles
  on `devel`. 'Get the bundle' says that bundles from CI and from the local build are on `devel`,
  and a bundle attached to a release is on `stable`. 'Install it' says that a devel bundle
  installs next to a repository install without stopping its updates, and drops the advice to
  reinstall from the `.flatpakref` after testing a CI bundle. 'Add it to Steam' adds a second
  shortcut for `devel`, with `--branch=devel` in its launch options, and says both share one data
  folder. 'Run the first-frame probe' says to use the branch of the build under test.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- Tests check that the manifest's `default-branch` is still `stable` and that it has no `branch`
  key, that the Flatpak workflow builds the branch its caller passes, that CI passes `devel`, that
  the `Release` workflow passes `stable`, and that `cargo xtask flatpak` builds and bundles the
  branch `devel`.

**In CI**

- `actionlint` passes on the changed workflows.
- A pull request's Flatpak job passes, linting included, and its artifact's bundle is on `devel`:
  `flatpak info --user io.github.marc0der.Shuriken//devel` names it after a local install.

**By the owner, on the Legion Go 2**

- With the release installed from the repository on `stable`, installing a pull request's CI
  bundle adds `devel`; `flatpak list --user --app` lists both branches.
- A Steam shortcut with `--branch=devel` starts the devel build, and the shortcut with
  `--branch=stable` still starts the release.
- `flatpak update --user` still offers a newer release for `stable`, and lists no update for
  `devel`.

## Decisions

- **`devel` for every build but a release.** A local or CI build can then never land on the
  release install, whoever installs it. Chosen over moving only CI's bundles, which would leave
  `cargo xtask flatpak` overwriting a release install (owner, 18 Dec 2026).
- **The name `devel`.** Flatpak's usual name for development builds, and not a release channel,
  which spec 010 says Shuriken does not have. Chosen over `beta`, which suggests a published
  pre-release channel, and over `master`, the branch 0.1.0's bundle used and 011 moved users off
  (owner, 18 Dec 2026).
- **One app ID, shared data.** A separate app ID, such as `io.github.marc0der.Shuriken.Devel`,
  would keep the data apart, but needs its own desktop file, metainfo and icon names. The owner
  runs `devel` on the Go 2, so the shared folder is no loss for now (owner, 18 Dec 2026).
