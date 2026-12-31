---
id: "028"
title: "Screenshot Host"
status: implemented
created: 2026-12-27
amends: ["009"]
---

# 028: Screenshot Host

Dec 27, 2026 · @Marco Vermeulen

## Summary

The Flatpak build fails now and then with `appstream-missing-screenshots`, although the
screenshot exists and its URL answers. It failed three times on 27 Dec 2026: on the 0.4.0
release commit, which took three attempts, on the merge of 027, and on the first commit of this
change, which left the URL as it was.

The cause is the download of the screenshot during the build. With
`--mirror-screenshots-url` (009 FR-9), `appstreamcli compose` downloads each screenshot of the
metainfo to mirror it. When the download fails, compose tries four times within the same second,
then leaves the screenshot out of the catalogue, prints `Success!` and exits 0; only the lint of
the built repository fails. The screenshot is served by `raw.githubusercontent.com`, which limits
requests that carry no token per address, and GitHub's runners share their addresses. Reproduced
locally: a server that answers `429 Too Many Requests` gives exactly this result, and compose's
hints, which the build does not keep, read `screenshot-download-error`, `Unexpected status code:
429`.

From now on the screenshot is served by jsDelivr, a CDN that serves a file of a GitHub repository
at a commit, and CI checks every screenshot URL before the build, so a host that does not answer
fails the build with the URL and its status.

It needs `specs/009-flatpak-package.md` implemented first.

This spec overrides:

- `specs/009-flatpak-package.md`: it amends FR-5: the screenshot's URL is a jsDelivr URL that
  names the commit (FR-1). It amends FR-9: CI checks the screenshot URLs before the build (FR-2).
  It replaces the decision 'The screenshot': the image stays, its URL changes (FR-1).

## Scope

**In scope**

- The host of the metainfo's screenshot URLs.
- A check of those URLs in CI, before the build.

**Out of scope**

- Which image is the screenshot, and how many there are.
- The mirroring itself: CI still mirrors the screenshots as Flathub does (009 FR-9).
- Retrying a failed build.

## Terms

- **jsDelivr URL:** `https://cdn.jsdelivr.net/gh/marc0der/shuriken@<commit>/<path>`, where
  `<commit>` is a full 40-character commit hash and `<path>` the file's path in the repository at
  that commit. jsDelivr serves that file, unchanged, from its CDN.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | URL | Amends 009 FR-5: every screenshot of the metainfo is linked by a jsDelivr URL. The image is still one already on `main`, and its URL still names its commit. The screenshot stays `tests/snapshots/tv-1080/seasons.png` at commit `b2a74208e27216428162d87e06aea13743a994ee`: `https://cdn.jsdelivr.net/gh/marc0der/shuriken@b2a74208e27216428162d87e06aea13743a994ee/tests/snapshots/tv-1080/seasons.png`. |
| FR-2 | Check | Amends 009 FR-9: before it builds the bundle, the Flatpak workflow fetches every screenshot URL of the committed metainfo. A URL that does not answer with HTTP 200 after five tries, 5 s apart, fails the build with an error that names the URL and the last status or error. So a host that does not answer fails as such, not as `appstream-missing-screenshots` after the build. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| jsDelivr answers slowly or with an error once | The check tries again, up to five times (FR-2). The compose step then reads the file from jsDelivr's cache. |
| jsDelivr is down | The check fails the build, naming the URL and the status (FR-2). |
| The URL names a commit or path that does not exist | jsDelivr answers 404, and the check fails the build (FR-2). |
| A new screenshot is added | It gets a jsDelivr URL of a commit on `main`, as FR-1 says, and the check fetches it too. |
| The check passes, then compose's own download fails | The repository lint still fails with `appstream-missing-screenshots`. Not expected: jsDelivr serves a file at a commit from its cache, with no limit per address. |

## Changes to other documents

None: no rule, the README or `AGENTS.md` names the screenshot's host.

## Acceptance criteria

**Automated** (the full verification command, and CI)

- A test of `tests/flatpak.rs` reads the metainfo: it holds at least one screenshot, and every
  `<image>` is a jsDelivr URL of `marc0der/shuriken` with a 40-character commit hash (FR-1).
- The Flatpak workflow's check step runs before the build step and fetches every `<image>` of
  the metainfo (FR-2). A test of `tests/flatpak.rs` pins that order.
- The Flatpak job passes on the pull request that makes this change.

**By the owner**

- Over the following builds on `main`, no Flatpak build fails with
  `appstream-missing-screenshots`.

## Decisions

- **jsDelivr.** It keeps what 009 asks of the URL, a commit named in it, and serves files of a
  public repository at a commit from a CDN, cached for a year, with no limit per address. The
  image it serves is the file at that commit, byte for byte (checked on 27 Dec 2026). Chosen over
  serving the image from Shuriken's own site on GitHub Pages, which would need the Repository
  workflow to publish it on every deploy and a change in two steps, and over building again when
  the screenshot is missing, which slows a failed build by minutes and keeps the host that fails.
  The cost is a host outside GitHub (owner, 27 Dec 2026).
- **A check before the build.** Compose hides a failed download behind `Success!`, and the build
  does not keep its hints. The check makes a host problem show as one, and its five tries ride out
  a short outage. Assumption: a URL that answers the check also answers compose a few minutes
  later (owner, 27 Dec 2026).
