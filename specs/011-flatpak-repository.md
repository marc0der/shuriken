---
id: "011"
title: "Flatpak Repository"
status: implemented
created: 2026-12-16
amends: ["009", "010"]
---

# 011: Flatpak Repository

Dec 16, 2026 · @Marco Vermeulen

## Summary

Shuriken gets its own Flatpak repository, signed with the owner's key and served from this
repository's GitHub Pages. A user installs Shuriken once from a `.flatpakref` link, and from then
on every release reaches them through `flatpak update` or their software centre, as Flathub apps
do. Every release rebuilds the repository from the bundles attached to the kept releases,
so the releases stay the one source of truth and nothing binary is stored in Git. The app moves to
the Flatpak branch `stable`, the branch Flathub uses.

It builds on `specs/010-versioned-releases.md`, which must be implemented first: the repository
holds the bundles that spec's releases publish.

This amends one clause each of `specs/009-flatpak-package.md` and
`specs/010-versioned-releases.md`:

- It amends 009's Decision 'The filled-in manifest': `cargo xtask flatpak` bundles the branch
  `stable`, passing `stable` as the last argument of `flatpak build-bundle`.
- It amends FR-8: the run's summary also reports the repository's publication (FR-7 here).

## Scope

**In scope**

- The signed Flatpak repository on GitHub Pages, with the five kept releases (FR-1 to FR-3).
- The `.flatpakrepo` and `.flatpakref` files that add the repository and install the app (FR-4 and
  FR-5).
- The `Repository` workflow, started by the `Release` workflow and by hand (FR-6 and FR-7).
- The Flatpak branch `stable` for every bundle (FR-2).
- Updates through `flatpak update` and software centres (FR-8).
- Installing from the repository, in the README and the Legion Go 2 guide (Changes to other
  documents).

**Out of scope**

- A website. The site's root is kept free for one; a later spec builds it (see Decisions, 'The
  site root is kept for a website').
- Submitting to Flathub, and keeping both Flathub and this repository. A later spec covers them,
  once the app has matured.
- Beta or nightly channels, and any architecture other than x86_64.
- A custom domain and mirrors.
- Creating the signing key and turning on GitHub Pages, which are the owner's (Owner setup).
- Moving users who installed from a bundle. They reinstall once from the repository (Changes to
  other documents).

## Terms

- **Repository:** the Flatpak repository this spec adds: a folder of signed, content-addressed
  files that Flatpak downloads apps and updates from, served over HTTPS.
- **Site:** what this repository's GitHub Pages serves, at `https://marc0der.github.io/shuriken/`.
- **Kept releases:** the five published GitHub releases with the highest versions, or all of them
  when there are fewer than five.
- **Signing key:** a GPG key of the owner's that signs the repository. Its private half is the
  repository secret `FLATPAK_GPG_KEY`; its public half is committed to this repository.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Repository | The site serves the repository at `https://marc0der.github.io/shuriken/flatpak/repo/`. It holds one app, `app/io.github.marc0der.Shuriken/x86_64/stable`, with one commit per kept release. Each commit has no parent, so adding or dropping a release changes no other commit, and the ref points at the highest version, which is what installs and updates get. It offers static deltas from each kept release's commit to the newest, so an update downloads what changed rather than the whole app. The run's summary lists each kept version's commit, for `flatpak update --commit`. It also holds the AppStream data of the newest version (`appstream/x86_64` and `appstream2/x86_64`), signed like the app's commits. A run over the same kept releases publishes the same commits: each commit takes its timestamp, subject, body and metadata from its bundle, and nothing from the run. |
