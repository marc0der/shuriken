//! The playable clip Layer B plays: a still picture, silent Japanese audio and one English
//! subtitle cue styled in Inter, encoded with `ffmpeg`, installed in the test library in place of
//! one listed file and padded to that file's listed size, then checked with `ffprobe`
//! (`specs/006-playback-overlays.md`, its override of `specs/003-ui-test-harness.md` FR-3).

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::library::{self, MalformedLine};

use crate::tool::{self, ToolError};

/// The test library file the clip replaces, below the library root: 葬送のフリーレン's first
/// episode (006, its override of 003 FR-3).
pub const CLIP_PATH: &str = "葬送のフリーレン/葬送のフリーレン 第01話 冒険の終わり.mkv";

pub(crate) const FFMPEG: &str = "ffmpeg";
const FFPROBE: &str = "ffprobe";
/// Makes `ffprobe` print the duration of the file named after these, in seconds alone.
const DURATION_QUERY: [&str; 6] = [
    "-v",
    "error",
    "-show_entries",
    "format=duration",
    "-of",
    "default=noprint_wrappers=1:nokey=1",
];
const CLIP_FILE: &str = "clip.mkv";
const SUBTITLES_FILE: &str = "clip.ass";
const FONT_FILE: &str = "Inter-Regular.ttf";
/// Attached to the clip, so mpv draws its subtitles without any system font (006, Decisions).
pub(crate) const INTER: &[u8] = include_bytes!("../../ui/fonts/Inter-Regular.ttf");
/// Long enough that no Layer B step reaches the clip's end.
const CLIP_SECONDS: u32 = 90;
/// The shortest clip [`check`] passes (006, its override of 003 FR-3).
const MIN_CLIP_SECONDS: f64 = 60.0;
/// The ID of an EBML Void element, which Matroska readers skip wherever it lies.
const EBML_VOID_ID: u8 = 0xEC;
/// The first byte of an eight-byte EBML size: its length marker, before seven bytes of size.
const EIGHT_BYTE_SIZE_MARKER: u8 = 0x01;
/// The Void element's ID, then its eight-byte size.
const VOID_HEADER_LEN: usize = 9;
/// One frame every 10 s, so Shuriken draws nothing between frames and the buffer wait of
/// `rules/ui-testing.md`, RULE-008 also works while the clip plays. [`ffmpeg_arguments`] makes
/// each frame a keyframe, so a seek lands on the frame it asks for (007, Layer B playback).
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
    #[error(transparent)]
    List(#[from] MalformedLine),
    #[error("test-library.txt does not list `{CLIP_PATH}`, the file the clip replaces")]
    NotListed,
    #[error("cannot read {}: {source}", file.display())]
    Read { file: PathBuf, source: io::Error },
    #[error(
        "a clip of {clip_size} bytes and its padding header exceed the {listed} bytes \
         test-library.txt lists for it"
    )]
    TooLarge { clip_size: u64, listed: u64 },
    #[error("{} is {size} bytes, not the {listed} test-library.txt lists", file.display())]
    WrongSize {
        file: PathBuf,
        size: u64,
        listed: u64,
    },
    #[error("cannot read the duration of the clip: {0}")]
    Probe(#[source] ToolError),
    #[error("`ffprobe` gave `{0}`, not a duration in seconds")]
    NotADuration(String),
    #[error("{} lasts {seconds} s, under {MIN_CLIP_SECONDS} s", file.display())]
    TooShort { file: PathBuf, seconds: f64 },
}

/// Writes the clip's subtitles and font into `folder`, encodes the clip from them with `ffmpeg`
/// as `clip.mkv` there, and returns its path.
///
/// # Errors
///
/// Returns [`ClipError::Write`] naming the file it cannot write, and [`ClipError::Encode`] when
/// `ffmpeg` cannot start or fails.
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

/// Copies `clip` over the file at [`CLIP_PATH`] below `library`, pads it with an EBML Void
/// element to the size `test-library.txt` lists for that file, its zeros left sparse, and returns
/// its path.
///
/// # Errors
///
/// Returns [`ClipError::List`] or [`ClipError::NotListed`] when the list gives no size,
/// [`ClipError::Read`] naming a clip it cannot read, [`ClipError::TooLarge`] when the clip and
/// the Void element's header exceed that size, and [`ClipError::Write`] naming the installed file
/// when it cannot be written.
pub fn install(clip: &Path, library: &Path) -> Result<PathBuf, ClipError> {
    let listed = listed_size()?;
    let clip_size = size(clip)?;
    let header = void_header(clip_size, listed)?;
    let installed = library.join(CLIP_PATH);
    let pad = || -> io::Result<()> {
        fs::copy(clip, &installed)?;
        append_padding(&installed, &header, listed)
    };
    pad().map_err(|source| ClipError::Write {
        file: installed.clone(),
        source,
    })?;
    Ok(installed)
}

