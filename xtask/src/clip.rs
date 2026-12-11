//! The playable clip Layer B plays: a still picture, silent Japanese audio and one English
//! subtitle cue styled in Inter, encoded with `ffmpeg` (`specs/006-playback-overlays.md`, its
//! override of `specs/003-ui-test-harness.md` FR-3).

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::tool::{self, ToolError};

const FFMPEG: &str = "ffmpeg";
const CLIP_FILE: &str = "clip.mkv";
const SUBTITLES_FILE: &str = "clip.ass";
const FONT_FILE: &str = "Inter-Regular.ttf";
/// Attached to the clip, so mpv draws its subtitles without any system font (006, Decisions).
const INTER: &[u8] = include_bytes!("../../ui/fonts/Inter-Regular.ttf");
/// Long enough that no Layer B step reaches the clip's end.
const CLIP_SECONDS: u32 = 90;
/// One frame every 10 s, so Shuriken draws nothing between frames and the buffer wait of
/// `rules/ui-testing.md`, RULE-008 also works while the clip plays.
const STILL_PICTURE: &str = "smptebars=size=640x360:rate=1/10";
const SILENCE: &str = "anullsrc";

/// One cue for the whole clip, bottom centre (`Alignment` 2), where mpv's `sub-pos` lifts it.
const SUBTITLES: &str = "\
[Script Info]
ScriptType: v4.00+
PlayResX: 640
PlayResY: 360

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Inter,24,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,20,20,20,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:00.00,0:01:30.00,Default,,0,0,0,,The Journey's End
";

#[derive(Debug, thiserror::Error)]
pub enum ClipError {
    #[error("cannot write {}: {source}", file.display())]
    Write { file: PathBuf, source: io::Error },
    #[error("cannot encode the clip: {0}")]
    Encode(#[source] ToolError),
}

/// Writes the clip's subtitles and font into `folder`, encodes the clip from them with `ffmpeg`
/// as `clip.mkv` there, and returns its path.
///
/// # Errors
///
/// Returns [`ClipError::Write`] naming the file it cannot write, and [`ClipError::Encode`] when
/// `ffmpeg` cannot start or fails.
#[expect(
    dead_code,
    reason = "the Layer B run encodes the clip once it installs it in the test library"
)]
pub fn encode(folder: &Path) -> Result<PathBuf, ClipError> {
    encode_with(Path::new(FFMPEG), folder)
}

fn encode_with(ffmpeg: &Path, folder: &Path) -> Result<PathBuf, ClipError> {
    write(&folder.join(SUBTITLES_FILE), SUBTITLES.as_bytes())?;
    write(&folder.join(FONT_FILE), INTER)?;
    let mut command = Command::new(ffmpeg);
    command.args(ffmpeg_arguments(folder));
    tool::run(command).map_err(ClipError::Encode)?;
    Ok(folder.join(CLIP_FILE))
}

fn write(file: &Path, contents: &[u8]) -> Result<(), ClipError> {
    fs::write(file, contents).map_err(|source| ClipError::Write {
        file: file.to_owned(),
        source,
    })
}

