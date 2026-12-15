---
id: "010"
title: "Versioned Releases"
status: implemented
created: 2026-12-15
---

# 010: Versioned Releases

Dec 15, 2026 · @Marco Vermeulen

## Summary

The owner releases Shuriken from GitHub with one click: a manually started workflow asks for a
patch, minor or major release, raises the version by semantic versioning, tags the commit, builds
the Flatpak bundle from it, and publishes a GitHub release with the bundle attached and notes
GitHub writes from the merged pull requests. The first run releases 0.1.0, the version Shuriken
has today. This follows the release workflow of sdkman-cli-native, which uses cargo-release.

It builds on `specs/009-flatpak-package.md`, which must be implemented first: the release ships
that spec's bundle and adds an entry to its metainfo for every version. It overrides nothing.

## Scope

**In scope**

- The release workflow, started by hand with a release level, its CI check and its summary (FR-1
  to FR-6, FR-8 and FR-9).
- The version bump in `Cargo.toml`, `Cargo.lock` and the metainfo, the release commit and the tag
  (FR-2 and FR-3).
- Building the bundle from the tag and publishing the GitHub release (FR-4 and FR-5).
- The first release, 0.1.0 (FR-7).
- How a user installs a release, in the README (Changes to other documents).

**Out of scope**

- Submitting to Flathub, and the update pull requests to the Flathub repository. They come in a
  later spec, once the app is accepted.
- Publishing to crates.io. Shuriken is an app, not a library (FR-2).
- Pre-releases, a beta channel, and promoting a release to stable. Every release is the release.
- A changelog file. The notes live in each GitHub release (FR-5).
- Signing the bundle, and announcing a release anywhere.
- Creating the token of FR-6, and adding the CI jobs Check and Flatpak to `main`'s ruleset as
  required status checks: both are the owner's own settings.

## Terms

- **Release level:** `patch`, `minor` or `major`, the part of the version the release raises, by
  semantic versioning: 0.1.0 becomes 0.1.1, 0.2.0 or 1.0.0.
- **Release tag:** a Git tag `v<version>`, such as `v0.1.0`, on the release commit.
- **Release commit:** the commit on `main` that records a release, made by the workflow: the new
  version and its metainfo entry, or, on the first release (FR-7), only that entry's date.
- **Release token:** a fine-grained GitHub token of the owner's, stored as the repository secret
  `RELEASE_TOKEN`, with read and write access to this repository's contents only.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Start | A workflow named `Release` is started by hand from GitHub (`workflow_dispatch`), with one input, `level`: a choice of `patch`, `minor` or `major`, defaulting to `patch`. It runs on the commit `main` pointed at when it was started, and never two at once: a second run waits for the first. Nothing else starts it: no push, merge, tag or schedule. Before it changes anything, it checks that CI passed on that commit (FR-9). |