/// Appends `header` to `file` and sets its length to `listed`, leaving the zeros after the header
/// sparse.
pub(crate) fn append_padding(
    file: &Path,
    header: &[u8; VOID_HEADER_LEN],
    listed: u64,
) -> io::Result<()> {
    let mut file = OpenOptions::new().append(true).open(file)?;
    file.write_all(header)?;
    file.set_len(listed)
}

/// The header of the EBML Void element that pads a clip of `clip_size` bytes to `listed` bytes:
/// its ID, then an eight-byte size counting the zeros after the header.
pub(crate) fn void_header(clip_size: u64, listed: u64) -> Result<[u8; VOID_HEADER_LEN], ClipError> {
    let zeros = listed
        .checked_sub(clip_size.saturating_add(VOID_HEADER_LEN as u64))
        .ok_or(ClipError::TooLarge { clip_size, listed })?;
    let mut header = [0; VOID_HEADER_LEN];
    header[0] = EBML_VOID_ID;
    header[1] = EIGHT_BYTE_SIZE_MARKER;
    header[2..].copy_from_slice(&zeros.to_be_bytes()[1..]);
    Ok(header)
}

/// Checks the clip installed at `file`: it has the size `test-library.txt` lists for
/// [`CLIP_PATH`], and `ffprobe` finds it lasts at least [`MIN_CLIP_SECONDS`].
///
/// # Errors
///
/// Returns [`ClipError::List`] or [`ClipError::NotListed`] when the list gives no size,
/// [`ClipError::Read`] or [`ClipError::WrongSize`] when `file` lacks that size,
/// [`ClipError::Probe`] when `ffprobe` cannot start or fails, [`ClipError::NotADuration`] when it
/// prints no duration, and [`ClipError::TooShort`] when the duration is shorter.
pub fn check(file: &Path) -> Result<(), ClipError> {
    check_with(Path::new(FFPROBE), file)
}

fn check_with(ffprobe: &Path, file: &Path) -> Result<(), ClipError> {
    let listed = listed_size()?;
    let size = size(file)?;
    if size != listed {
        return Err(ClipError::WrongSize {
            file: file.to_owned(),
            size,
            listed,
        });
    }
    let mut command = Command::new(ffprobe);
    command.args(DURATION_QUERY).arg(file);
    let seconds = parse_duration(&tool::run(command).map_err(ClipError::Probe)?)?;
    if seconds < MIN_CLIP_SECONDS {
        return Err(ClipError::TooShort {
            file: file.to_owned(),
            seconds,
        });
    }
    Ok(())
}

/// The seconds in what `ffprobe` prints for [`DURATION_QUERY`], such as `90.000000`.
fn parse_duration(output: &str) -> Result<f64, ClipError> {
    let text = output.trim();
    text.parse::<f64>()
        .ok()
        .filter(|seconds| seconds.is_finite())
        .ok_or_else(|| ClipError::NotADuration(text.to_owned()))
}

/// The size `test-library.txt` lists for the file at [`CLIP_PATH`].
fn listed_size() -> Result<u64, ClipError> {
    library::entries()?
        .into_iter()
        .find(|entry| entry.path == Path::new(CLIP_PATH))
        .map(|entry| entry.size)
        .ok_or(ClipError::NotListed)
}

fn size(file: &Path) -> Result<u64, ClipError> {
    fs::metadata(file)
        .map(|metadata| metadata.len())
        .map_err(|source| ClipError::Read {
            file: file.to_owned(),
            source,
        })
}

