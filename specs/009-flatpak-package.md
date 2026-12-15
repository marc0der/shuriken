---
id: "009"
title: "Flatpak Package"
status: implemented
created: 2026-12-14
amends: ["001"]
---

# 009: Flatpak Package

Dec 14, 2026 · @Marco Vermeulen

## Summary

Shuriken is packaged as a Flatpak, `io.github.marc0der.Shuriken`, built from this repository. One
command builds it locally and CI builds it on every pull request, so the package is ready to be
submitted to Flathub. It plays with zero-copy hardware decoding inside the sandbox, as the
development build does. Two changes to Shuriken make the package usable without a launch script:
inside Gamescope it stays on X11 unless asked for Wayland, and without a folder argument it opens
the user's Videos folder. A player that cannot start is reported as an error, never as a crash.

A spike on the Legion Go 2 on 14 Dec 2026 proved the approach before this spec was written (see
Decisions, 'The spike').

This amends three clauses of `specs/001-steel-thread.md`:

- It replaces FR-18: inside Gamescope, Shuriken connects as an X11 app unless `SHURIKEN_WAYLAND`
  is set, and still sizes the window to the screen (FR-10 and FR-11 here).
- It amends FR-1: the media folder is still the first command-line argument, and without one it
  is the user's Videos folder (FR-6 here).
- It replaces the 'No folder argument' row of its Errors and edge cases with the rows below.
- It amends the 'Error lines' decision: without an argument, `<text>` is `usage: shuriken <media-folder>` only when no Videos folder is configured.

It needs `specs/008-gamepad-discovery.md` implemented first: inside a Flatpak, gilrs watches
`/dev/input`, and only 008's gamepad test keeps the touchscreen from steering the focus.

## Scope

**In scope**

- The Flatpak manifest, the desktop entry, the AppStream metainfo and the icon (FR-1 to FR-5).
- The sandbox permissions (FR-3).
- An offline build, as Flathub requires (FR-7).
- A local build command and a CI job that builds and checks the bundle (FR-8 and FR-9).
- X11 by default inside Gamescope (FR-10 and FR-11).
- The Videos folder when no folder is given (FR-6).
- A clear error when the player cannot start (FR-12).
- The development guide for running the Flatpak on the Legion Go 2 (Changes to other documents).

**Out of scope**

- Submitting to Flathub, and the `flathub/io.github.marc0der.Shuriken` repository with its update
  pull requests. The submission is the owner's; the update automation is a later spec, once the
  app is accepted.
- Versioned releases, tags and GitHub releases. A later spec covers them.
- The final icon artwork, which the owner supplies (FR-5).
- Building FFmpeg inside the package (see Decisions, 'FFmpeg from the runtime').
- An AppImage, a Snap, and any architecture other than x86_64.
- Showing the player start error on screen. It goes to stderr and the report (FR-12).
- Adding the Flatpak to Steam automatically.
- Any change to how Steam handles controllers, including the input loss after a host-side
  Bluetooth disconnect recorded in `specs/008-gamepad-discovery.md`, Decisions.

## Terms

- **Bundle:** a single `.flatpak` file that installs the app with `flatpak install --user <file>`.
- **Runtime:** the shared libraries the app runs on, `org.freedesktop.Platform` version 26.08,
  installed once per device and updated apart from the app.
- **codecs-extra:** the runtime extension `org.freedesktop.Platform.codecs-extra`, which adds the
  H.264 and HEVC decoders the base runtime leaves out. Flatpak installs it with the runtime.
- **Videos folder:** the folder `XDG_VIDEOS_DIR` names in `user-dirs.dirs` under
  `$XDG_CONFIG_HOME` (default `~/.config`), usually `~/Videos`. None is configured when the file or
  that line is missing, or when the line names the home folder itself, which is how xdg-user-dirs
  marks a disabled folder.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Package | The app ID is `io.github.marc0der.Shuriken`. The package runs on the freedesktop runtime 26.08 and its command is `shuriken`, which takes the same arguments as the development build. The package is x86_64 only. |