| FR-2 | Version | The run raises the version of the `shuriken` package by the chosen level with cargo-release, in `Cargo.toml` and `Cargo.lock`. It never publishes to crates.io: the `shuriken` package says `publish = false`, as `xtask` already does. `xtask`'s version does not change. |
| FR-3 | Commit and tag | Except on the first release (FR-7), the run adds a `<release version="<version>" date="<YYYY-MM-DD>"/>` entry, dated the day of the run in UTC, at the top of the metainfo's `<releases>`. It commits the version and the entry as one release commit with the subject `chore(release): <version>`, tags it `v<version>`, and pushes both to `main`, authenticated with the release token (FR-6). |
| FR-4 | Build | The run builds the Flatpak bundle from the release tag, as the CI job of `specs/009-flatpak-package.md` FR-9 builds it, with the same lints and checks. The bundle is named `io.github.marc0der.Shuriken-<version>.flatpak`. |
| FR-5 | GitHub release | Once the bundle is built and the release commit's own CI run has passed every job, the run publishes a GitHub release named `Shuriken <version>` for the release tag, marked as the latest release unless a release with a higher version already exists, with the bundle attached and notes that GitHub generates from the pull requests merged since the previous release tag. |
| FR-6 | Token | The run pushes the release commit and tag with the release token, because `main`'s ruleset lets only an admin push to it directly. Every other step uses the workflow's own `GITHUB_TOKEN`. When `RELEASE_TOKEN` is missing, the run stops before it changes anything, with an error naming the secret. |
| FR-7 | First release | When the repository has no release tag yet, the run releases the version `Cargo.toml` has, as it is, whatever level was chosen, and its summary says so. The metainfo's entry for that version, which already exists, gets the day of the run as its date. Every later run raises the version by its level. |
| FR-8 | Summary | The run's summary on GitHub names the version released, the release tag, and a link to the GitHub release; or, for a run that stopped, the step that failed and what has already been pushed. |
| FR-9 | Green `main` only | The run releases only a commit whose CI run, the `CI` workflow of its push to `main`, finished with every job passed. When that run failed, was cancelled, is still running or does not exist, the run stops before it changes anything, with an error that names the commit and, when it has a CI run, links to it. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| The run starts on a branch other than `main` | It stops before it changes anything, with an error saying releases come from `main`. |
| `main` moves on while the run raises the version | The push of the release commit fails as a non-fast-forward. Nothing is tagged or published, and the summary says to start the run again. |
| The tag `v<version>` exists already | The run stops before it pushes anything, naming the tag. |
| The newest commit of `main` failed CI, or its CI is still running | The run stops before it changes anything (FR-9). Fix `main` through a pull request, or wait for CI, then start the run again. |
| The bundle build, or the release commit's CI run, fails after the release commit and tag were pushed | No GitHub release is published. The summary names the tag. Re-running the failed jobs from the run's page builds and publishes that tag, without raising the version again. |
| Re-running cannot build the tag, because the failure repeats or the run is past GitHub's 30-day re-run limit | The owner fixes `main` through a pull request and starts a new run. It raises the version past the unpublished one, and its summary names the unpublished version. The unpublished tag and its metainfo entry stay. |
| Two runs started close together | The second waits for the first, then stops before it changes anything, because `main` has moved past the commit it was started on. Its error says to start it again once the release commit's CI has passed (FR-9). |
| The metainfo has no `<releases>` element | The run stops before it pushes anything, naming the file. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Duration | A release run takes under 30 minutes when only Shuriken's own code changed since `main`'s last CI run, the condition of `specs/009-flatpak-package.md` NFR-3. |
| NFR-2 | One click | Releasing needs nothing but starting the workflow and choosing the level: no local command, no file edited by hand. |

## Changes to other documents

Made in the same change as the implementation, so the documents never disagree with the code on
`main`:

- **`README.md`:** a new section, 'Install', before 'Controls': download the bundle from the
  latest GitHub release and install it with `flatpak install --user <bundle>`; it needs Flatpak
  1.16.0 or newer (`flatpak --version`). Flatpak fetches the runtime from Flathub. Shuriken opens
  the Videos folder, and a folder inside it is opened by giving its path as an argument; a folder
  outside it, such as on an SD card, also needs read access granted once with
  `flatpak override --user --filesystem=<path>:ro io.github.marc0der.Shuriken` (as
  `docs/legion-go-2.md` says). Updating means
  installing the newer bundle with `flatpak install --user --reinstall <bundle>`, as
  `docs/legion-go-2.md` says.
- **`AGENTS.md`:** a short 'Release' section: releases are made only by the owner, with the
  `Release` workflow; agents never tag, bump the version or edit the metainfo's `<releases>` by
  hand; and nothing but the release commit reaches `main` without a pull request, because the
  generated notes list only pull requests.
