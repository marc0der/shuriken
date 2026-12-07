# Development build on the Legion Go 2 under Bazzite

This guide covers one way to build Shuriken on the Legion Go 2 and run it from Steam Gaming Mode
for the on-device acceptance of [the steel thread](../specs/001-steel-thread.md). Bazzite's
system image is read-only, so the build runs in a Fedora box made with distrobox, which Bazzite
ships. The box shares your home folder and the GPU with the host. This is a development build
only, not a package.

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
⬢ sudo dnf install -y gcc git pkgconf-pkg-config mpv-devel systemd-devel fontconfig-devel libxkbcommon-devel mesa-dri-drivers libva-utils
```

| Package | Why |
| --- | --- |
| `gcc` | Linker and C compiler for the `-sys` crates |
| `git` | Clones the repository |
| `pkgconf-pkg-config` | Finds fontconfig and libudev at build time |
| `mpv-devel` | libmpv and its headers, for playback |
| `systemd-devel` | libudev, which gilrs uses to find gamepads |
| `fontconfig-devel` | Font lookup for Slint's text |
| `libxkbcommon-devel` | Keyboard handling for winit |
| `mesa-dri-drivers` | The OpenGL driver that draws the window and the video |
| `libva-utils` | `vainfo`, to check the hardware decoder |

## 3. Enable the full codecs from RPM Fusion

Fedora's own FFmpeg and Mesa VA-API driver leave out H.264 and HEVC. RPM Fusion's builds include
them, and hardware decoding (`hwdec=vaapi`) needs both:

```console
⬢ sudo dnf install -y https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm
⬢ sudo dnf swap -y ffmpeg-free ffmpeg --allowerasing
⬢ sudo dnf install -y --allowerasing mesa-va-drivers-freeworld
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
⬢ ./target/release/shuriken ~/Videos
```

## 5. Add it to Steam as a non-Steam game

Steam on the host starts the binary in the box through `distrobox enter`. Run `echo $HOME` and
use what it prints in place of `/var/home/<user>` below.

1. In Steam, choose **Games › Add a Non-Steam Game to My Library**, then **Browse**, and pick
   `/usr/bin/distrobox`.
2. Open the new entry's **Properties** and name it `Shuriken`.
3. Set **Launch Options** to the box, the binary and the media folder:

   ```text
   enter shuriken -- /var/home/<user>/src/shuriken/target/release/shuriken /var/home/<user>/Videos
   ```

4. Switch to Gaming Mode and start Shuriken from the library. Start on the controller quits.

## 6. Read the session report

Every run replaces two files in `~/.local/share/shuriken/` (`$XDG_DATA_HOME/shuriken/` when that is
set): `session-report.txt` and `mpv.log`. The box shares your home folder, so the host sees the
same files. Copy them away before the next launch if you want to keep them.

Check these lines against `rules/platform.md`, Quality Gates, and the NFR targets in the spec:

- `env:` gives `GAMESCOPE_WAYLAND_DISPLAY` a value, not `unset`, so `distrobox enter` passed
  Gaming Mode's environment into the box, and `platform:` says `gamescope=yes`.
- `display:` says `type=wayland native_passed=yes`.
- `window:` has `after` equal to `screen`.
- `auto:` and `stop:` lines say `hwdec=vaapi`, with the dropped-frame, CPU and render values
  within their targets.

## 7. Run the first-frame probe

For NFR-7, add `env SHURIKEN_PROBE=1` in front of the binary in the launch options:

```text
enter shuriken -- env SHURIKEN_PROBE=1 /var/home/<user>/src/shuriken/target/release/shuriken /var/home/<user>/Videos
```

Each playback then writes a `first_frame: black=yes` or `black=no` line. The probe reads back a
frame from the GPU, so remove the option again for performance runs. Because each launch replaces
the report, copy `session-report.txt` after each of the 20 launches.