| FR-2 | Playback | Inside the Flatpak, H.264 and HEVC play with zero-copy hardware decoding wherever the development build has it, on the runtime's FFmpeg with codecs-extra. The package ships libmpv and the libraries it needs that the runtime lacks, and no FFmpeg of its own. |
| FR-3 | Permissions | The sandbox gets exactly these permissions: the GPU and input devices (`--device=dri` and `--device=input`), the Videos folder read-only (`--filesystem=xdg-videos:ro`), X11 and Wayland (`--socket=x11`, `--socket=wayland`), audio (`--socket=pulseaudio`) and IPC (`--share=ipc`). It has no network access. The manifest also requires Flatpak 1.16.0 (`--require-version=1.16.0`), the first stable release with `--device=input` (see Decisions, '`--device=dri` and `--device=input`'). A permission is added only with its reason in Decisions. |
| FR-4 | Desktop entry | A desktop entry named `Shuriken` starts the app without arguments, so it opens the Videos folder (FR-6). Its categories are `AudioVideo`, `Video` and `Player`, and it passes `desktop-file-validate`. |
| FR-5 | Metainfo and icon | The AppStream metainfo gives the name, a one-line summary, a description taken from the README's opening, the developer, the licence (MIT), the project and issue URLs, an OARS content rating with no content, at least one screenshot: an image already on `main`, linked by a URL that names its commit, and one `release` entry per version, starting with the version in `Cargo.toml`. It passes `appstreamcli validate`. The package installs a scalable icon. Until the owner supplies the final artwork, the icon is a placeholder: a four-pointed shuriken in `Theme.focus-fill` (#f5f5f7) on a rounded square of `Theme.background` (#0a0a0c), from `ui/theme.slint`. |
| FR-6 | Default folder | Without a folder argument, Shuriken opens the Videos folder, in or out of the Flatpak. With one, it opens that folder, as before. |
| FR-7 | Offline build | The package builds without network access: every source, the Rust crates included, is listed in the manifest with a checksum or commit. Shuriken's own source is a `git` source of the checked-out repository. The committed manifest leaves out its `commit`, and `cargo xtask flatpak` and CI build a copy with the checked-out commit filled in. The crate list is generated from `Cargo.lock` by `cargo xtask flatpak-sources`, and a check fails when the two disagree. |
| FR-8 | Local build | `cargo xtask flatpak` builds the bundle into `target/flatpak/io.github.marc0der.Shuriken.flatpak`, using `shell.nix` for its tools, and prints the bundle's path. It works on the development machine (NixOS). |
| FR-9 | CI | On every pull request and push to `main`, CI builds the bundle from the filled-in manifest, mirroring the screenshots into the repository as Flathub does (`--mirror-screenshots-url=https://dl.flathub.org/media`), runs `flatpak-builder-lint` on the committed manifest and the built repository, with the single exception of Decisions, 'One lint exception', `desktop-file-validate` and `appstreamcli validate`, and keeps the bundle as a workflow artifact. Any failure fails the check. |
| FR-10 | Gamescope | When `GAMESCOPE_WAYLAND_DISPLAY` is set and `WAYLAND_DISPLAY` is not, Shuriken stays on X11 unless `SHURIKEN_WAYLAND` is set to a non-empty value; an empty value counts as unset, as for `SHURIKEN_X11`. With `SHURIKEN_WAYLAND` set, it sets `WAYLAND_DISPLAY` to Gamescope's display, as it did before this spec. `SHURIKEN_X11` keeps X11 even when `SHURIKEN_WAYLAND` is set. Outside Gamescope nothing changes. |
| FR-11 | Report: platform | The `platform` line keeps its keys (`rules/diagnostics.md`, RULE-002) and gains `wayland_requested=yes` or `no` as its last key, which says whether `SHURIKEN_WAYLAND` is set. `wayland_switch=yes` still means `WAYLAND_DISPLAY` was set to Gamescope's display, and `x11_forced=yes` still means `SHURIKEN_X11` is set. |
| FR-12 | Player start | When the player cannot start, Shuriken writes `Error: player: <reason>` to stderr and the report, finishes writing the report, and exits with status 1 before opening a window. It never ends by a signal. When mpv logged a fatal message while starting, `<reason>` includes it, such as `libavcodec: build version 62.28.104 incompatible with runtime version 62.28.102`. |

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| No folder argument, and a Videos folder exists | Shuriken opens the Videos folder (FR-6). |
| No folder argument, and no Videos folder is configured or it does not exist | `Error: <path>: <reason>` for the folder it tried, or `usage: shuriken <media-folder>` when none is configured, to stderr and a new report, then exit with status 1 before any window, as 001 does for a missing folder. |
| Inside the Flatpak, the folder argument is outside the Videos folder (an SD card, another drive) | The folder cannot be read, and Shuriken reports it as an unreadable folder, as 001 does. `flatpak override --user --filesystem=<path>:ro io.github.marc0der.Shuriken` gives access. |
| Inside the Flatpak, a link in the Videos folder points outside it (an SD card folder linked into `~/Videos`) | The linked folder is skipped, and the report gains an `error` line naming the link and its target. `flatpak override --user --filesystem=<target>:ro io.github.marc0der.Shuriken` gives access. |
| The runtime on the device is older than the one the package was built on | mpv refuses to start, and Shuriken reports it by FR-12. `flatpak update` fixes it. |
| codecs-extra is not installed | An H.264 or HEVC file fails to play even when its audio could play: Shuriken returns to the list with `Could not play <name>: <reason>` and writes an `error` line. Other codecs play. |
| Launched by Steam inside the Flatpak | `flatpak run` drops Steam's `LD_PRELOAD`, so Steam's overlay is not in the process. The physical pad Steam reads is listed with `ignored=yes` and gives no input; Steam's virtual pads give it (`specs/008-gamepad-discovery.md`, Decisions). |
| `SHURIKEN_WAYLAND` and `SHURIKEN_X11` both set | X11 (FR-10). The report says `wayland_switch=no x11_forced=yes wayland_requested=yes`. |
| A Wayland desktop outside Gamescope | Wayland, as before (FR-10). |
| Inside the Flatpak, `SHURIKEN_WAYLAND` set without access to Gamescope's Wayland socket | The window cannot open, and Shuriken exits with `Error: window:`. `flatpak override --user --filesystem=xdg-run/gamescope-0 io.github.marc0der.Shuriken` gives access. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Playback in the sandbox | `specs/001-steel-thread.md` NFR-1 to NFR-4 hold for the Flatpak on the Legion Go 2 in Gaming Mode, for 1080p H.264 and 1080p HEVC, with `hwdec=vaapi`. |
| NFR-2 | Bundle size | The bundle is under 30 MB. The spike's was 13 MB. |
| NFR-3 | CI time | The Flatpak job takes under 30 minutes when only Shuriken's own code changed since its last run. |

