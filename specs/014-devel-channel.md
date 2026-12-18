---
id: "014"
title: "Devel Channel"
status: implemented
created: 2026-12-18
amends: ["009", "010", "011", "013"]
---

# 014: Devel Channel

Dec 18, 2026 · @Marco Vermeulen

## Summary

Every green merge to `main` reaches the owner's devices without a release. Once CI has passed on
a push to `main`, a new `Devel` workflow puts that commit's devel bundle on a rolling GitHub
prerelease tagged `devel`, and the `Repository` workflow publishes it in Shuriken's own Flatpak
repository on the branch `devel`, next to the releases on `stable`. The owner installs `devel`
once from its own `.flatpakref`, and from then on `flatpak update` brings each merge. Releases
stay as they are: started by hand, on `stable`, the only builds a user who installed the release
ever gets. Every devel bundle now says which commit it is, in the session report and in the
metainfo that Discover and `flatpak info` show.

It builds on `specs/013-devel-builds.md`, which must be implemented first: the bundles it
publishes are the `devel` bundles that spec builds.

This amends `specs/011-flatpak-repository.md`:

- It amends FR-1: the repository also holds `app/io.github.marc0der.Shuriken/x86_64/devel`
  (FR-1 here). What FR-1 says of `stable` stands.
- It amends FR-6: `Devel` also starts the `Repository` workflow (FR-5 here), and the rebuild also
  takes the bundle of the `devel` prerelease (FR-6 here).
- It amends FR-9 and FR-10: the run also checks and reports `devel` (FR-6 here).
- It amends Out of scope, 'Beta or nightly channels': `devel` is published, for the owner. Beta
  channels stay out of scope.
- It amends Terms, 'Kept releases': the `devel` prerelease is never a kept release.

It amends `specs/010-versioned-releases.md`:

- It amends Out of scope, 'Pre-releases, a beta channel, and promoting a release to stable': the
  `devel` prerelease exists, but it is not a release. It has no version, is never promoted, and
  the `Release` workflow never makes it; its `Repository` job reads it, as every `Repository`
  run does (FR-6). Beta channels and promotion stay out of scope.
- It amends Decision 'One channel': every release is still the release, and `devel` is not a
  release channel (Decisions here).
- It amends FR-5: the notes GitHub generates start at the previous `v<version>` tag, never at
  `devel` (FR-11 here).

It amends `specs/013-devel-builds.md`:

- It amends FR-1: the repository also holds `devel` (FR-1 here).
- It amends the Edge case 'A devel bundle is attached to a GitHub release by hand': the `Devel`
  workflow attaches the devel bundle to the devel prerelease (FR-4 here).
- It replaces Out of scope, 'Publishing `devel` builds in the repository, or any other channel
  that updates itself', and 'Naming the Flatpak branch or the commit in the session report'.
- It amends FR-2: a devel bundle's contents are what a release of the same commit would hold,
  except for its version (FR-9 here) and its metainfo's release entry (FR-10 here).
- It amends the Edge case 'A devel build writes a data file the installed release cannot read':
  the guide's backup advice now comes before a `flatpak update` (Errors and edge cases here).

It amends FR-5 of `specs/009-flatpak-package.md`: a devel bundle's metainfo starts with its devel
version's entry (FR-10 here); the committed metainfo still starts with the version in `Cargo.toml`.

It also amends 009's Decision 'The filled-in manifest', as 011 and 013 amended it: the copy of a
devel build also carries the devel version and the commit's date (Decisions here, 'The filled-in
manifest carries the devel version'). A release's copy still differs only by its `commit` line.

## Scope

**In scope**

- The `devel` ref in the repository, and its install file (FR-1, FR-7 and FR-8).
- The `Devel` workflow and the `devel` prerelease (FR-2 to FR-5).
- The `Repository` workflow's rebuild, checks and summary for `devel` (FR-6).
- The devel version, in the session report and the devel bundle's metainfo (FR-9 and FR-10).
- The release notes' start tag (FR-11).
- Installing and updating `devel` on the Legion Go 2 (Changes to other documents).

**Out of scope**