| FR-2 | Branch | Every bundle of `specs/009-flatpak-package.md` (the local build, CI and releases) is on the Flatpak branch `stable`. A kept release whose bundle is on another branch, as 0.1.0's is on `master`, is published on `stable` as a new commit of the same files, bound to `app/io.github.marc0der.Shuriken/x86_64/stable`. |
| FR-3 | Signing | Every commit and the repository's summary are signed with the signing key. The public key is committed at `flatpak/repository-key.asc`. When `FLATPAK_GPG_KEY` is missing, the run stops before it deploys anything, with an error naming the secret. |
| FR-4 | Repository file | The site serves `https://marc0der.github.io/shuriken/flatpak/shuriken.flatpakrepo`, titled `Shuriken`, with the repository's URL, Shuriken's homepage and the public key. |
| FR-5 | Install file | The site serves `https://marc0der.github.io/shuriken/flatpak/io.github.marc0der.Shuriken.flatpakref`, which installs `io.github.marc0der.Shuriken` on branch `stable` from the repository, suggests the remote name `shuriken`, carries the public key, and names Flathub (`https://dl.flathub.org/repo/flathub.flatpakrepo`) as where the runtime comes from. `flatpak install --user <that URL>` installs Shuriken and, when missing, the runtime and both remotes. |
| FR-6 | Repository workflow | A workflow named `Repository` rebuilds the repository from the bundles attached to the kept releases and deploys the site with them. It is started by the `Release` workflow (FR-7) and by hand from GitHub, with no inputs; nothing else starts it. It never runs two at once: a second run waits for the first. It uses the workflow's own `GITHUB_TOKEN` and the signing key, and no other secret. |
| FR-7 | Release | Once the `Release` workflow has published its GitHub release, it starts the `Repository` workflow's rebuild. A failed rebuild never undoes the release: the GitHub release and its bundle stand. The release run's summary (010 FR-8) also says whether the repository was published, with the `.flatpakref` URL, or, when it failed, that re-running the failed job or starting `Repository` by hand publishes it. |
| FR-8 | Updates | A user who installed from the `.flatpakref` gets each new release through `flatpak update`, and through a software centre that shows Flatpak updates, such as KDE Discover, once the `Repository` run that follows the release has finished. Their watch progress and settings are kept. |
| FR-9 | Check before deploy | Before it deploys, the run checks the rebuilt repository: it has one app commit per kept release, not counting AppStream commits, the newest commit is the highest version, and every commit's signature verifies with the committed public key, and every commit on `stable` is bound to `app/io.github.marc0der.Shuriken/x86_64/stable`. When any check fails, the run stops without deploying, and the site keeps what it served before. |
| FR-10 | Summary | The `Repository` run's summary names the versions the repository now holds, newest first, and the `.flatpakref` URL; or, for a run that stopped, the step that failed, and that the site is unchanged. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| No GitHub release is published yet | The run stops before it deploys, saying there is nothing to publish. |
| A kept release has no `.flatpak` bundle attached | The run stops before it deploys, naming the release. |
| More than five releases are published | Only the five highest versions are kept. Older versions leave the repository, and their bundles stay on their GitHub releases. A user can no longer roll back to them through the repository. |
| A kept release's bundle is on the branch `master` (0.1.0) | It is published on `stable` (FR-2). |
| `FLATPAK_GPG_KEY` is missing | The run stops before it deploys, naming the secret (FR-3). |
| GitHub Pages is not turned on, or does not publish from GitHub Actions | The deploy fails, and the summary says to set the Pages source to GitHub Actions in the repository's settings. |
| A user installed Shuriken from a bundle, not from the repository | They get no updates from the repository until they run `flatpak install --user --reinstall <.flatpakref URL>` once; installing a bundle over a repository install stops them until that is run again (Changes to other documents). Their data is kept: it belongs to the app ID, not to the branch or the remote. |
| `Repository` is started by hand while a release runs | If the release's rebuild is running or queued, it waits for it, then rebuilds from the same releases; otherwise it runs at once, and the release's rebuild deploys again after it. |
| The signing key is replaced | The owner starts `Repository` by hand to re-sign everything with the new key. Users who added the repository with the old key import the new one with `flatpak remote-modify --user --gpg-import=<key file> shuriken`, as the README says. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Duration | A `Repository` run with five kept releases takes under 10 minutes. |
| NFR-2 | Size | The site stays under 300 MB with five kept releases, well within GitHub Pages' 1 GB limit. |
| NFR-3 | One command | Installing needs one command or one click on the `.flatpakref`; updating needs nothing beyond `flatpak update` or the software centre. |

## Owner setup

Before this spec is implemented, the owner:

- creates the signing key: an ed25519 signing key without expiry or passphrase, used for nothing
  else; stores its private half as the repository secret `FLATPAK_GPG_KEY` and keeps a backup
  offline;
- commits its public half at `flatpak/repository-key.asc`.

Before the first `Repository` run, the owner:

- sets the source of this repository's GitHub Pages to GitHub Actions.

The implementation reads the public key from `flatpak/repository-key.asc` and never creates a key.

## Changes to other documents

Made in the same change as the implementation, so the documents never disagree with the code on
`main`:

- **`README.md`:** 'Install' leads with the repository: `flatpak install --user` with the
  `.flatpakref` URL, and updates through `flatpak update` or the software centre. The bundle on
  each GitHub release stays as the second way, without updates. A user who installed a bundle runs `flatpak install --user --reinstall <.flatpakref URL>` once to get updates; installing a bundle over a repository install stops them until that is run again. Adding the repository alone is `flatpak remote-add --user shuriken https://marc0der.github.io/shuriken/flatpak/shuriken.flatpakrepo`.