## Changes to other documents

Made in the same change as the implementation, so the documents never disagree with the code on
`main`:

- **`rules/platform.md`:**
  - RULE-004 becomes: "When `GAMESCOPE_WAYLAND_DISPLAY` is set and `WAYLAND_DISPLAY` is not, stay on
    X11 unless `SHURIKEN_WAYLAND` is set; with it set, and `SHURIKEN_X11` not set, set
    `WAYLAND_DISPLAY` to its value. Do this as the first statement of `main`…" with the rest of its
    text kept, except that the *Why*'s 'Wayland is the default inside Gamescope.' becomes 'X11 is
    the default inside Gamescope.' Its *Why* gains: Steam Gaming Mode on the Legion Go 2 shows the window only over X11,
    and a Flatpak started from Steam has no launch script to set `SHURIKEN_X11`.
  - The ✅ example switches only when `SHURIKEN_WAYLAND` is set and `SHURIKEN_X11` is not, and the
    TL;DR's 'Must switch to Gamescope's Wayland server and size the window to the screen' becomes
    'Must stay on X11 inside Gamescope unless asked, and size the window to the screen'.
  - Add a Should Have rule: build libmpv in the Flatpak against the runtime's FFmpeg, with
    codecs-extra for H.264 and HEVC; never ship an FFmpeg in the package. *Why:* it keeps the
    package to a few small modules and lets the runtime's security updates reach the codecs; the
    cost is that the package needs a runtime at least as new as the one it was built on.
  - Add a Should Have rule: the Flatpak's permissions are those of
    `specs/009-flatpak-package.md`, FR-3; a new one needs its reason recorded in a spec.