- A beta channel, on this repository or on Flathub. Flathub offers `beta`, not `devel`; a later
  Flathub spec decides what, if anything, maps onto it.
- Promoting `devel` to users. The README does not recommend it, but anyone with the remote
  `shuriken` can list and install it.
- Keeping more than the newest devel build, and rolling `devel` back.
- A separate app ID for devel builds: both branches keep sharing the app's data (013).
- Showing the version anywhere in the UI.
- Publishing pull requests' bundles. They stay CI artifacts, installed by hand (013).

## Terms

- **Devel prerelease:** the GitHub release of the tag `devel`, marked as a prerelease, which
  holds the newest published devel bundle.
- **Devel version:** `<version>+devel.<commit>`, where `<version>` is the version of the
  `shuriken` package in the commit's `Cargo.toml` and `<commit>` is the first seven characters of
  the commit's hash: for example `0.1.0+devel.873c1ae`. For a pull request's bundle, which CI builds
  from GitHub's merge commit of the pull request (`refs/pull/<n>/merge`), `<commit>` is that merge
  commit, and the Flatpak job's summary names it with the pull request's head commit.
- **App commit:** an OSTree commit in the Flatpak repository; 'commit' alone means a Git commit.
- **Green push:** a run of the `CI` workflow for a push to `main` that finished with every job
  passed, as 010 FR-9 means it.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Devel ref | Once the devel prerelease exists, the repository also holds `app/io.github.marc0der.Shuriken/x86_64/devel`, with one app commit: the files of the devel prerelease's bundle, bound to `devel`, signed with the signing key like every other commit. It has no parent and keeps its bundle's timestamp, subject, body and metadata, so a rebuild from the same bundle publishes the same commit. The repository offers a static delta from nothing to it. Every `stable` commit and delta of 011 FR-1 stays as it is. |
