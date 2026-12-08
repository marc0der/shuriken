---
id: "002"
title: "Track Selection"
status: draft
created: 2026-12-08
amends: ["001"]
---

# 002: Track Selection

Dec 8, 2026 · @Marco Vermeulen

## Summary

Shuriken is built for anime first. When a file has Japanese audio and English subtitles, it plays
those, whatever the file marks as default, choosing the cleanest of each when there are several.
Every other file plays its default tracks, as before.

This replaces FR-10 of `specs/001-steel-thread.md` ("Use the audio and subtitle tracks the file
marks as default"). It also amends 001's decision "mpv calls on the UI thread": the UI thread may
make any mpv call that never waits for the mpv core, not only the calls that decision lists.

## Scope

**In scope**

- Choosing the audio and subtitle tracks when a file starts.
- Recording the choice in the session report and showing it in the info panel.
- Bringing the README, and the module rules if needed, in line with this spec.

**Out of scope**

- Switching tracks during playback. This is the next spec.
- Settings of any kind, including a way to turn this rule off.
- Guessing a track's language from its title, or detecting anime from names, running time or
  any other signal.
- Choosing the video track.

## The rule

A file is played by **the Japanese rule** when it has at least one Japanese audio track and at
least one English subtitle track. Its audio is then the chosen Japanese audio track (FR-4) and its
subtitles the chosen English subtitle track (FR-5).

Any other file is played by **the defaults**: the tracks the file marks as default, chosen exactly
as before this spec.

## Functional requirements

| ID | Area | Requirement |
| --- | --- | --- |
| FR-1 | Languages | A track is Japanese when its language tag is `jpn`, `ja` or `jp`, or starts with `ja-`. A track is English when its tag is `eng` or `en`, or starts with `en-`. Tags are compared ignoring case. |
| FR-2 | Languages | A track with no language tag, or the tag `und`, is neither Japanese nor English. One exception: an external subtitle file with no language tag is English. |
| FR-3 | External subtitles | External subtitle files are the ones mpv loads beside the video by default. They count as subtitle tracks for the rule, like the tracks inside the file. |
| FR-4 | Audio | Choose the Japanese audio track with the steps below, in order. Each step keeps only the tracks that pass it. A step that no track passes is skipped. After the last step, the first remaining track in the file's order is chosen. |
| | | 1. **Not commentary**: the title does not contain the word "commentary". |
| | | 2. **Stereo**: the track has 2 channels or fewer. A track whose channel count is unknown fails this step. |
| | | 3. **FLAC**: the codec is FLAC. |
| | | 4. **AAC**: the codec is AAC. |
| | | 5. **Default**: the file marks the track as default. |
| FR-5 | Subtitles | Choose the English subtitle track with the steps below, in the same way as FR-4. |
| | | 1. **External**: the track is an external file. |
| | | 2. **Full dialogue**: the track is not marked forced, and its title contains neither "signs" nor "songs". |
| | | 3. **Plain**: the track is not marked hearing-impaired, and its title contains none of "SDH", "CC", "honorific" or "honorifics". |
| FR-6 | Titles | Title checks in FR-4 and FR-5 match whole words, ignoring case. "Signs & Songs" fails Full dialogue; "Accurate" does not contain "CC". A track with no title passes every title check. |
| FR-7 | Playback | Under the Japanese rule, the chosen subtitles are shown. |
| FR-8 | Playback | The first audio heard and the first subtitles shown are the chosen tracks. A file never starts on its default tracks and then changes to the chosen ones. |
| FR-9 | Report | Once a file's tracks are known, the session report gets one `tracks` line with these keys, in this order: `rule`, `audio`, `audio_lang`, `audio_codec`, `audio_channels`, `sub`, `sub_lang`, `sub_title`, `sub_external`. |
| FR-10 | Report | `rule` is `japanese` or `defaults`. The other keys describe the tracks actually playing, under either rule. `audio` and `sub` are mpv's track numbers (`aid`, `sid`), or `no` when no track of that kind plays; the keys about a track that does not play are then `none`. `audio_channels` is the channel count. `sub_external` is `yes` or `no`. A value that is not known is `unknown`. |
| FR-11 | Info panel | The info panel gains two rows, from the same values as the `tracks` line: **Audio**, showing language, codec and channel layout (for example `Japanese · FLAC · 2.0`), and **Subtitles**, showing language and title (for example `English · Full Subtitles`), or `None` when no subtitles play. A value that is not known is left out of the row. |

### Report line examples

```text
14:02:11 UTC  tracks: rule=japanese audio=2 audio_lang=jpn audio_codec=flac audio_channels=2 sub=3 sub_lang=eng sub_title="Full Subtitles" sub_external=no
14:09:40 UTC  tracks: rule=defaults audio=1 audio_lang=eng audio_codec=eac3 audio_channels=6 sub=no sub_lang=none sub_title=none sub_external=none
```

### Worked examples

| File's tracks | Rule | Plays |
| --- | --- | --- |
| Audio: English AAC 2.0 (default), Japanese AAC 2.0. Subtitles: English "Signs & Songs" (default), English "Full Subtitles" | Japanese | Japanese AAC 2.0, English "Full Subtitles" |
| Audio: Japanese TrueHD 5.1 (default), Japanese FLAC 2.0, Japanese AAC 2.0 "Commentary". Subtitles: English | Japanese | Japanese FLAC 2.0, English |
| Audio: Japanese AC-3 5.1 only. Subtitles: English "Signs & Songs" only | Japanese | Japanese AC-3 5.1, English "Signs & Songs" (every step skipped) |
| Audio: Japanese FLAC 2.0. Subtitles: English (embedded), external `Episode 05.srt` (untagged) | Japanese | Japanese FLAC 2.0, the external file |
| Audio: Japanese FLAC 2.0 (default). Subtitles: none | Defaults | The file's defaults |
| Audio: English E-AC-3 5.1 (default), Japanese, French, German. Subtitles: English SDH | Japanese | Japanese, English SDH |
| Audio: Japanese, untagged. Subtitles: English | Defaults | The file's defaults |

The sixth example is a Western film with a Japanese dub: the rule plays it in Japanese. This is
accepted (see Decisions).

## Errors and edge cases

| Case | Behaviour |
| --- | --- |
| The file has no audio, or no subtitles | Played by the defaults, unless the rule's conditions hold. The `tracks` line writes `no` for the missing kind. |
| The file fails to load before its tracks are known | No `tracks` line. The failure is handled as in 001. |
| mpv rejects choosing a track | An `error` line in the report, as for any rejected command in 001, and playback continues. |
| A track's codec or channel count is not reported | The track fails the steps that need that value. The report writes `unknown`. |
| Another file is played, or playback stopped, while mpv is still loading or reporting the previous file | The previous file gets no `tracks` line and no panel rows, and the new file still gets its own. This holds when Confirm is pressed twice in quick succession. |

## Non-functional requirements

| ID | Quality | Target |
| --- | --- | --- |
| NFR-1 | Responsiveness | Choosing tracks never blocks the UI thread (`rules/platform.md`, RULE-001). The 001 targets for `ui_ticks/s` still hold. |
| NFR-2 | Start | A file starts on its chosen tracks with no audible or visible switch from other tracks (FR-8). |

## Changes to other documents

`rules/platform.md` (RULE-007), `rules/diagnostics.md` (RULE-007) and `specs/001-steel-thread.md`
(FR-10) already follow this spec. The implementation also makes these changes, in the same change,
so the documents never disagree with the code on `main`:

- **`rules/architecture.md`:** amend RULE-001's module list, and the RULE-004 check, if the
  implementation adds a module.
- **`README.md`:** replace the "Picks the right tracks" item with: "**Picks the right tracks.** It
  plays Japanese audio with full English subtitles whenever a file has both, and the file's default
  tracks otherwise."

## Acceptance criteria

**Automated** (`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`)

- The choice of rule and tracks is tested without mpv or media files, from track lists built in
  the test.
- Each FR-1 tag form, case-insensitivity, untagged and `und` tracks, and the untagged external
  exception each have a test.
- Each step of FR-4 and FR-5 has a test showing it decides between tracks, and a test showing it is
  skipped when no track passes it.
- The whole-word title matching of FR-6 has tests, including a title that contains "cc" inside a
  word.
- Every row of Worked examples is a test.
- The `tracks` line format is tested for both rules, including `no`, `none` and `unknown` values.
- The info panel rows are tested from the same values as the `tracks` line.
- A `file-loaded` drained before mpv's reply to the latest play or stop describes no tracks. Two
  plays sent back to back to real mpv still give the second file's tracks.

**On a device** (verified by the owner from the session report and by ear)

- A dual-audio anime episode whose default audio is English plays in Japanese with full English
  subtitles from its first second, and its `tracks` line says `rule=japanese`.
- A Western film with no Japanese audio plays its default tracks, and its `tracks` line says
  `rule=defaults`.
- The 001 NFR targets still hold during playback.

## Decisions

- **No anime detection.** The rule tests for Japanese audio and English subtitles, nothing else.
  Japanese live-action plays the same way as anime. Assumption: a file with both is far more often
  a Japanese original than a dub, and every detection signal considered (running time, track order,
  the number of dubs, subtitle format, chapter names) misfired on real anime or on real Western
  releases. A Western film with a Japanese dub and English subtitles plays in Japanese; switching
  tracks during playback (the next spec) is the remedy.
- **Fixed opinion.** There is no setting to turn the rule off. Assumption: the README's "Built for
  anime first" and "Shuriken makes the decisions so you don't have to".
- **Stereo before codec.** Handhelds and headphones are stereo, and dialogue in a surround mix folded
  down to stereo is often hard to hear. Stereo therefore wins over the default flag and over
  lossless surround. Channel count decides, not the codec: Dolby, DTS and FLAC surround are treated
  alike.
- **`jp` counts as Japanese.** It is not an ISO code, but files use it, and it means nothing else.
- **External subtitles first.** A subtitle file placed beside the video was put there on purpose. An
  untagged one is treated as English for the same reason; if it is in another language, showing it
  still honours that choice.
- **Report keys always present.** The `tracks` line writes every key on every line, with `none` for
  a track that does not play, so lines compare key for key (`rules/diagnostics.md`, RULE-002).
- **Choosing at `on_preloaded`.** Shuriken registers mpv's `on_preloaded` hook. mpv raises it after
  the file and its external subtitle files are open, and before it selects tracks, so the chosen
  tracks are the first ones decoded (FR-8). The track list is read, `aid` and `sid` are set, and the
  hook is continued on a worker thread named `tracks`, because `mpv_hook_continue` and synchronous
  property calls wait for the core and libmpv's `render.h` does not mark them safe on the render
  thread (NFR-1). The UI thread only passes the hook's id to the worker and takes its results from
  a channel on the event-loop tick. Under the defaults the worker sets `aid` and `sid` to `auto`, so
  a choice made for one file never carries over to the next. Assumption: mpv 0.41 behaves as its
  manual describes the hook.
- **The `tracks` line after `file-loaded`.** When mpv reports `file-loaded`, the worker reads
  `current-tracks/audio` and `current-tracks/sub`, so the line describes the tracks mpv actually
  selected, under either rule. Assumption: mpv has selected the tracks when it sends `file-loaded`.
- **A `file-loaded` belongs to the latest play only after mpv's reply.** A `file-loaded` of the
  previous file can still be queued when the next play or stop is sent. Shuriken sends the
  `loadfile` of each play, and the `stop` of each stop, with mpv's `reply_userdata` set to a number
  that grows with each play or stop, and describes the tracks after `file-loaded` only once mpv has
  replied to the latest of these. mpv replies to every queued command exactly once, even when it
  merges two `loadfile replace` commands into one file. Counting `start-file` events does not work:
  mpv emits one `start-file` for two plays sent back to back, so the count drifts for the rest of the
  session. The `set pause no` sent before a `loadfile` is not tagged, because its reply can come
  before mpv takes the `loadfile`. Assumption, to be confirmed by a probe on real mpv before it is
  built: mpv always delivers the reply to a `loadfile` before the `file-loaded` of the file it
  plays, because it completes the command before it starts the next file. If the probe shows
  otherwise, this decision must be revisited before any code changes.
- **Info panel forms.** The Audio and Subtitles rows follow the Frame rate row. A language tag that
  FR-1 calls Japanese or English shows as `Japanese` or `English`; any other tag shows as written.
  The codec shows in upper case. The channel count shows as a layout: 1 is `1.0`, 2 is `2.0`, 6 is
  `5.1`, 8 is `7.1`, and any other count `n` is `n ch`. The Audio row shows `None` when no audio
  plays. Both rows show `unknown` before the file's tracks are known, and a row with no known value
  shows `unknown`. Assumption: these forms match the examples in FR-11 and the panel's other rows.