- **`rules/diagnostics.md`:** RULE-003's "Gamescope detection and Wayland switch" becomes "Gamescope
  detection, whether Wayland was requested, and the Wayland switch".
- **`docs/legion-go-2.md`:**
  - The launch scripts drop `SHURIKEN_X11=1`, and its 'Why' bullet is replaced by one saying
    Shuriken stays on X11 inside Gamescope by itself.
  - Section 6's `display:` check no longer says the launch script sets `SHURIKEN_X11=1`.
  - A new section, 'Run the Flatpak build', covers: building the bundle with `cargo xtask flatpak`
    or taking it from a CI run; copying it to the Go and installing it with `flatpak install --user`;
    adding a Steam shortcut whose target is `flatpak` with the launch options
    `run io.github.marc0der.Shuriken`; where the report is (`~/.var/app/io.github.marc0der.Shuriken/data/shuriken/`);
    and keeping the runtimes current with `flatpak update`, which over SSH needs `sudo`, because
    polkit refuses system changes from a session that is not logged in on the device.
- **`AGENTS.md`:** the Verify section says `shell.nix` also provides `flatpak-builder` for
  `cargo xtask flatpak`, that the bundle is built in CI, not by the verification command, and
  that after any `Cargo.lock` change the crate list is regenerated with
  `cargo xtask flatpak-sources`, whose tools `shell.nix` provides.
- **`README.md`:** the Repository guide gains a row for the folder that holds the Flatpak files.

## Acceptance criteria

**Automated** (`cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && cargo xtask ui-check`)

- FR-10 and FR-11 have tests for every combination of `GAMESCOPE_WAYLAND_DISPLAY`,
  `WAYLAND_DISPLAY`, `SHURIKEN_WAYLAND` and `SHURIKEN_X11` being set: the decision, and the
  all four keys of the `platform` line.
- FR-6 has tests with a fixture Videos folder: no argument opens it; an argument wins over it; no
  configured Videos folder gives the usage error; a configured folder that does not exist gives
  the `<path>: <reason>` error.
- FR-12 has a test where the player fails to start with a fatal message: the report holds the
  `Error: player:` line with that message, and the exit status is 1.
- The exit guard of FR-12 has a test in a child process: a process exit while mpv starts ends with
  status 1 and the `Error: player:` line (see Decisions, 'A start check and an exit guard').
- FR-3 has a test: the manifest's `finish-args` are exactly its list.
- The link row of Errors and edge cases has a scan test with a link to a missing folder: the scan
  records the link with its target and goes on.
- The codecs-extra row has a test with a file whose video cannot play and whose audio can: the
  file fails with the reason of Decisions, 'A file whose video cannot play fails'.
- `cargo xtask flatpak` has tests for its command parsing, as the other xtask commands do.
- The FR-7 check is a test in `cargo test --workspace` and runs without network. It fails when a
  package in `Cargo.lock` is missing from the crate list or has a different checksum or commit
  there.

**In CI** (FR-9)

- The Flatpak job is green on the pull request that adds it: the bundle builds offline, all three
  validators pass, and the bundle is under NFR-2's size.

**On a device** (verified by the owner from the session report, `rules/platform.md`, Quality
Gates)

- Legion Go 2, Steam Gaming Mode, the bundle from CI installed with `flatpak install --user`,
  started from a Steam shortcut with `run io.github.marc0der.Shuriken` and nothing else: no
  environment variables and no folder argument.
  - The report's `env` line has `FLATPAK_ID=io.github.marc0der.Shuriken`, the `platform` line says
    `gamescope=yes wayland_switch=no x11_forced=no wayland_requested=no`, and `display:` says `type=x11`.
  - The library is the Videos folder.
  - A 1080p H.264 file and a 1080p HEVC file each play with `hwdec=vaapi`, within NFR-1.
  - `discovery=dev-input`, the touchscreen says `kind=other`, and tapping and swiping move the focus only as touch moves it, never drifting after the finger lifts (`specs/008-gamepad-discovery.md`).
  - With a video playing, switching the pad off on its own side and back on gives `removed` and
    `connected`, and the pad works again.