/// The arguments that make `ffmpeg` encode [`CLIP_SECONDS`] of [`STILL_PICTURE`] in MPEG-4,
/// [`SILENCE`] in FLAC tagged `jpn`, and `clip.ass` in `folder` as the default subtitles, tagged
/// `eng` and titled `Full Subtitles`, with Inter attached, into `clip.mkv` in `folder`.
fn ffmpeg_arguments(folder: &Path) -> Vec<OsString> {
    let words = |words: &[&str]| -> Vec<OsString> { words.iter().map(OsString::from).collect() };
    [
        words(&["-nostdin", "-hide_banner", "-loglevel", "error", "-y"]),
        words(&["-f", "lavfi", "-i", STILL_PICTURE]),
        words(&["-f", "lavfi", "-i", SILENCE]),
        vec!["-i".into(), folder.join(SUBTITLES_FILE).into()],
        vec!["-attach".into(), folder.join(FONT_FILE).into()],
        words(&["-map", "0:v", "-map", "1:a", "-map", "2:s"]),
        vec!["-t".into(), CLIP_SECONDS.to_string().into()],
        words(&["-c:v", "mpeg4", "-c:a", "flac", "-c:s", "ass"]),
        words(&["-metadata:s:t:0", "mimetype=font/ttf"]),
        words(&["-metadata:s:a:0", "language=jpn"]),
        words(&["-metadata:s:s:0", "language=eng"]),
        words(&["-metadata:s:s:0", "title=Full Subtitles"]),
        words(&["-disposition:s:0", "default"]),
        vec![folder.join(CLIP_FILE).into()],
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    use tempfile::TempDir;

    use crate::tool::tests::write_script;

    const REPOSITORY_INTER: &str =
        concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/fonts/Inter-Regular.ttf");

    #[test]
    fn ffmpeg_arguments_encode_the_tagged_tracks_and_inter_into_the_clip() {
        let arguments = ffmpeg_arguments(Path::new("/work/clip"));

        let expected = [
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "smptebars=size=640x360:rate=1/10",
            "-f",
            "lavfi",
            "-i",
            "anullsrc",
            "-i",
            "/work/clip/clip.ass",
            "-attach",
            "/work/clip/Inter-Regular.ttf",
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-map",
            "2:s",
            "-t",
            "90",
            "-c:v",
            "mpeg4",
            "-c:a",
            "flac",
            "-c:s",
            "ass",
            "-metadata:s:t:0",
            "mimetype=font/ttf",
            "-metadata:s:a:0",
            "language=jpn",
            "-metadata:s:s:0",
            "language=eng",
            "-metadata:s:s:0",
            "title=Full Subtitles",
            "-disposition:s:0",
            "default",
            "/work/clip/clip.mkv",
        ];
        assert_eq!(arguments, expected.map(OsString::from));
    }

    /// The values of each `kind:` line in the `[section]` of [`SUBTITLES`], keyed by the names
    /// the section's `Format:` line gives them.
    fn subtitle_lines(section: &str, kind: &str) -> Vec<BTreeMap<&'static str, &'static str>> {
        let body = SUBTITLES
            .split(&format!("[{section}]\n"))
            .nth(1)
            .unwrap()
            .split("\n\n")
            .next()
            .unwrap();
        let names: Vec<&str> = body
            .lines()
            .find_map(|line| line.strip_prefix("Format: "))
            .unwrap()
            .split(", ")
            .collect();
        body.lines()
            .filter_map(|line| line.strip_prefix(kind)?.strip_prefix(": "))
            .map(|values| {
                names
                    .iter()
                    .copied()
                    .zip(values.splitn(names.len(), ','))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn the_subtitles_are_styled_in_inter_at_the_bottom_centre() {
        let styles = subtitle_lines("V4+ Styles", "Style");

        assert_eq!(styles.len(), 1, "{styles:?}");
        assert_eq!(styles[0]["Name"], "Default");
        assert_eq!(styles[0]["Fontname"], "Inter");
        assert_eq!(styles[0]["Alignment"], "2");
    }

    #[test]
    fn the_subtitles_hold_one_cue_from_the_start_to_the_end_of_the_clip() {
        let cues = subtitle_lines("Events", "Dialogue");

        assert_eq!(cues.len(), 1, "{cues:?}");
        assert_eq!(cues[0]["Start"], "0:00:00.00");
        let end = format!("0:{:02}:{:02}.00", CLIP_SECONDS / 60, CLIP_SECONDS % 60);
        assert_eq!(cues[0]["End"], end);
        assert_eq!(cues[0]["Style"], "Default");
        assert!(!cues[0]["Text"].is_empty());
    }

    /// What an encoding with a stand-in `ffmpeg` left: the folder it encoded into, the clip path
    /// it returned, and in `record`, the stand-in's arguments, one per line in `ffmpeg.args`, and
    /// copies of the subtitles and font it found in `folder`.
    struct RecordedEncoding {
        _tools: TempDir,
        record: TempDir,
        folder: TempDir,
        clip: PathBuf,
    }

    fn encode_with_a_recording_ffmpeg() -> RecordedEncoding {
        let (tools, record, folder) = (
            TempDir::new().unwrap(),
            TempDir::new().unwrap(),
            TempDir::new().unwrap(),
        );
        let ffmpeg = write_script(
            tools.path(),
            "ffmpeg",
            &format!(
                "printf '%s\\n' \"$@\" > '{record}/ffmpeg.args'\n\
                 cp '{folder}/clip.ass' '{folder}/Inter-Regular.ttf' '{record}'",
                record = record.path().display(),
                folder = folder.path().display()
            ),
        );
        let clip = encode_with(&ffmpeg, folder.path()).unwrap();
        RecordedEncoding {
            _tools: tools,
            record,
            folder,
            clip,
        }
    }

    #[test]
    fn encode_runs_ffmpeg_with_the_clip_arguments_and_returns_the_clip() {
        let RecordedEncoding {
            record,
            folder,
            clip,
            ..
        } = encode_with_a_recording_ffmpeg();

        assert_eq!(clip, folder.path().join("clip.mkv"));
        let logged = fs::read_to_string(record.path().join("ffmpeg.args")).unwrap();
        let expected: Vec<String> = ffmpeg_arguments(folder.path())
            .iter()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();
        assert_eq!(logged.lines().collect::<Vec<_>>(), expected);
    }

    #[test]
    fn encode_writes_the_subtitles_and_inter_before_ffmpeg_runs() {
        let RecordedEncoding { record, .. } = encode_with_a_recording_ffmpeg();

        let subtitles = fs::read_to_string(record.path().join("clip.ass")).unwrap();
        assert_eq!(subtitles, SUBTITLES);
        let font = fs::read(record.path().join("Inter-Regular.ttf")).unwrap();
        assert!(
            font == fs::read(REPOSITORY_INTER).unwrap(),
            "not ui/fonts' Inter"
        );
    }

    #[test]
    fn a_failing_ffmpeg_fails_the_encoding_with_its_error_output() {
        let (tools, folder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        let ffmpeg = write_script(tools.path(), "ffmpeg", "echo 'Unknown encoder' >&2; exit 1");

        let error = encode_with(&ffmpeg, folder.path()).unwrap_err();

        let ClipError::Encode(ToolError::Failed { stderr, .. }) = &error else {
            panic!("expected a failed encoding, got {error:?}");
        };
        assert_eq!(stderr, "Unknown encoder");
        assert!(
            error.to_string().starts_with("cannot encode the clip: "),
            "{error}"
        );
    }

    #[test]
    fn encode_names_the_file_it_cannot_write() {
        let parent = TempDir::new().unwrap();
        let folder = parent.path().join("missing");

        let error = encode_with(Path::new("true"), &folder).unwrap_err();

        let ClipError::Write { file, .. } = &error else {
            panic!("expected a write error, got {error:?}");
        };
        assert_eq!(*file, folder.join("clip.ass"));
        assert!(error.to_string().contains("missing/clip.ass"), "{error}");
    }
}