- **`docs/legion-go-2.md`:** 'Get the bundle' and 'Install it' lead with the repository; the
  shortcut's launch options in 'Add it to Steam' and 'Run the first-frame probe' say
  `--branch=stable`; 'Keep the runtimes current' says that `flatpak update --user` updates
  Shuriken, which is in the user installation, and that over SSH `sudo flatpak update` updates
  only the system's runtimes, so both are run. 'Install it' says that installing a bundle over a
  repository install, as when testing a CI bundle, stops updates until
  `flatpak install --user --reinstall <.flatpakref URL>` is run again. It also says how to move an install from a bundle to the repository: install from the
  `.flatpakref`, uninstall the `master` branch, and change the Steam shortcut to
  `--branch=stable`.
- **`AGENTS.md`:** the 'Release' section adds that the `Release` workflow publishes the repository
  through the `Repository` workflow; agents never deploy the site by hand, and never handle the
  signing key.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- The manifest sets `default-branch: stable` and has no `branch` key, which Flathub's linter
  rejects. CI passes `branch: stable` to the builder action, and `cargo xtask flatpak` bundles the
  branch `stable`. Tests check the manifest's `default-branch` and that it has no `branch`, the
  action's `branch` input in `.github/workflows/flatpak.yml`, and the branch argument of the local
  `flatpak build-bundle` command.
- A test checks that `flatpak/repository-key.asc` holds one `PGP PUBLIC KEY BLOCK` whose CRC-24 matches its body, and that the `GPGKey=` value of both files equals that body's base64, joined without line breaks and without the checksum line. Both files are committed under
  `flatpak/`, and the site serves them as they are.
- A test checks that the install file names `io.github.marc0der.Shuriken`, the branch `stable`,
  the repository's URL and Flathub as the runtime's source.

**In CI**

- `actionlint` passes on the new and changed workflows, as CI's Check job runs it.

**By the owner, on GitHub and the Legion Go 2** (no test can run a deployment)

- After the owner setup, a `Repository` run started by hand publishes the site, and its summary
  names 0.1.0. `flatpak remote-info --user shuriken io.github.marc0der.Shuriken//stable`, after
  adding the `.flatpakrepo`, shows version 0.1.0.
- On the Go 2, installing from the `.flatpakref` installs Shuriken on `stable`. After uninstalling
  the `master` install and changing the Steam shortcut to `--branch=stable`, Shuriken starts from
  Gaming Mode with the watch progress it had, and the report's `app:` line says
  `version=0.1.0`.
- The next release's run (0.1.1 or later) ends with the repository published, and its summary says
  so. On the Go 2, `flatpak update --user` then offers and installs that version, Discover in
  Desktop Mode lists it as an update before that, and the report's `app:` line shows the new
  version.
- A `Repository` run with `FLATPAK_GPG_KEY` removed stops with the error of FR-3, and the site is
  unchanged.

## Decisions

- **Rebuilt from the releases, on this repository's Pages.** Each run makes a new commit of each kept release's
  bundle files, bound to `stable`, in a new repository, and deploys it. Nothing binary is committed to Git, no
  second repository or token is needed, and the GitHub releases stay the one source of truth.
  Chosen over a separate repository with a `gh-pages` branch, which needs a second token, and over
  a `gh-pages` branch here, which would add each release's bundle to this repository's Git
  history for good (owner, 16 Dec 2026).
- **Five releases are kept.** Enough to roll back a few versions, and the site stays far under
  Pages' 1 GB limit. Older bundles stay on their GitHub releases (owner, 16 Dec 2026).
- **A failed publication leaves the release standing.** Rebuilding from the releases needs the
  GitHub release first. A user of the repository just gets the update later, after a re-run
  (owner, 16 Dec 2026).
- **The owner's key, without a passphrase.** The owner creates the key and keeps its backup; a
  passphrase would only be a second secret next to the first (owner, 16 Dec 2026).
- **The branch `stable`.** Flathub uses `stable`, so a later Flathub install has the same ref and
  the same Steam launch options. Moving the Go 2 to the repository needs one reinstall anyway,
  which makes this the cheapest moment to switch (owner, 16 Dec 2026).
- **A separate `Repository` workflow, also run by hand.** Re-running a failed job works only for
  30 days, and some fixes, such as a new signing key, need a rebuild without a new release
  (owner, 16 Dec 2026).
- **The site root is kept for a website.** The owner plans a website at the site's root, so the
  Flatpak files live under `/flatpak/`. A GitHub Pages deployment replaces the whole site, so the
  website's spec must deploy the repository's files with it, or have the `Repository` workflow
  deploy both (owner, 16 Dec 2026).
- **Flathub supplies the runtime.** The install file names Flathub as the runtime's source, so
  the repository holds only Shuriken, and the freedesktop runtime and its codecs-extra extension
  update from Flathub as they do today.