- On a desktop or laptop with a Wayland session, the Flatpak started from the app menu opens the
  Videos folder, plays a file and its report says `type=wayland`.
- A player start failure, forced on the device by installing the bundle against an older runtime
  or by any other means that makes mpv refuse to start, ends with exit status 1 and an
  `Error: player:` line naming the cause, with no core dump in `coredumpctl list`.

## Decisions

- **The spike.** Built on the development machine and run on the Legion Go 2 (Bazzite, AMD Radeon
  890M) on 14 Dec 2026, before this spec, to find out whether hardware decoding survives the
  sandbox.

  | Check | Result |
  | --- | --- |
  | Decoding | `hwdec=vaapi` with `pixfmt=vaapi` for 1080p H.264 and HEVC; mpv's log said "Using EGL dmabuf interop" |
  | Cost | `cpu` 3 to 9, `dropped(vo)` and `dropped(decoder)` 0, `avg_render_ms` 0.4 to 0.9: the same as the distrobox build |
  | Gamepads | `discovery=dev-input` chosen by gilrs, the touchscreen `kind=other`, a pad switched off and on came back |
  | Gaming Mode | `gamescope=yes`, `type=x11` with `SHURIKEN_X11=1` from a launch script, the window fitted to 1920x1200 |
  | Folder | 410 files scanned with read-only access to the Videos folder |
  | Size | A 13 MB bundle, 40 MB installed |

  The spike fetched crates over the network during the build and was given `--device=all`; this
  spec asks for an offline build and narrower device permissions.
- **FFmpeg from the runtime.** The package builds libplacebo, libass, libXpresent, libdisplay-info
  with hwdata, and libmpv itself, and takes FFmpeg from the runtime. Flathub's `io.mpv.Mpv`
  instead builds its own FFmpeg with x264, x265 and more, at the cost of many more modules and
  much longer builds. The runtime's FFmpeg has H.264 and HEVC only with codecs-extra, which
  Flatpak installs with the runtime, and in the spike libavcodec loaded from it.
- **A runtime older than the build fails, by design of mpv.** mpv refuses an FFmpeg older than the
  one it was built against. The first spike launch failed this way: the Go's system runtime was
  26.08.2 (FFmpeg 8.1.2) and the build's 26.08.6 (FFmpeg 8.1.4). Flatpak updates apps and runtimes
  together, so users rarely meet it, but when they do the report must say so (FR-12). In the
  spike, Shuriken instead ended with a segfault in a libcurl thread mpv had started, and the
  report had no `Error:` line, although the code reports a player error and exits with status 1.
  The cause, found while planning (14 Dec 2026): mpv 0.42's version check logs the fatal message
  and then calls `exit(1)` itself, inside `mpv_initialize`, so Shuriken never gets the error back.
  The exit handlers then run while mpv's own threads are still running, and one of them crashes.
  On the development machine, with a stand-in `avcodec_version` that reports an older libavcodec,
  33 of 40 launches ended with a segfault, 2 with an abort and 5 with status 1. It is the only
  `exit` in mpv's library code.