| FR-2 | Devel workflow | A workflow named `Devel` runs after each green push, for that push's commit. Nothing else starts it: not a pull request, a failed or cancelled CI run, a schedule, or a person. It never runs two at once: a run waits for the one running, and a newer waiting run replaces an older one. It uses the workflow's own `GITHUB_TOKEN`, with permission to start workflows, and no secret. Its outcome never changes the outcome of the `CI` run it follows. |
| FR-3 | Newest only | Before it changes anything, the run checks that its commit is still the tip of `main`. When it is not, it stops without changing anything, passes, and its summary says that a newer commit's run publishes instead. |
| FR-4 | Prerelease | The run takes the devel bundle from the artifact of the `CI` run it follows, moves the tag `devel` to its commit (creating the tag the first time), and makes the devel prerelease match: titled `Shuriken devel`, marked as a prerelease and never as the latest release, with a body that names the commit and the devel version, no generated notes, and one asset, the bundle, named `io.github.marc0der.Shuriken-devel.flatpak`, which replaces the one before. |
| FR-5 | Publish | Once the devel prerelease matches, the run starts a `Repository` run by `workflow_dispatch` and waits for it. A failed rebuild leaves the devel prerelease as it is. Its summary names the commit and the devel version, links to that run, and says whether it published, with the devel `.flatpakref` URL, or, when it failed, that re-running that `Repository` run or starting `Repository` by hand publishes it. |
| FR-6 | Repository | Each `Repository` run, whoever started it, rebuilds `stable` from the kept releases as 011 says, and `devel` from the devel prerelease's bundle when the prerelease exists; without it, the repository holds `stable` only, and that is not an error. Before it deploys, the run also checks that the repository holds `devel` exactly when the devel prerelease has a bundle, and that `devel` then has exactly one app commit, bound to `app/io.github.marc0der.Shuriken/x86_64/devel`, whose signature verifies with the committed public key and whose metainfo's newest release is the devel version the prerelease names. Its summary also names the devel version and the app commit it published, or says it published no `devel`. When the devel bundle cannot be downloaded, imported or checked, the run publishes `stable` only and its summary names the devel failure; that is not an error. |
| FR-7 | Devel install file | The site serves `https://marc0der.github.io/shuriken/flatpak/io.github.marc0der.Shuriken-devel.flatpakref`, which is the install file of 011 FR-5 on branch `devel`: same repository, same suggested remote name `shuriken`, same public key and runtime source. `flatpak install --user <that URL>` installs `io.github.marc0der.Shuriken//devel` next to an installed `stable`, which stays installed and keeps its updates. |
| FR-8 | Updates | An install of `devel` from the repository gets each published devel build through `flatpak update`, and through a software centre that shows Flatpak updates, once the `Repository` run that follows has finished and GitHub Pages' cache, up to 10 minutes, has expired. An install of `stable` never gets a devel build, whatever is published on `devel`. |
| FR-9 | Devel version | A devel bundle, of CI or of `cargo xtask flatpak`, reports its devel version as the app version in the session report's `app` line (`rules/diagnostics.md`, RULE-003). A release bundle, and Shuriken built with `cargo` outside Flatpak, report the version in `Cargo.toml`, as before. |
| FR-10 | Devel metainfo | A devel bundle's metainfo has one more entry at the top of its `<releases>`: `<release version="<devel version>" date="<YYYY-MM-DD>" type="development"/>`, dated the day of the commit in UTC. The committed metainfo and a release bundle's metainfo do not change. The bundle still passes the lints of 009 FR-9. |
| FR-11 | Release notes | The notes the `Release` workflow has GitHub generate list the pull requests merged since the tag of the published GitHub release with the highest version below the new one, never since `devel` or an unpublished `v<version>` tag. A test checks that the `Release` workflow passes that tag as the start of the notes. |
| FR-12 | Clean local build | `cargo xtask flatpak` stops before building, with an error naming the file, when `flatpak/io.github.marc0der.Shuriken.yaml` or `flatpak/cargo-sources.json` has uncommitted changes. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| CI fails, or is cancelled, on a push to `main` | `Devel` does not run. `devel` stays on the last green commit. |
| A push to `main` arrives while CI runs for an older one | CI cancels the older run, so `Devel` never runs for it, and the newer commit's green CI publishes. Re-running an older CI run cancels a newer one that is still running; the older run's `Devel` stops at FR-3, and `devel` stays where it was until the newer commit's CI is re-run or the next green push. |
| A `Devel` run waits while an older one runs | It runs after it, and checks the tip then (FR-3). |
| The `Release` workflow pushes its release commit | Its green push starts `Devel` like any other, which publishes that commit as, for example, `0.1.1+devel.<commit>`. `Repository` runs one at a time; GitHub keeps one waiting run and cancels it when another queues. Each run rebuilds from the releases and the devel prerelease as they are at that time, so the run that replaces a cancelled one publishes what it would have. A Release or `Devel` run whose rebuild was cancelled says so in its summary. The release waits only for the `CI` run, which `Devel` never changes (FR-2). |
| The `Repository` rebuild fails after the devel prerelease was updated | The devel prerelease already holds the new bundle; the repository serves the old `devel` until a rebuild succeeds: re-running the failed job, starting `Repository` by hand, the next green push, or the next release. |
| The devel prerelease or its bundle is deleted by hand | The next `Repository` run publishes `stable` only. A `devel` install then gets no updates, and `flatpak update` warns that the ref is missing, until the next green push publishes `devel` again. |
| `Repository` is started by hand before the devel prerelease exists | It publishes `stable` only (FR-6). |
| A devel build changes a data file the installed release cannot read | As in 013, the release moves the file aside and starts without it. Because `devel` now updates itself, the guide says to copy `~/.var/app/io.github.marc0der.Shuriken/data/shuriken/` away before running `flatpak update` when a merged change touches a data file, and to put it back before starting the release. |
| `devel` was installed from a bundle, as 013 described | It gets no updates from the repository until it is installed once from the devel `.flatpakref` with `flatpak install --user --reinstall <URL>`. Its data is kept. |
| A pull request's CI bundle is installed over a repository install of `devel` | Updates of `devel` stop until the devel `.flatpakref` is installed again, as for `stable` in 011. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Latency | A green push's devel build is installable from the repository within 30 minutes of its `CI` run finishing, when no other `Repository` run is queued: 20 minutes for `Devel` and the rebuild, and 10 for GitHub Pages' cache. |
| NFR-2 | Size | `devel` adds one app commit and one delta to the site: with five kept releases, the site stays under 011 NFR-2's 300 MB. |
| NFR-3 | One step | Installing `devel` takes one command or one click on its `.flatpakref`; updating takes nothing beyond `flatpak update` or the software centre. |