- **`docs/legion-go-2.md`:** 'Get the bundle' gains a third way: from the latest GitHub release, as
  `io.github.marc0der.Shuriken-<version>.flatpak`; 'Install it' writes the bundle's name as
  `<bundle>.flatpak` in its `scp` and `flatpak install` lines.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- A test checks that the newest `<release>` entry of the metainfo has the version of the
  `shuriken` package in `Cargo.toml`, so a version raised without its entry, or the other way
  round, fails the suite.
- A test checks that the `shuriken` package has `publish = false`.

**In CI**

- CI's Check job runs `actionlint` on `.github/workflows/`, from `shell.nix`, and any finding
  fails the check.

**By the owner, on GitHub** (no test can run a release)

- With `RELEASE_TOKEN` set, a run with any level on `main` releases `0.1.0` (FR-7): `main` gains
  the release commit `chore(release): 0.1.0` with the metainfo's date set to that day, the tag
  `v0.1.0` exists, and the GitHub release `Shuriken 0.1.0` is the latest release, with
  `io.github.marc0der.Shuriken-0.1.0.flatpak` attached and generated notes.
- The bundle from that release installs on the Legion Go 2 with `flatpak install --user --reinstall`, and the
  session report's `app:` line says `version=0.1.0`.
- A second run with `patch` releases `0.1.1` the same way, with a new metainfo entry above
  0.1.0's, and notes that list only the pull requests merged since `v0.1.0`.
- A run with `RELEASE_TOKEN` removed stops with the error of FR-6, and `main` and the tags are
  unchanged.
- A run started while `main`'s newest CI run is still going stops with the error of FR-9, and
  `main` and the tags are unchanged.

## Decisions

- **cargo-release, as in sdkman-cli-native.** Its release workflow
  (`sdkman-cli-native/.github/workflows/release.yml`) installs cargo-release and runs
  `cargo release <level> --execute --no-confirm`, which raises the version, commits, tags and
  pushes. Shuriken keeps that core and drops what does not apply: JReleaser, the six-target
  matrix, and the beta and stable channels (owner, 15 Dec 2026).
- **The owner's token pushes to `main`.** `main`'s ruleset requires pull requests, the CI jobs
  Check and Flatpak as passing status checks, and a linear history, and only the Admin role
  bypasses it. The owner adds the two status checks to the ruleset before the first release
  (Scope, Out of scope: the owner's own setting). The workflow's `GITHUB_TOKEN` is not
  an admin, so its push would be refused. A token of the owner's pushes as the owner, as
  sdkman-cli-native's flow pushes to its unprotected `master`. Chosen over a release pull request
  with a tag on merge, which takes two steps per release, and over tagging without a commit,
  which would leave `Cargo.toml` and the metainfo behind the released version (owner, 15 Dec
  2026). A later spec's Flathub update pull requests can use a token too.
- **The first release is 0.1.0 as it is.** Nothing has been released yet, and `Cargo.toml` and the
  metainfo already say 0.1.0, so the first run releases that version instead of skipping it
  (owner, 15 Dec 2026).
- **GitHub writes the notes.** The release notes are GitHub's own, generated from the pull requests
  merged since the previous tag; every change but the release commit reaches `main` through a
  pull request, and the AGENTS.md 'Release' section adds that the owner pushes nothing else to
  `main` directly, because a direct push is missing from the notes. The metainfo
  entry has the version and the date only, with no description to keep in step. No changelog
  file (owner, 15 Dec 2026).
- **One channel.** Every release is the release. Flathub's beta branch can come later if it is ever
  needed (owner, 15 Dec 2026).
- **Only a green `main` is released, and only by hand.** Changes reach `main` only through pull
  requests whose required checks passed, and the release run checks that `main`'s own CI passed
  as well (FR-9) before it changes anything. A release is never automatic: the owner starts each one and picks
  its level (owner, 15 Dec 2026).
- **The release builds the tag, not `main`.** The bundle is built from the release commit, so its
  version and metainfo match the tag exactly, whatever reaches `main` after it.