- **A start check and an exit guard.** Before it creates the player, Shuriken starts and stops a
  throwaway mpv with the player's options, after asking it for its fatal log messages.
  - If that mpv refuses to start, `<reason>` of FR-12 is `mpv could not start: <message>`, with
    several messages joined by `; `. Without a fatal message it is `mpv could not start:` and
    mpv's error text.
  - While that mpv starts, a handler registered with `atexit` catches a process exit. It writes
    the same `Error: player:` line, with the fatal messages mpv logged, or `mpv ended the process`
    when there are none, waits for the report, and ends the process with status 1 at once, before
    any other exit handler runs. With such a handler, 40 of 40 launches of the experiment above
    ended with status 1 and the message
    `libavcodec: build version 63.1.102 incompatible with runtime version 63.0.100`.
  - The check takes about 5 ms. It is apart from the player because the mpv binding destroys an
    mpv that fails to start before its messages can be read, and gives no access to it before it
    starts.
  - The handler needs the throwaway mpv and the report as process-wide state, because `atexit`
    passes its handler nothing; this is an exception to `rules/rust.md`, RULE-006, noted where
    the state is declared.
  - Rejected: reading the message from `mpv.log`, which mpv writes on a thread of its own that
    the exit can outrun.
- **Forcing a player start failure in tests.** `SHURIKEN_TEST_MPV_OPTION`, set to
  `<name>=<value>`, gives the start check one more mpv option. Only tests set it. With `o`, mpv's
  encoding output, set to a file name whose format mpv does not know (`out.nosuchformat`), mpv
  logs `format not found` as fatal and refuses to start, without writing a file. That is the
  failure the FR-12 test uses. The version mismatch itself needs a second libavcodec, so the
  suite does not make one; the exit guard is tested by a child process that ends itself while
  the guard is on (plan, 14 Dec 2026).
- **X11 by default inside Gamescope.** Steam Gaming Mode shows Shuriken's window only over X11, and
  `cargo xtask ui-check`'s Layer B already runs that way. A launch script set `SHURIKEN_X11=1`
  for the development build, but a Flatpak added to Steam has no script, and most users would not
  know to set it. With X11 as the default, `SHURIKEN_WAYLAND` keeps the Wayland switch available
  for comparison (`rules/platform.md`, RULE-103). In the Flatpak it also needs
  `flatpak override --user --filesystem=xdg-run/gamescope-0 io.github.marc0der.Shuriken`; without
  it the window cannot open and Shuriken exits with `Error: window:`. Chosen over setting `SHURIKEN_X11=1` in the
  manifest, which would also keep X11 in Gamescope and leave Wayland desktops on Wayland, because
  `SHURIKEN_X11` only blocks the Gamescope switch. It is rejected because every report would then
  say `x11_forced=yes` and builds outside the Flatpak would still need a launch script.
  Documenting a launch option is rejected too (owner, 14 Dec 2026).
- **The Videos folder when no folder is given.** A desktop entry and a Steam shortcut both start
  the app without arguments, and the sandbox can read the Videos folder by default. Without this,
  the app started from the menu would exit at once with a usage error. With
  `--filesystem=xdg-videos`, Flatpak writes a `user-dirs.dirs` into the sandbox's config folder
  that names the Videos folder by its absolute path, so the lookup of Terms works there unchanged.
  The lookup takes a value that starts with `$HOME/` or with `/`, as xdg-user-dirs writes them,
  and the last `XDG_VIDEOS_DIR` line when there are several.
- **`--device=dri` and `--device=input` instead of `--device=all`.** Flathub's reviewers question
  `--device=all`. `--device=input` came with Flatpak 1.15.6, a development release, and
  `flatpak-builder-lint` rejects a `--require-version` below 1.16.0 for it
  (`finish-args-insufficient-required-flatpak`). FR-9 needs the lint to pass, so the manifest
  requires 1.16.0 (plan, 14 Dec 2026); Bazzite has 1.18.6. The spike
  used `--device=all`, so the device acceptance repeats the gamepad checks with the narrower
  permissions. If they fail, the fallback is `--device=all`, with its reason recorded here.
- **No network access.** Shuriken plays local files only. mpv is built with libcurl, as the
  runtime provides it, but Shuriken never opens a URL.
- **Rust from the SDK.** The build uses the freedesktop SDK's `rust-stable` extension, Rust 1.98 in
  the spike, not the toolchain `rust-toolchain.toml` pins. It meets `rust-version = "1.96"` and
  built Shuriken unchanged. A dependency that needs a newer Rust than the extension has fails the
  CI job (FR-9) before it can reach a release.
