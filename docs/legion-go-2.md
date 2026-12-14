# Development build on the Legion Go 2 under Bazzite

This guide covers one way to build Shuriken on the Legion Go 2 and run it from Steam Gaming Mode
for the on-device acceptance of [the steel thread](../specs/001-steel-thread.md). Bazzite's
system image is read-only, so the build runs in a Fedora box made with distrobox, which Bazzite
ships. The box shares your home folder and the GPU with the host. Sections 1 to 7 cover this
development build; section 8 covers the Flatpak package instead.

Run every command in Desktop Mode, in a terminal (Konsole). A `$` prompt means the Bazzite host,
and a `⬢` prompt means inside the box.

## 1. Create the Fedora box

Match the box's Fedora release to the one Bazzite is built on:

```console
$ distrobox create --name shuriken --image registry.fedoraproject.org/fedora-toolbox:$(rpm -E %fedora)
$ distrobox enter shuriken
```

The first `enter` sets up the box and takes a few minutes. Every later command runs inside it.

## 2. Install the build packages

```console
⬢ sudo dnf install -y gcc git pkgconf-pkg-config mpv-devel systemd-devel fontconfig-devel libxkbcommon-devel libxkbcommon-x11 mesa-dri-drivers libva-utils
```

| Package | Why |
| --- | --- |
| `gcc` | Linker and C compiler for the `-sys` crates |
| `git` | Clones the repository |
| `pkgconf-pkg-config` | Finds fontconfig and libudev at build time |
| `mpv-devel` | libmpv and its headers, for playback |
| `systemd-devel` | libudev, which gilrs links against |
| `fontconfig-devel` | Font lookup for Slint's text |
| `libxkbcommon-devel` | Keyboard handling for winit |
| `libxkbcommon-x11` | Keyboard handling on X11; without it Shuriken panics on start in Gaming Mode |
| `mesa-dri-drivers` | The OpenGL driver that draws the window and the video |
| `libva-utils` | `vainfo`, to check the hardware decoder |

## 3. Enable the full codecs from RPM Fusion

Fedora's own FFmpeg and Mesa VA-API driver leave out H.264 and HEVC. RPM Fusion's builds include
them, and hardware decoding (`hwdec=vaapi`) needs both. Keep Fedora's `ffmpeg-free` (mpv-devel
depends on it) and add RPM Fusion's codec library and driver alongside it; swapping `ffmpeg-free`
for `ffmpeg` did not work in the box:

```console
⬢ sudo dnf install -y https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm
⬢ sudo dnf install -y --allowerasing mesa-va-drivers-freeworld libavcodec-freeworld
⬢ vainfo
```

`vainfo` should list `VAProfileHEVCMain` and `VAProfileH264High`. If it lists neither, playback
falls back to software decoding.

## 4. Install Rust and build

```console
⬢ curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
⬢ source ~/.cargo/env
⬢ git clone https://github.com/marc0der/shuriken.git ~/src/shuriken
⬢ cd ~/src/shuriken
⬢ cargo build --release
```

`rust-toolchain.toml` pins the toolchain, and rustup fetches it on the first build. The binary is
`~/src/shuriken/target/release/shuriken`. Try it from the terminal on the desktop first:

```console
⬢ ./target/release/shuriken ~/Videos/Anime
```

## 5. Add it to Steam as a non-Steam game

Steam on the host starts the binary in the box through a small launch script. The script logs the
launch, runs Shuriken, and stops the box when Shuriken exits. Save it on the host as
`~/bin/shuriken-launch.sh` and make it executable (`chmod +x`):

```bash
#!/bin/bash
# Log everything Steam would otherwise throw away
exec > "$HOME/shuriken-launch.log" 2>&1
echo "== launched $(date)"
echo "== open-file limits (soft, hard)"
ulimit -Sn; ulimit -Hn
echo "== starting distrobox"
distrobox enter shuriken -- env GILRS_DISABLE_UDEV=1 "$HOME/src/shuriken/target/release/shuriken" "$HOME/Videos/Anime"
status=$?
echo "== exit code $status"
# Stop the box so Steam sees the game end, and so the next launch starts it with Gaming Mode's limits
echo "== stopping distrobox"
podman stop shuriken
exit $status
```

Then add it to Steam. Run `echo $HOME` and use what it prints in place of `/var/home/<user>`.

1. In Steam, choose **Games › Add a Non-Steam Game to My Library**, then **Browse**, and pick
   `/var/home/<user>/bin/shuriken-launch.sh`.
2. Open the new entry's **Properties** and name it `Shuriken`.
3. Switch to Gaming Mode and start Shuriken from the library. Start on the controller quits.

Why the script does what it does:

