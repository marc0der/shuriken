# Shuriken on the Legion Go 2 under Bazzite

This guide covers running Shuriken on the Legion Go 2 from Steam Gaming Mode, for the on-device
acceptance of the specs. Shuriken runs there as its Flatpak, `io.github.marc0der.Shuriken`
([the package spec](../specs/009-flatpak-package.md)). It needs no build tools on the Go and no
launch script: it installs from Shuriken's Flatpak repository
([the repository spec](../specs/011-flatpak-repository.md)), or from a bundle built elsewhere, a
single file.

Releases install on the Flatpak branch `stable`. Devel bundles, the ones CI and the local build
make, install on the branch `devel`, next to a release instead of over it, so you can test a pull
request from its own Steam shortcut while the release keeps its updates
([the devel builds spec](../specs/013-devel-builds.md)).

A `$` prompt means a terminal on the Go (Konsole in Desktop Mode, or SSH), unless a step says it
runs on the development machine.

## 1. Get the bundle

Installing a release or `devel` from the repository needs no bundle: go on to [Install
it](#2-install-it). The repository publishes each green push to `main` on the branch `devel`, the
push whose CI run passed every job. A bundle is for testing a build the repository does not have,
such as a pull request, or a release without the repository. Take it in one of three ways:

- **From a release.** Each GitHub release has the bundle of that version attached, as
  `io.github.marc0der.Shuriken-<version>.flatpak`: download it from the
  [latest release](https://github.com/marc0der/shuriken/releases/latest). It is on the branch
  `stable`, except 0.1.0's, which is on `master`.
- **From CI.** The Flatpak job of every pull request keeps the bundle as an artifact of its
  workflow run: download it from the run's page on GitHub and unzip it. It is on the branch
  `devel`.
- **Build it on the development machine.** The build needs a `flathub` remote in your user
  installation, from which it takes the runtime, the SDK and its Rust extension. It builds the
  checked-out commit on the branch `devel`, so commit a change before you build it:

  ```console
  $ flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
  $ nix-shell --run "cargo xtask flatpak"
  ```

  The last line it prints is the bundle's path,
  `target/flatpak/io.github.marc0der.Shuriken.flatpak`.

## 2. Install it

Install Shuriken for your user from the repository, which also brings every later release through
`flatpak update` and Discover:

```console
$ flatpak install --user https://marc0der.github.io/shuriken/flatpak/io.github.marc0der.Shuriken.flatpakref
```

When the Go lacks them, Flatpak also adds the remotes `shuriken` and `flathub` and installs the
freedesktop runtime 26.08 from Flathub, with its codecs-extra extension, which holds the H.264
and HEVC decoders. Shuriken is on the branch `stable`.

To follow `main`, install `devel` from the repository too:

```console
$ flatpak install --user https://marc0der.github.io/shuriken/flatpak/io.github.marc0der.Shuriken-devel.flatpakref
```

This installs `io.github.marc0der.Shuriken//devel` next to the release, which stays installed and
keeps its updates. From then on, `flatpak update --user` brings every green merge to `main` to
`devel`, usually within 30 minutes of its CI run.

A `devel` installed from a bundle, of a pull request or from before the repository published
`devel`, gets no updates from the repository. Install it from the devel `.flatpakref` once, with
`--reinstall`, and the updates start again. This reinstall keeps your data:

```console
$ flatpak install --user --reinstall https://marc0der.github.io/shuriken/flatpak/io.github.marc0der.Shuriken-devel.flatpakref
```

To install a bundle instead, copy it to the Go, then install it there for your user. `<bundle>` is
the file's name without `.flatpak`, such as `io.github.marc0der.Shuriken-0.1.0`:

```console
$ scp <bundle>.flatpak <user>@<go>:
$ flatpak install --user <bundle>.flatpak
```

To install a newer bundle over an older one of the same branch, add `--reinstall`.

A devel bundle installs `io.github.marc0der.Shuriken//devel` next to a repository install on
`stable` and leaves that alone: the release stays installed and keeps its updates from the
repository, and `flatpak list --user --app` lists both branches. A release bundle installs on
`stable`, over a repository install, and stops its updates until you install from the repository
again:

```console
$ flatpak install --user --reinstall https://marc0der.github.io/shuriken/flatpak/io.github.marc0der.Shuriken.flatpakref
```

Your watch progress and reports are kept across reinstalls: they belong to the app, not to the
branch or the remote. So both branches share them, in
`~/.var/app/io.github.marc0der.Shuriken/data/shuriken/`. When a devel build writes a
`progress.json` the release cannot read, the release moves it aside as `progress.json.bad` and
starts with no watch progress. Before a `flatpak update` that brings a change to a data file,
copy the folder away:

```console
$ cp -aT ~/.var/app/io.github.marc0der.Shuriken/data/shuriken ~/shuriken-data
```

Put it back before you start the release again. This also replaces the devel run's session
report, so copy that away first if you want to keep it ([Read the session
report](#4-read-the-session-report)):

```console
$ cp -aT ~/shuriken-data ~/.var/app/io.github.marc0der.Shuriken/data/shuriken
```

To see which commit `devel` runs, read the `Version:` line of
`flatpak info io.github.marc0der.Shuriken//devel`, such as `0.1.0+devel.873c1ae`. The `app:` line
of the session report names it too ([Read the session report](#4-read-the-session-report)).

To move an install from a bundle to the repository, install from the `.flatpakref` as above,
uninstall the bundle's branch `master` (the bundles of 0.1.0 and older builds are on it), and
change the Steam shortcut's `--branch=master` to `--branch=stable` ([Add it to
Steam](#3-add-it-to-steam)):

```console
$ flatpak install --user https://marc0der.github.io/shuriken/flatpak/io.github.marc0der.Shuriken.flatpakref
$ flatpak uninstall --user io.github.marc0der.Shuriken//master
```

## 3. Add it to Steam

In Desktop Mode:

1. In Steam, choose **Games › Add a Non-Steam Game to My Library**. The installed app is in the
   list as **Shuriken**: tick it and add it. Steam fills in `flatpak` as the target and the
   Flatpak's own `run` command as the launch options, with the branch Flatpak marks current: the
   one installed last.
2. Open the shortcut's **Properties** and check that its **Launch Options** say
   `--branch=stable`, the release's branch. If they say `--branch=devel`, change it to
   `--branch=stable`.
3. Switch to Gaming Mode and start Shuriken from the library. B on the home screen, then Quit,
   quits.

To start a devel install, add a second shortcut for Shuriken the same way. In its
**Properties**, rename it `Shuriken Devel` and make its **Launch Options** say `--branch=devel`:

```text
run --branch=devel --arch=x86_64 --command=shuriken io.github.marc0der.Shuriken
```

Both shortcuts share one data folder: the watch progress and the session report are those of
whichever ran last ([Install it](#2-install-it) says how to keep the release's data safe).

The desktop menu starts the current branch, the one installed last, and so does
`flatpak run io.github.marc0der.Shuriken` without `--branch`. To make the release current again:

```console
$ flatpak make-current --user io.github.marc0der.Shuriken stable
```

Without a folder, Shuriken opens your Videos folder (`XDG_VIDEOS_DIR` in
`~/.config/user-dirs.dirs`, usually `~/Videos`), the only folder the sandbox can read. To open a
folder inside it, append its path to the shortcut's **Launch Options**, after the app ID:

```text
run --branch=stable --arch=x86_64 --command=shuriken io.github.marc0der.Shuriken /home/<user>/Videos/Anime
```

Several folders can follow the app ID, each one a shelf. Each folder outside the Videos folder
needs its own `flatpak override`, as below.

For a folder outside the Videos folder, such as on an SD card, or for a link in the Videos folder
that points there, grant it once:

```console
$ flatpak override --user --filesystem=<path>:ro io.github.marc0der.Shuriken
```

Gaming Mode shows Shuriken's window only over X11, and Shuriken stays on X11 inside Gamescope by
itself, so the shortcut needs no environment variables. Zero-copy decoding on X11 needs an EGL
context, which Shuriken gets from its Slint fork (see [Slint fork](#slint-fork)).

## 4. Read the session report

The sandbox keeps the app's data apart. Every run replaces two files in
`~/.var/app/io.github.marc0der.Shuriken/data/shuriken/`: `session-report.txt` and `mpv.log`. Copy
them away before the next launch if you want to keep them. Watch progress, `progress.json`, lives
there too.

Check these lines against `rules/platform.md`, Quality Gates, and the NFR targets in the specs:

- `env:` has `FLATPAK_ID=io.github.marc0der.Shuriken` and gives `GAMESCOPE_WAYLAND_DISPLAY` a
  value, not `unset`, and `platform:` says `gamescope=yes wayland_switch=no`.
- `display:` says `type=x11 native_passed=yes`.
- `window:` has `after` equal to `screen`, `min_size=none max_size=none`, and
  `app_id=io.github.marc0der.Shuriken`.
- `inhibit:` says `action=held via=screensaver` when a video starts, and `action=released` on pause
  and on leaving it. While a video plays, the screen does not dim.
- `auto:` and `stop:` lines say `hwdec=vaapi`, with the dropped-frame, CPU and render values
  within their targets.
- `gamepads:` says `discovery=dev-input`, the `Steam Virtual Gamepad` lines say `kind=gamepad`,
  and the touchscreen, `GXTP6933:00 27C6:0133`, says `kind=other`. Shuriken takes no input from a
  device of kind `other`.

Steam's overlay is not loaded into the Flatpak: `flatpak run` drops Steam's `LD_PRELOAD`. So the
report also lists the physical pad Steam reads, with `ignored=yes`, and Shuriken takes its input
from Steam's virtual pads.

To test a reconnect without waiting for the pad to time out, switch the pad off on its own side
while a video plays, then switch it back on. On an 8BitDo Pro 2, take the battery out and put it
back. The report gains a `removed` line and then a `connected` line, and the pad works again.

Do not end the link from the Go instead, with `bluetoothctl disconnect` or by restarting the
Bluetooth or network service. The pad reconnects and Shuriken logs it, but Steam then stops
passing any pad's input to the game, the built-in controller's included, while its own menus keep
working.

## 5. Run the first-frame probe

For NFR-7 of the steel thread, add the probe's variable to the **Launch Options** of the shortcut
for the build under test, before the app ID. Use that build's branch: `stable` for a release,
`devel` for a bundle from CI or the local build:

```text
run --branch=<branch> --arch=x86_64 --command=shuriken --env=SHURIKEN_PROBE=1 io.github.marc0der.Shuriken
```

Each playback then writes a `first_frame: black=yes` or `black=no` line. The probe reads back a
frame from the GPU, so remove the option again for performance runs. Because each launch replaces
the report, copy `session-report.txt` after each of the 20 launches.

## 6. Keep the runtimes current

mpv refuses to start on a runtime older than the one Shuriken was built on, and Shuriken then
exits with an `Error: player:` line. Shuriken is in the user installation, which
`flatpak update --user` updates, with any runtime there. Over SSH, only `sudo flatpak update` can
update the system's runtimes, as polkit refuses system changes from a session that is not logged
in on the device, and it leaves your user installation alone. So run both:

```console
$ flatpak update --user
$ sudo flatpak update
```

## Slint fork

Slint 1.19.1's FemtoVG renderer creates its OpenGL context with GLX on X11 and falls back to EGL
only if GLX fails. mpv needs EGL to take decoded frames straight from the GPU (dma-buf interop);
with GLX it copies every frame through the CPU (`hwdec=vaapi-copy`). `Cargo.toml` therefore takes
Slint from [marc0der/slint](https://github.com/marc0der/slint), branch
`femtovg-prefer-egl-1.19.1`: tag `v1.19.1` plus one commit that makes FemtoVG prefer EGL, as
Slint's Skia renderer already does. Drop the `[patch.crates-io]` entry once a Slint release
carries the change.

Measured with the same 1080p HEVC clip at 59.94 fps, X11 in nested gamescope on the development
machine (Intel GPU):

| Build | `hwdec` | `cpu` | `avg_render_ms` |
| --- | --- | --- | --- |
| Slint 1.19.1 | `vaapi-copy` | 61-67 | 2.9-3.2 |
| Slint fork | `vaapi` | 19-22 | 0.7-1.1 |

On the Legion Go 2 in Gaming Mode, with the fork, a 1080p H.264 clip at 23.98 fps played with
`hwdec=vaapi`, 4-7% CPU, 0 dropped frames and 0.5 ms per frame. The Flatpak gives the same: 1080p
HEVC at 23.98 fps played with `hwdec=vaapi`, 5-10% CPU, 0 dropped frames and about 0.5 ms per
frame.

Slint's Skia renderer is not an alternative: it always uses EGL, but during playback it failed
with `flush failed` on UI redraws and cost more than FemtoVG (`rules/platform.md`, RULE-006).