## Changes to other documents

Made in the same change as the implementation:

- **`README.md`:** after the `flatpak remote-add` line, the install command names the branch,
  `flatpak install --user shuriken io.github.marc0der.Shuriken//stable`, and one sentence says
  that `devel` holds development builds for the developer.
- **`docs/legion-go-2.md`:** 'Install it' says how to install `devel` from the devel
  `.flatpakref`, next to the release, and that `flatpak update` then brings every green merge
  to `main`. It replaces the steps for downloading a CI bundle of a push to `main` with that, and
  keeps them for pull requests' bundles, which still install by hand. It tells an owner who
  installed `devel` from a bundle to reinstall it once from the devel `.flatpakref`. The backup
  advice says to back up before a `flatpak update` that brings a change to a data file. It says
  that `flatpak info io.github.marc0der.Shuriken//devel` and the session report's app version
  name the installed commit.
- **`AGENTS.md`:** the 'Release' section says that every green push to `main` publishes `devel`
  through the `Devel` workflow, which agents never start, and that the `devel` tag and
  prerelease belong to that workflow alone. `devel` moves with every green push, so a clone
  fetches tags with `git fetch --tags --force`, and nobody pushes a `devel` tag.
- **`rules/diagnostics.md`:** RULE-003 says that a devel bundle's app version is its devel
  version.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- Tests check that the devel version is built from a version and a commit as Terms says, that a
  devel build reports it in the session report's `app` line and a build outside Flatpak reports
  the `Cargo.toml` version, and that the devel metainfo entry is added at the top of `<releases>`
  with the commit's UTC date and leaves the other entries as they are.
- Tests check that the devel `.flatpakref` matches the release one except for `Branch=devel`.
- Tests check that `Devel` runs only after the `CI` workflow completes for a push to `main` with
  success, that it is not started by hand, and that its concurrency group queues rather than
  cancels.

**In CI**

- `actionlint` passes on the changed and new workflows, and `shellcheck` on the changed scripts.
- A step of the Flatpak job checks that, on `devel`, the built repository's metainfo starts with a
  `<release version="<devel version>" date="<YYYY-MM-DD>" type="development"/>` entry for the
  checked-out commit, and that on `stable` it has no such entry. The job passes, linting included.
- After the change merges, the `Devel` run of its green push publishes the devel prerelease, and
  the `Repository` run that follows checks and deploys both `stable` and `devel`, its summary
  naming both.

**By the owner, on the Legion Go 2**

- With the release installed from the repository, installing the devel `.flatpakref` adds
  `devel`; `flatpak list --user --app` lists both branches, and both are from the remote
  `shuriken`.
- After the next green merge, `flatpak update --user` updates `devel` to it and leaves `stable`
  alone, and `flatpak info io.github.marc0der.Shuriken//devel` shows that merge's devel version on its
  `Version:` line.
- The session report of a run from the devel shortcut names the devel version of the installed
  commit; one from the release shortcut names the release's version.
- Discover lists the devel version for the devel install.

## Decisions

- **The same repository, on the branch `devel`.** One remote, one key, one site; an owner who has
  the release installed adds `devel` with one install. Chosen over a second repository, which
  needs a second remote (owner, 18 Dec 2026).
- **Only the newest devel build.** `devel` is for trying `main` on the device, not for keeping
  history; going back means starting the release, or waiting for the next merge (owner, 18 Dec
  2026).
- **A rolling prerelease holds the bundle.** The `Repository` workflow rebuilds the whole site
  from GitHub releases (011, Decision 'Rebuilt from the releases'), so the devel bundle needs a
  home that outlives a CI run. Chosen over reading the newest CI artifact, which expires: a quiet
  spell longer than the artifact's retention would leave nothing to rebuild `devel` from (owner,
  18 Dec 2026).
