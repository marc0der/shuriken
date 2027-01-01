<p align="center">
  <img src="docs/images/hero.jpg" alt="Shuriken media player: a ninja's hand throws a spinning shuriken across a moonlit night sky">
</p>

# Shuriken

[![CI](https://github.com/marc0der/shuriken/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/marc0der/shuriken/actions/workflows/ci.yml)

**Shuriken is a lightning-fast, gamepad-first media player for Linux handhelds and TV PCs, forged in Rust.** Built for anime first, but just as good for any other video content, it plays your local library straight from a folder: no server, no account, no add-ons. It runs fullscreen in Steam Gaming Mode, decodes on the GPU to spare your battery, and stays razor-sharp at native resolution.

## Why

Players already exist, but none of them combines three things: a console-style library, local
files and zero setup.

- **Jellyfin and Plex** need a media server, even when the files are on the handheld's own SSD.
- **Kodi** offers many options and add-ons but makes few choices for you, and its touch support is weak.
- **Desktop players** such as VLC and Haruna are built for a mouse and keyboard, not a couch.

Shuriken makes the decisions so you don't have to.

## What it does

- **Finds your library.** It scans a media folder and its subfolders for MKV, MP4, WebM and other common video files.
- **Groups your library.** Folders become shelves, series and seasons, and a shelf of single videos becomes films, so anime, TV series and films each get a row of their own. Episode numbers are read from file names, and film names are tidied, with their year.
- **Plays smoothly.** In Steam Gaming Mode it plays fullscreen at the screen's native resolution, and on a desktop in a normal window, with hardware decoding that keeps the CPU and battery cool.
- **Keeps the screen on.** While a video plays, the screen does not dim or sleep, in Gaming Mode and on a desktop. Paused, it dims as usual.
- **Picks the right tracks.** It plays Japanese audio with full English subtitles whenever a file has both, and the file's default tracks otherwise.
- **Shows what you missed.** Left goes back 10 s and, when no subtitles show, turns English subtitles on until you are back where you were. Up and Down move by chapter.
- **Remembers where you were.** It saves your place in every episode and resumes it where you stopped. It marks an episode watched near its end and puts you on the next episode of each series.
- **Picks up where you left off.** A Continue watching row puts the episode or film you are on first.
- **Skips intros and credits.** A hint offers to skip a recap, an intro or the credits, or to play the next episode, and A presses it. It reads a file's chapter names, such as `Opening`, `OP`, `Previously On`, `Ending` and `End Credits`, and never guesses from unnamed chapters. The hint counts down what is left of the part it skips.
- **Feels at home in Gaming Mode.** It detects Gamescope and fits the window to the screen, so the picture stays sharp.
- **Handles controllers.** It picks up gamepads when you plug them in or remove them, even mid-episode.
- **Reports on itself.** Every session writes a plain-text report on decoding, dropped frames, CPU use and responsiveness.

## Install

Install Shuriken for your user from its Flatpak repository:

```console
$ flatpak install --user https://marc0der.github.io/shuriken/flatpak/io.github.marc0der.Shuriken.flatpakref
```

It needs Flatpak 1.16.0 or newer (`flatpak --version`). The command adds the repository as the
remote `shuriken` and, if you do not have them yet, Flathub and the runtime Shuriken runs on,
which comes from there. Every new release then reaches you with `flatpak update`, or in a
software centre that shows Flatpak updates, such as KDE Discover:

```console
$ flatpak update --user
```

To add the repository without installing anything:

```console
$ flatpak remote-add --user shuriken https://marc0der.github.io/shuriken/flatpak/shuriken.flatpakrepo
```

The remote then installs Shuriken by its branch:

```console
$ flatpak install --user shuriken io.github.marc0der.Shuriken//stable
```

The branch `devel` holds development builds for the developer.

Each [GitHub release](https://github.com/marc0der/shuriken/releases/latest) also has a Flatpak
bundle attached, a single `.flatpak` file, which installs without the repository but gets no
updates:

```console
$ flatpak install --user io.github.marc0der.Shuriken-<version>.flatpak
```

If you installed a bundle, run this once to get updates from the repository. Installing a bundle
over a repository install stops its updates until you run it again:

```console
$ flatpak install --user --reinstall https://marc0der.github.io/shuriken/flatpak/io.github.marc0der.Shuriken.flatpakref
```

The bundle of 0.1.0 installed the branch `master`, which the repository does not update; remove
it with `flatpak uninstall --user io.github.marc0der.Shuriken//master`. Your watch progress is
kept: it belongs to the app, not to the branch or the remote.

Should the repository's signing key ever be replaced, import the new
[`repository-key.asc`](flatpak/repository-key.asc) into the remote once:

```console
$ flatpak remote-modify --user --gpg-import=repository-key.asc shuriken
```

Shuriken opens your Videos folder. To open a folder inside it, give its path as an argument:

```console
$ flatpak run io.github.marc0der.Shuriken ~/Videos/Anime
```

Shuriken takes several folders, each a shelf:

```console
$ flatpak run io.github.marc0der.Shuriken ~/Videos/Anime /run/media/deck/sd/Films
```

A folder outside the Videos folder, such as on an SD card, also needs read access, granted once:

```console
$ flatpak override --user --filesystem=<path>:ro io.github.marc0der.Shuriken
```

On a desktop, Shuriken opens as a normal window, at two thirds of its monitor where the desktop
lets it choose, and the desktop's own fullscreen key makes it fullscreen. In Steam Gaming Mode it
opens fullscreen. Its window's app ID is `io.github.marc0der.Shuriken`, which window rules can
match.

How to add Shuriken to Steam and run it in Gaming Mode is in
[the Legion Go 2 guide](docs/legion-go-2.md#3-add-it-to-steam).

## Controls

| Action | Gamepad | Touch | Keyboard |
| --- | --- | --- | --- |
| Move between shelves, series, seasons and episodes | D-pad or left stick | Drag a row, the page or the episodes, tap a series or season | Arrow keys |
| Jump a page | LB / RB | | Page Up / Page Down |
| Play the selected episode or film | A | Tap an episode or a film | Enter or Space |
| Pause or resume; while playing, the first press shows the controls | A | Double tap the video, or tap the paused glyph to resume | Enter or Space |
| Skip an intro, recap or credits, or play the next episode, while a skip hint shows | A | Tap the hint | Enter or Space |
| Seek 10 s, with a pill; Left turns subtitles on for the replay | Left, right | | Left, right |
| Next or previous chapter, or 60 s without chapters, with a pill | Up, down | | Up, down |
| Volume down / up while playing | LB / RB | | - / = |
| Show or hide the info panel | Y | Tap the video | y |
| Write a snapshot to the report | View | | x |
| Mark an episode or film watched or unwatched | X | Long press an episode or a film | w |
| Back to the home screen, or out of playback; while playing, B first dismisses a skip hint, then hides the controls | B | Back button, or tap the series name | Esc or Backspace |
| Quit | B on the home screen, then Quit | Quit in the quit dialog | q |

## Principles

1. **Opinionated over configurable.** It has one layout, sensible defaults and almost nothing to configure.
2. **Works out of the box.** Launch it, point it at a folder and watch.
3. **Controller first, touch equal.** A gamepad reaches every action, and touch works wherever it makes sense.
4. **Console-grade feel.** Input responds instantly, playback doesn't stutter and the picture is sharp at native resolution.
5. **Efficient by default.** Hardware decoding keeps CPU use low, because a handheld runs on battery.
6. **Anime first, not anime only.** The defaults suit anime, but everything works for any series or film.
7. **Measured, not assumed.** The session report backs every performance claim.

## Built with

- [Rust](https://www.rust-lang.org/) for the application
- [Slint](https://slint.dev/) for the UI
- [libmpv](https://mpv.io/) for playback and hardware decoding
- [gilrs](https://gitlab.com/gilrs-project/gilrs) for gamepads

## Repository guide

| Path | What it holds |
| --- | --- |
| [`specs/`](specs/) | What to build, starting with [the steel thread](specs/001-steel-thread.md) |
| [`rules/`](rules/) | How to build it: architecture, Rust, platform, testing, diagnostics, UI and design |
| [`AGENTS.md`](AGENTS.md) | The runbook for coding agents working in this repository |
| [`docs/legion-go-2.md`](docs/legion-go-2.md) | Installing and testing the Flatpak on the Legion Go 2 under Bazzite |
| [`flatpak/`](flatpak/) | The files that package Shuriken as a Flatpak, `io.github.marc0der.Shuriken`, and build its repository |

## Licence

Shuriken's own code is released under the [MIT licence](LICENSE). Bundled components such as mpv and FFmpeg keep their own
GPL terms.