/// The arguments that make `ffmpeg` encode [`CLIP_SECONDS`] of [`STILL_PICTURE`] in MPEG-4 with a
/// keyframe on every frame, [`SILENCE`] in FLAC tagged `jpn`, and `clip.ass` in `folder` as the default subtitles, tagged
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
        words(&["-c:v", "mpeg4", "-g", "1", "-c:a", "flac", "-c:s", "ass"]),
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
pub(crate) mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::fs::File;
    use std::os::unix::fs::FileExt;

    use tempfile::TempDir;

    use crate::tool::tests::write_script;

    const REPOSITORY_INTER: &str =
        concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/fonts/Inter-Regular.ttf");
    /// Stands in for the encoded clip: the EBML magic number, then text.
    pub(crate) const FAKE_CLIP: &[u8] = b"\x1a\x45\xdf\xa3 stands in for the encoded clip";
    const MIB: u64 = 1024 * 1024;
    /// How many bytes the tests read where they expect zeros.
    const ZEROS_READ: usize = 4096;

    pub(crate) fn listed() -> u64 {
        listed_size().unwrap()
    }

    /// A folder holding a generated test library in `library`.
    fn generated_library() -> (TempDir, PathBuf) {
        let folder = TempDir::new().unwrap();
        let library = folder.path().join("library");
        library::generate(&library).unwrap();
        (folder, library)
    }

    pub(crate) fn write_fake_clip(folder: &Path) -> PathBuf {
        let clip = folder.join("clip.mkv");
        fs::write(&clip, FAKE_CLIP).unwrap();
        clip
    }

    /// A generated test library with the fake clip installed in it, at the path `install` gave.
    struct InstalledClip {
        _folder: TempDir,
        library: PathBuf,
        installed: PathBuf,
    }

    fn installed_fake_clip() -> InstalledClip {
        let (folder, library) = generated_library();
        let clip = write_fake_clip(folder.path());
        let installed = install(&clip, &library).unwrap();
        InstalledClip {
            _folder: folder,
            library,
            installed,
        }
    }

    pub(crate) fn read_at(file: &Path, offset: u64, len: usize) -> Vec<u8> {
        let mut bytes = vec![0; len];
        File::open(file)
            .unwrap()
            .read_exact_at(&mut bytes, offset)
            .unwrap();
        bytes
    }

    fn all_zero(bytes: &[u8]) -> bool {
        bytes.iter().all(|byte| *byte == 0)
    }

    #[test]
    fn the_clip_replaces_a_file_the_test_library_lists() {
        let entries: Vec<_> = library::entries()
            .unwrap()
            .into_iter()
            .filter(|entry| entry.path == Path::new(CLIP_PATH))
            .collect();

        assert_eq!(entries.len(), 1, "{entries:?}");
        assert_eq!(listed(), entries[0].size);
    }

    #[test]
    fn install_copies_the_clip_over_its_library_file_at_the_listed_size() {
        let clip = installed_fake_clip();

        assert_eq!(clip.installed, clip.library.join(CLIP_PATH));
        assert_eq!(fs::metadata(&clip.installed).unwrap().len(), listed());
        assert_eq!(read_at(&clip.installed, 0, FAKE_CLIP.len()), FAKE_CLIP);
    }

    #[test]
    fn install_follows_the_clip_with_a_void_header_counting_the_zeros_after_it() {
        let clip = installed_fake_clip();
        let header_start = FAKE_CLIP.len() as u64;
        let zeros_start = header_start + 9;

        let mut expected = vec![0xEC, 0x01];
        expected.extend_from_slice(&(listed() - zeros_start).to_be_bytes()[1..]);
        assert_eq!(read_at(&clip.installed, header_start, 9), expected);
        assert!(all_zero(&read_at(&clip.installed, zeros_start, ZEROS_READ)));
        let last_bytes = read_at(&clip.installed, listed() - ZEROS_READ as u64, ZEROS_READ);
        assert!(all_zero(&last_bytes));
    }

    #[test]
    fn install_leaves_the_zeros_sparse() {
        let clip = installed_fake_clip();

        let space = library::disk_space(&fs::metadata(&clip.installed).unwrap());

        assert!(
            space < MIB,
            "the installed clip takes {space} bytes of disk"
        );
    }

    #[test]
    fn install_refuses_a_clip_too_large_for_the_listed_size_and_leaves_the_library_file() {
        let (folder, library) = generated_library();
        let clip = folder.path().join("clip.mkv");
        File::create(&clip).unwrap().set_len(listed() - 8).unwrap();

        let error = install(&clip, &library).unwrap_err();

        assert!(
            matches!(error, ClipError::TooLarge { clip_size, listed: size }
                if clip_size == listed() - 8 && size == listed()),
            "{error:?}"
        );
        let library_file = fs::metadata(library.join(CLIP_PATH)).unwrap();
        assert_eq!(library_file.len(), listed());
        assert!(library::disk_space(&library_file) < MIB);
    }

    #[test]
    fn install_names_a_clip_it_cannot_read() {
        let (folder, library) = generated_library();
        let missing = folder.path().join("missing.mkv");

        let error = install(&missing, &library).unwrap_err();

        assert!(
            matches!(&error, ClipError::Read { file, .. } if *file == missing),
            "{error:?}"
        );
    }

    #[test]
    fn install_names_the_library_file_it_cannot_write() {
        let folder = TempDir::new().unwrap();
        let clip = write_fake_clip(folder.path());
        let ungenerated_library = folder.path().join("library");

        let error = install(&clip, &ungenerated_library).unwrap_err();

        assert!(
            matches!(&error, ClipError::Write { file, .. }
                if *file == ungenerated_library.join(CLIP_PATH)),
            "{error:?}"
        );
    }

    #[test]
    fn void_header_counts_the_zeros_after_it_in_seven_big_endian_bytes() {
        let header = void_header(1000, 1009 + 0x01_0203_0405_0607).unwrap();

        assert_eq!(
            header,
            [0xEC, 0x01, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07]
        );
    }

    #[test]
    fn void_header_fits_a_clip_that_leaves_room_for_the_header_alone() {
        assert_eq!(
            void_header(91, 100).unwrap(),
            [0xEC, 0x01, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn void_header_refuses_a_clip_without_room_for_the_header() {
        let error = void_header(92, 100).unwrap_err();

        assert!(
            matches!(
                error,
                ClipError::TooLarge {
                    clip_size: 92,
                    listed: 100
                }
            ),
            "{error:?}"
        );
    }

    /// A stand-in `ffprobe` in `folder` that writes its arguments, one per line, to
    /// `ffprobe.args` beside it, then runs `body`.
    fn recording_ffprobe(folder: &Path, body: &str) -> PathBuf {
        write_script(
            folder,
            "ffprobe",
            &format!(
                "printf '%s\\n' \"$@\" > '{}/ffprobe.args'\n{body}",
                folder.display()
            ),
        )
    }

    /// What [`check_with`] gives for the generated library file at [`CLIP_PATH`], resized to
    /// `size`, with a stand-in `ffprobe` that runs `ffprobe_body`, and the stand-in's arguments
    /// when it ran.
    fn check_library_file(
        size: u64,
        ffprobe_body: &str,
    ) -> (Result<(), ClipError>, PathBuf, Option<String>) {
        let (folder, library) = generated_library();
        let ffprobe = recording_ffprobe(folder.path(), ffprobe_body);
        let file = library.join(CLIP_PATH);
        File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_len(size)
            .unwrap();

        let outcome = check_with(&ffprobe, &file);

        let arguments = fs::read_to_string(folder.path().join("ffprobe.args")).ok();
        (outcome, file, arguments)
    }

    #[test]
    fn check_passes_a_file_of_the_listed_size_lasting_60_s() {
        let (outcome, file, arguments) = check_library_file(listed(), "echo 60.000000");

        outcome.unwrap();
        let expected = [
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            file.to_str().unwrap(),
        ];
        assert_eq!(arguments.unwrap().lines().collect::<Vec<_>>(), expected);
    }

    #[test]
    fn check_fails_a_file_of_another_size_before_ffprobe_runs() {
        let (outcome, file, arguments) = check_library_file(listed() + 1, "echo 90.000000");

        let error = outcome.unwrap_err();
        assert!(
            matches!(&error, ClipError::WrongSize { file: checked, size, listed: expected }
                if *checked == file && *size == listed() + 1 && *expected == listed()),
            "{error:?}"
        );
        assert_eq!(arguments, None);
    }

    #[test]
    fn check_fails_a_clip_under_60_s() {
        let (outcome, file, _) = check_library_file(listed(), "echo 59.999000");

        let error = outcome.unwrap_err();
        assert!(
            matches!(&error, ClipError::TooShort { file: checked, seconds }
                if *checked == file && *seconds == 59.999),
            "{error:?}"
        );
        assert!(
            error.to_string().ends_with(" lasts 59.999 s, under 60 s"),
            "{error}"
        );
    }

    #[test]
    fn check_fails_when_ffprobe_prints_no_duration() {
        let (outcome, ..) = check_library_file(listed(), "echo N/A");

        let error = outcome.unwrap_err();
        assert!(
            matches!(&error, ClipError::NotADuration(output) if output == "N/A"),
            "{error:?}"
        );
    }

    #[test]
    fn check_fails_with_the_error_output_of_a_failing_ffprobe() {
        let (outcome, ..) = check_library_file(
            listed(),
            "echo 'Invalid data found when processing input' >&2; exit 1",
        );

        let error = outcome.unwrap_err();
        let ClipError::Probe(ToolError::Failed { stderr, .. }) = &error else {
            panic!("expected a failed ffprobe, got {error:?}");
        };
        assert_eq!(stderr, "Invalid data found when processing input");
    }

    #[test]
    fn parse_duration_reads_the_seconds_ffprobe_prints() {
        assert_eq!(parse_duration("90.000000\n").unwrap(), 90.0);
        assert_eq!(parse_duration("59.999").unwrap(), 59.999);
    }

    #[test]
    fn parse_duration_refuses_what_is_not_a_finite_number_of_seconds() {
        for output in ["N/A\n", "", "nan", "inf", "90 s"] {
            let error = parse_duration(output).unwrap_err();

            assert!(
                matches!(&error, ClipError::NotADuration(text) if text == output.trim()),
                "{output:?}: {error:?}"
            );
        }
    }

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
            "-g",
            "1",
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