- **No display setting.** Shuriken stays on X11 inside Gamescope by itself. Gaming Mode shows its
  window only when it connects over X11; as a Wayland client it runs but stays invisible. Zero-copy decoding on X11 needs an EGL context, which
  Shuriken gets from its Slint fork (see [Slint fork](#slint-fork)).
- **`GILRS_DISABLE_UDEV=1`.** udev's notifications do not reach the box, so without it a pad that
  powers down and comes back is never seen again. The setting makes gilrs watch `/dev/input`, as it
  does in a Flatpak, so the box also behaves like the Flatpak build.
- **`podman stop shuriken`.** Without it the box keeps running after Shuriken quits, so Steam's
  spinner never ends. It also fixes a launch failure: Gaming Mode's hard open-file limit
  (`RLIMIT_NOFILE`) is 524288, Desktop Mode's and SSH's is 1048576, and distrobox starts the box
  with the limits of whoever starts it first. A box started from Desktop Mode or SSH then cannot
  be entered from Gaming Mode (`crun: setrlimit RLIMIT_NOFILE: Operation not permitted`, exit
  126). Passing `--additional-flags --ulimit` to distrobox does not help. If a launch fails like
  this, run `podman stop shuriken` once on the host.
- **The log.** Steam throws away a non-Steam game's output; `~/shuriken-launch.log` keeps it.

After building or testing from Desktop Mode or SSH, run `podman stop shuriken` before switching to
Gaming Mode, for the same reason.

## 6. Read the session report

Every run replaces two files in `~/.local/share/shuriken/` (`$XDG_DATA_HOME/shuriken/` when that is
set): `session-report.txt` and `mpv.log`. The box shares your home folder, so the host sees the
same files. Copy them away before the next launch if you want to keep them.

Check these lines against `rules/platform.md`, Quality Gates, and the NFR targets in the spec:

- `env:` gives `GAMESCOPE_WAYLAND_DISPLAY` a value, not `unset`, so `distrobox enter` passed
  Gaming Mode's environment into the box, and `platform:` says `gamescope=yes`.
- `display:` says `type=x11 native_passed=yes`.
- `window:` has `after` equal to `screen`.
- `auto:` and `stop:` lines say `hwdec=vaapi`, with the dropped-frame, CPU and render values
  within their targets.
- `gamepads:` says `discovery=dev-input`, the `Steam Virtual Gamepad` lines say `kind=gamepad`,
  and the touchscreen, `GXTP6933:00 27C6:0133`, says `kind=other`. Shuriken takes no input from a
  device of kind `other`.

The report lists Steam's virtual pads and, while Steam's overlay is on, not the physical pad. The
overlay hides the pads on Steam's ignore list (`SDL_GAMECONTROLLER_IGNORE_DEVICES`) from the game.
With the overlay off, the physical pad is listed with `ignored=yes`.

To test a reconnect without waiting for the pad to time out, switch the pad off on its own side
while a video plays, then switch it back on. On an 8BitDo Pro 2, take the battery out and put it
back; holding Start to switch it off would quit Shuriken first. The report gains a `removed` line
and then a `connected` line, and the pad works again.

Do not end the link from the Go instead, with `bluetoothctl disconnect` or by restarting the
Bluetooth or network service. The pad reconnects and Shuriken logs it, but Steam then stops
passing any pad's input to the game, the built-in controller's included, while its own menus keep
working.

## 7. Run the first-frame probe

For NFR-7, add `SHURIKEN_PROBE=1` to the `env` in the launch script:

```bash
distrobox enter shuriken -- env GILRS_DISABLE_UDEV=1 SHURIKEN_PROBE=1 "$HOME/src/shuriken/target/release/shuriken" "$HOME/Videos/Anime"
```

Each playback then writes a `first_frame: black=yes` or `black=no` line. The probe reads back a
frame from the GPU, so remove the option again for performance runs. Because each launch replaces
the report, copy `session-report.txt` after each of the 20 launches.

## 8. Run the Flatpak build

The Flatpak, `io.github.marc0der.Shuriken`, needs no box and no launch script. It is built
elsewhere and installed on the Go as a single bundle file.

**Get the bundle** in one of two ways:

- Build it on the development machine. The build needs a `flathub` remote in your user
  installation, from which it takes the runtime, the SDK and its Rust extension. It builds the
  checked-out commit, so commit a change before you build it:

  ```console
  $ flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
  $ nix-shell --run "cargo xtask flatpak"
  ```

  The last line it prints is the bundle's path,
  `target/flatpak/io.github.marc0der.Shuriken.flatpak`.
- Take it from CI. The Flatpak job keeps the bundle as an artifact of its workflow run: download
  it from the run's page on GitHub and unzip it.

**Install it.** Copy the bundle to the Go, then install it on the Go for your user:

```console
$ scp target/flatpak/io.github.marc0der.Shuriken.flatpak <user>@<go>:
$ flatpak install --user io.github.marc0der.Shuriken.flatpak
```

When the Go lacks them, Flatpak also installs the freedesktop runtime 26.08 from Flathub, with its
codecs-extra extension, which holds the H.264 and HEVC decoders. To install a newer bundle over the old one, add
`--reinstall`.

**Add it to Steam.** In Desktop Mode:

1. In Steam, choose **Games › Add a Non-Steam Game to My Library**, then **Browse**, and pick
   `/usr/bin/flatpak`.
2. Open the new entry's **Properties**, name it `Shuriken`, and set **Launch Options** to
   `run io.github.marc0der.Shuriken`. Add no environment variables and no folder.
3. Switch to Gaming Mode and start Shuriken from the library.

Without a folder, Shuriken opens your Videos folder, the only folder the sandbox can read. For a
folder elsewhere, such as on an SD card, grant it once:
`flatpak override --user --filesystem=<path>:ro io.github.marc0der.Shuriken`.

**Read the report.** The sandbox keeps the app's data apart, so `session-report.txt` and
`mpv.log` are in `~/.var/app/io.github.marc0der.Shuriken/data/shuriken/`. Check them as in
section 6. The `env:` line also has `FLATPAK_ID=io.github.marc0der.Shuriken`.

**Keep the runtimes current** with `flatpak update`. mpv refuses to start on a runtime older than
the one the bundle was built on, and Shuriken then exits with an `Error: player:` line. Over SSH,
run it as `sudo flatpak update`: polkit refuses system changes from a session that is not logged
in on the device.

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

On the Legion Go 2 in Gaming Mode, with the fork and the launch script, a 1080p H.264 clip at
23.98 fps played with `hwdec=vaapi`, 4-7% CPU, 0 dropped frames and 0.5 ms per frame.

Slint's Skia renderer is not an alternative: it always uses EGL, but during playback it failed
with `flush failed` on UI redraws and cost more than FemtoVG (`rules/platform.md`, RULE-006).