- **What the spike learned about building.** libmpv2-sys links `-lmpv` without a search path, so
  the build must point the linker at the package's own `lib` folder. On NixOS, `flatpak-builder`
  from `nix-shell` cannot mount its FUSE overlay and needs `--disable-rofiles-fuse`. mpv 0.42
  needs libdisplay-info for its DRM support and libXpresent for X11, neither in the runtime.
- **Flathub later.** The manifest builds the checked-out commit (FR-7), so CI tests the change
  under review. The Flathub copy points at a release tag instead; that copy, its update pull
  requests and the release workflow belong to later specs.
- **One lint exception.** `flatpak-builder-lint` wants every `git` source to have an `http` or
  `https` URL, and reports Shuriken's own source, a local checkout (FR-7), as
  `module-shuriken-source-git-no-url`. CI passes the linter a local exceptions file
  (`--exceptions --user-exceptions`) that names this one error for this app, and no other error
  is ever added to it. The Flathub copy points at the public repository and a release tag, so it
  needs no exception. Rejected: pointing the source at GitHub, which cannot build a commit that
  is not pushed yet (plan, 14 Dec 2026).
- **The filled-in manifest.** The copy of FR-7 is written beside the
  committed manifest, as `io.github.marc0der.Shuriken.filled.yaml`, which Git ignores: its
  relative paths still hold there, and the linter also measures the manifest's folder, which
  rules out the build folder. The manifest lint of FR-9 reads the committed manifest, not the
  copy: the linter requires the file name to be the app ID and rejects the copy with
  `appid-filename-mismatch`, and the copy differs only by its `commit` line, which the lint does
  not judge. The committed manifest passes with the single exception (owner, 15 Dec 2026). The only difference is a `commit` line under the `path` of
  Shuriken's own source. `cargo xtask flatpak` then runs, from the repository root,
  `flatpak-builder --user --arch=x86_64 --sandbox --force-clean --disable-rofiles-fuse --install-deps-from=flathub --mirror-screenshots-url=https://dl.flathub.org/media --compose-url-policy=full --state-dir=target/flatpak/state --repo=target/flatpak/repo target/flatpak/build flatpak/io.github.marc0der.Shuriken.filled.yaml`
  and
  `flatpak build-bundle --arch=x86_64 --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo target/flatpak/repo target/flatpak/io.github.marc0der.Shuriken.flatpak io.github.marc0der.Shuriken`.
  `shell.nix` provides `flatpak-builder`, `flatpak` and the crate-list generator; the runtime,
  the SDK and its `rust-stable` extension come from Flathub into the user's Flatpak installation.
  `--sandbox` makes a build step that needs the network fail (FR-7), and the screenshots are
  mirrored as in CI, so the local build folder can be linted as CI's is. The command itself runs
  no linter: `flatpak-builder-lint` is not in nixpkgs. CI runs it from the Flathub build image,
  `ghcr.io/flathub-infra/flatpak-github-actions:freedesktop-26.08`, and builds with
  `flatpak/flatpak-github-actions/flatpak-builder`. Everything else Shuriken's module needs,
  the desktop entry, metainfo and icon included, comes from the commit, so a change to those
  files is built only once it is committed (plan, 14 Dec 2026).
- **The crate list.** `cargo xtask flatpak-sources` runs `flatpak-cargo-generator`, from
  nixpkgs' `flatpak-builder-tools`, on `Cargo.lock`. It needs the network, to read the Slint
  fork. The check of FR-7 reads only `Cargo.lock` and the list: a crates.io package needs an
  `archive` entry for `https://static.crates.io/crates/<name>/<name>-<version>.crate` with the
  lock's checksum, and a Git package a `git` entry with its URL and commit.
- **The screenshot.** `tests/snapshots/tv-1080/seasons.png`, the reference render of the browse
  screen at 1920x1080, linked as
  `https://raw.githubusercontent.com/marc0der/shuriken/b2a74208e27216428162d87e06aea13743a994ee/tests/snapshots/tv-1080/seasons.png`.
  It is a render of the app itself, where the `docs/design/` images are mockups (plan, 14 Dec
  2026).