- **A workflow of its own, after a green push.** Publishing waits for every CI job, so `devel`
  is never a build that failed a CI job. CI cannot run Layer B (`cargo xtask ui-check`), so a
  devel build has passed Layer A but may not have passed Layer B. It is not a job inside `CI`, because the `Release`
  workflow requires every job of the release commit's `CI` run to pass (010 FR-5 and FR-9): a
  failed publication must never hold up a release (owner, 18 Dec 2026).
- **Newest commit only, else skip.** A run whose commit is no longer the tip of `main` publishes
  nothing, so an out-of-order finish can never put an older build on `devel` (owner, 18 Dec
  2026).
- **Shared data, the backup advice moves.** 013's one app ID stands. The owner is the only devel
  user and knows when a merge changes a data file, so the guide's advice to back up moves from
  installing a bundle to running `flatpak update` (owner, 18 Dec 2026).
- **For the owner, in the device guide.** The README keeps sending users to the release (owner,
  18 Dec 2026).
- **A devel `.flatpakref`.** One click in Discover installs `devel`, as the release's does
  (owner, 18 Dec 2026).
- **The devel version names the commit.** `<version>+devel.<commit>` uses semver build metadata:
  it says the build follows `<version>` without guessing whether the next release is a patch or
  a minor one, and the session report and Discover then name the exact build. Chosen over a
  pre-release suffix such as `-devel`, which sorts before `<version>`. Every devel bundle is
  marked, CI's and the local one, as 013 defines a devel bundle (owner, 18 Dec 2026).
- **No dirty marker.** `cargo xtask flatpak` builds Shuriken's source from the checked-out commit
  and refuses a manifest or crate list with uncommitted changes (FR-12), so a local devel bundle
  is always exactly its commit (owner, 18 Dec 2026).
- **Flathub's `beta` stays for later.** Nothing here depends on Flathub, which is a later
  milestone (owner, 18 Dec 2026).
- **The filled-in manifest carries the devel version.** A build inside the Flatpak sandbox cannot
  tell which Flatpak branch it is for. So `cargo xtask flatpak`, and CI's Flatpak job on `devel`,
  add two environment variables to Shuriken's module in the filled-in manifest:
  `SHURIKEN_DEVEL_VERSION`, the devel version, and `SHURIKEN_DEVEL_DATE`, the commit's date as
  `YYYY-MM-DD`. Shuriken compiled with the first reports it as its app version (FR-9), and a
  build command of the committed manifest adds FR-10's entry to the build's copy of the metainfo
  before it is installed. Without the variables, as in a release build, neither does anything.
  The manifest lint of 009 FR-9 still reads the committed manifest (plan, 18 Dec 2026).
- **The commit's day is its committer date.** FR-10's date is the day the commit was made, its
  committer date in UTC, which for a merged pull request is the day of the merge. Assumption: the
  owner wants the day the build reached `main`, not the day its change was first written (plan,
  18 Dec 2026).
- **The prerelease's body names the version on a line of its own.** The body of FR-4 holds the
  lines `Commit: <hash>` and `Version: <devel version>`. The `Repository` run reads the devel
  version it checks (FR-6) from the `Version:` line; a devel prerelease whose body has no such
  line counts as a devel bundle that cannot be checked (plan, 18 Dec 2026).
- **A run for anything but a green push is skipped.** GitHub starts a workflow that follows
  another for every completed run of it, whatever its outcome. So 'does not run' (FR-2) means
  that the run's only job is skipped: it changes nothing, and it neither waits in the queue of
  FR-2 nor replaces a run that waits there. Assumption: GitHub decides whether a job is skipped
  before it queues the job (plan, 18 Dec 2026).
- **A `Devel` run fails unless `devel` was published.** The run fails when the `Repository` run
  it started fails, is cancelled, or publishes `stable` only (FR-6), and its summary says which
  (FR-5). A cancelled rebuild does not count as published, because the run cannot see the
  `Repository` run that replaced it. The devel prerelease stays as it is in each case (plan,
  18 Dec 2026).