- **A file whose video cannot play fails.** When a decoder is missing, mpv drops the video track
  and plays the audio alone, so Shuriken would show a black screen with sound. Once mpv reports
  a file loaded, Shuriken checks it: a file that has a video track that is not cover art, while
  mpv plays no video track, fails with the `<reason>` `the <codec> video cannot play`, where
  `<codec>` is the track's codec as mpv names it, such as `h264`, or `unknown`. A file without
  a video track still plays. mpv's own `stop-playback-on-init-failure` is rejected: it also
  stops a file whose audio cannot play, such as on a device without an audio output, and its
  reason is only `something happened`. Assumed: mpv has tried to start the video by the time it
  reports the file loaded, as mpv 0.42 does; the playback screen may show for a moment before
  the list returns (plan, 14 Dec 2026).
- **A link whose target cannot be read.** The sandbox shows a link that points outside it as a
  link to nothing. The scan records any link whose target cannot be read, in or out of the
  Flatpak, with the `error` text `<link>: link to <target>: <reason>`, and skips it. A file that
  is gone by the time the scan reads it, and is no link, is still skipped without a line (plan,
  14 Dec 2026).
- **The modules, as the spike built them.** Each source is pinned by a commit or a checksum,
  checked against its upstream on 14 Dec 2026. The manifest lists them in this order, with
  hwdata nested in libdisplay-info, and removes `/include`, `/lib/pkgconfig`, `*.la` and `*.a`
  from the package.

  | Module | Build system | Source | Options |
  | --- | --- | --- | --- |
  | `libplacebo` | meson | git `https://code.videolan.org/videolan/libplacebo.git`, tag `v7.387.0`, commit `275f7dea27924cdd34ab2e6c20e448b6bc4fab65` | `-Dvulkan=disabled`, `-Dshaderc=disabled`, `-Dglslang=disabled`, `-Dopengl=enabled`, `-Ddemos=false`, `-Dtests=false` |
  | `libass` | autotools | git `https://github.com/libass/libass.git`, tag `0.17.5`, commit `4a05d8127f525943ebf45fdc6497c9e665947f0d` | `--disable-static`, `--enable-asm`, `--enable-harfbuzz`, `--enable-fontconfig` |
  | `libXpresent` | autotools | git `https://gitlab.freedesktop.org/xorg/lib/libxpresent.git`, tag `libXpresent-1.0.2`, commit `4d92149372461bf575e8a09b1064a2884c38c3aa` | none |
  | `libdisplay-info` | meson | archive `https://gitlab.freedesktop.org/emersion/libdisplay-info/-/releases/0.4.0/downloads/libdisplay-info-0.4.0.tar.xz`, sha256 `43b180baa143e2035654759d84e2b2f5ee77d5fe817c423838c7fe59c0d68459` | none |
  | `hwdata` | autotools | archive with `archive-type: tar`, `https://api.github.com/repos/vcrhonek/hwdata/tarball/v0.414`, sha256 `9e0f07fdc6c10582664eed4f924ad534b3ac7bdf172a70307b8a50b006e0bc74` | none |
  | `mpv` | meson | git `https://github.com/mpv-player/mpv.git`, tag `v0.42.0`, commit `b0841e8c4d156b8403dc1876c4cbd9011eb583f3` | `-Dwerror=false`, `-Dlibmpv=true`, `-Dcplayer=false`, `-Dbuild-date=false`, `-Dlua=disabled`, `-Djavascript=disabled`, `-Dmanpage-build=disabled`, `-Dhtml-build=disabled`, `-Dgl=enabled`, `-Degl=enabled`, `-Degl-x11=enabled`, `-Degl-wayland=enabled`, `-Dx11=enabled`, `-Dwayland=enabled`, `-Dvaapi=enabled`, `-Dvaapi-x11=enabled`, `-Dvaapi-wayland=enabled`, `-Dvaapi-drm=enabled`, `-Ddrm=enabled`, `-Dpulse=enabled`, `-Dpipewire=enabled`, `-Dalsa=enabled` |
