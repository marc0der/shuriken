//! The media of the demo library: the lengths of its files, the fonts they attach, the subtitles
//! each one carries and the `ffmpeg` arguments that encode them (`specs/016-demo-library.md`,
//! FR-2 to FR-6).

use std::ffi::OsString;
use std::path::Path;

/// The font that draws the time played in each picture.
pub const INTER_FILE: &str = "Inter-Regular.ttf";
/// The font attached to each file, so mpv draws its subtitles in Japanese without a system font.
pub const NOTO_SANS_JP_FILE: &str = "NotoSansJP-Regular.otf";
pub const SUBTITLES_FILE: &str = "subtitles.ass";

const FILM_SECONDS: u32 = 300;
const EPISODE_SECONDS: u32 = 180;
const SECONDS_IN_MINUTE: u32 = 60;
const SECONDS_IN_HOUR: u32 = 3600;

/// A black picture with a square crossing its lower part and the time played in [`INTER_FILE`]
/// at its centre. `ffmpeg` runs in the folder that holds the font, which `drawtext` finds by that
/// name alone.
const PICTURE: &str = concat!(
    r"color=c=black:s=1280x720:r=24[bg];color=c=white:s=80x80:r=24[square];[bg][square]overlay=x=mod(t*160\,1200):y=440",
    r",drawtext=fontfile=Inter-Regular.ttf:text=%{pts\\:hms}:fontsize=120:fontcolor=white:x=(w-text_w)/2:y=(h-text_h)/2",
);
/// Silence but for a 0.1 s beep at 1 kHz at every whole ten seconds.
const BEEPS: &str = r"aevalsrc=if(lt(mod(t\,10)\,0.1)\,0.5*sin(2*PI*1000*t)\,0):s=48000";

/// How long the demo file at `path`, below the demo library, lasts: 300 seconds for a film and
/// 180 for an episode. A film is a file at the top of the library or in a folder whose name ends
/// in a year in brackets, such as `Spirited Away (2001)`.
#[must_use]
pub fn seconds(path: &Path) -> u32 {
    if is_film(path) {
        FILM_SECONDS
    } else {
        EPISODE_SECONDS
    }
}

fn is_film(path: &Path) -> bool {
    path.components().count() == 1
        || path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|folder| ends_in_bracketed_year(&folder.to_string_lossy()))
}

fn ends_in_bracketed_year(name: &str) -> bool {
    let Some([b'(', year @ .., b')']) = name.as_bytes().last_chunk::<6>() else {
        return false;
    };
    year.iter().all(u8::is_ascii_digit)
}

/// The ASS script of a demo file: one cue of `name` for the whole of its `seconds`, bottom
/// centre, in Noto Sans JP.
#[must_use]
pub fn subtitles(name: &str, seconds: u32) -> String {
    let end = format!(
        "{}:{:02}:{:02}.00",
        seconds / SECONDS_IN_HOUR,
        seconds % SECONDS_IN_HOUR / SECONDS_IN_MINUTE,
        seconds % SECONDS_IN_MINUTE,
    );
    format!(
        "\
[Script Info]
ScriptType: v4.00+
PlayResX: 1280
PlayResY: 720

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Noto Sans JP,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,20,20,20,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:00.00,{end},Default,,0,0,0,,{name}
"
    )
}

/// The flags every `ffmpeg` run starts with, as in `clip.rs` of the `xtask` binary.
const FIRST_FLAGS: [&str; 5] = ["-nostdin", "-hide_banner", "-loglevel", "error", "-y"];

fn words(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

/// The file [`master_arguments`] encodes for a demo file of `seconds`, in the folder `ffmpeg`
/// runs in.
#[must_use]
pub fn master_file(seconds: u32) -> String {
    format!("master-{seconds}.mkv")
}

/// The arguments that make `ffmpeg` encode `seconds` of [`PICTURE`] in H.264 with a keyframe
/// every second, and [`BEEPS`] in AAC, into [`master_file`]. The demo files of one length share
/// this encoding, the slow part of the build.
#[must_use]
pub fn master_arguments(seconds: u32) -> Vec<OsString> {
    [
        words(&FIRST_FLAGS),
        words(&["-f", "lavfi", "-i", PICTURE]),
        words(&["-f", "lavfi", "-i", BEEPS]),
        vec!["-t".into(), seconds.to_string().into()],
        words(&[
            "-c:v", "libx264", "-preset", "veryfast", "-crf", "28", "-g", "24",
        ]),
        words(&["-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "48k"]),
        vec![master_file(seconds).into()],
    ]
    .concat()
}

/// The arguments that make `ffmpeg` copy the picture and sound of [`master_file`], tagged `jpn`,
/// and add [`SUBTITLES_FILE`] as the default subtitles, tagged `eng` and titled `Full Subtitles`,
/// with Noto Sans JP attached, into `output`.
#[must_use]
pub fn mux_arguments(seconds: u32, output: &Path) -> Vec<OsString> {
    [
        words(&FIRST_FLAGS),
        vec!["-i".into(), master_file(seconds).into()],
        words(&["-i", SUBTITLES_FILE]),
        words(&["-attach", NOTO_SANS_JP_FILE]),
        words(&["-map", "0:v", "-map", "0:a", "-map", "1:s"]),
        words(&["-c:v", "copy", "-c:a", "copy", "-c:s", "ass"]),
        words(&["-metadata:s:t:0", "mimetype=font/otf"]),
        words(&["-metadata:s:a:0", "language=jpn"]),
        words(&["-metadata:s:s:0", "language=eng"]),
        words(&["-metadata:s:s:0", "title=Full Subtitles"]),
        words(&["-disposition:s:0", "default"]),
        vec![output.into()],
    ]
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;

    const LISTED_FILMS: usize = 6;

    fn listed_paths() -> Vec<std::path::PathBuf> {
        library::entries()
            .unwrap()
            .into_iter()
            .map(|entry| entry.path)
            .collect()
    }

    #[test]
    fn seconds_is_300_for_exactly_6_listed_files_and_180_for_the_rest() {
        let paths = listed_paths();
        let films = paths
            .iter()
            .filter(|path| seconds(path) == FILM_SECONDS)
            .count();
        let episodes = paths
            .iter()
            .filter(|path| seconds(path) == EPISODE_SECONDS)
            .count();

        assert_eq!(films, LISTED_FILMS);
        assert_eq!(episodes, paths.len() - LISTED_FILMS);
    }

    #[test]
    fn seconds_is_300_for_a_file_at_the_top_or_in_a_year_folder() {
        for film in [
            "Akira (1988).mkv",
            "Paprika (2006).mp4",
            "Spirited Away (2001)/Spirited Away (2001).mkv",
            "Amélie (2001)/Amélie (2001).mkv",
        ] {
            assert_eq!(seconds(Path::new(film)), FILM_SECONDS, "{film}");
        }
    }

    #[test]
    fn seconds_is_180_for_a_file_in_a_folder_that_does_not_end_in_a_year() {
        for episode in [
            "Cowboy Bebop/Cowboy Bebop - S01E01 - Asteroid Blues.mkv",
            "Attack on Titan/Season 1/Attack on Titan - S01E01 - To You, in 2000 Years.mkv",
            "Show (2001) Extras/Extra.mkv",
            "Show (200)/Episode.mkv",
            "Show (20x1)/Episode.mkv",
            "Show 2001/Episode.mkv",
            "Show [2001]/Episode.mkv",
            "Show (2001/Episode.mkv",
        ] {
            assert_eq!(seconds(Path::new(episode)), EPISODE_SECONDS, "{episode}");
        }
    }

    #[test]
    fn subtitles_end_at_the_seconds_given() {
        for (length, end) in [
            (180, "0:03:00.00"),
            (300, "0:05:00.00"),
            (3661, "1:01:01.00"),
        ] {
            let cue = format!("Dialogue: 0,0:00:00.00,{end},Default,,0,0,0,,Name\n");

            assert!(subtitles("Name", length).ends_with(&cue), "{length}");
        }
    }

    #[test]
    fn subtitles_show_the_name_in_noto_sans_jp_on_a_1280_by_720_script() {
        let script = subtitles("葬送のフリーレン 第01話 冒険の終わり", 180);

        assert!(script.contains("\nPlayResX: 1280\n"), "{script}");
        assert!(script.contains("\nPlayResY: 720\n"), "{script}");
        assert!(
            script.contains("\nStyle: Default,Noto Sans JP,48,"),
            "{script}"
        );
        assert_eq!(
            script
                .lines()
                .filter(|line| line.starts_with("Dialogue: "))
                .collect::<Vec<_>>(),
            [
                "Dialogue: 0,0:00:00.00,0:03:00.00,Default,,0,0,0,,葬送のフリーレン 第01話 冒険の終わり"
            ],
        );
    }

    #[test]
    fn subtitles_of_every_listed_name_need_no_ass_escape() {
        for path in listed_paths() {
            let name = path.file_stem().unwrap().to_string_lossy();

            assert!(!name.contains(['{', '}', '\\', '\n']), "{name}");
        }
    }

    #[test]
    fn master_arguments_encode_the_picture_and_beeps_into_the_master_file() {
        let expected = [
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            r"color=c=black:s=1280x720:r=24[bg];color=c=white:s=80x80:r=24[square];[bg][square]overlay=x=mod(t*160\,1200):y=440,drawtext=fontfile=Inter-Regular.ttf:text=%{pts\\:hms}:fontsize=120:fontcolor=white:x=(w-text_w)/2:y=(h-text_h)/2",
            "-f",
            "lavfi",
            "-i",
            r"aevalsrc=if(lt(mod(t\,10)\,0.1)\,0.5*sin(2*PI*1000*t)\,0):s=48000",
            "-t",
            "180",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "28",
            "-g",
            "24",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "48k",
            "master-180.mkv",
        ];

        assert_eq!(master_arguments(180), expected.map(OsString::from));
    }

    #[test]
    fn master_arguments_draw_the_time_in_the_font_the_build_writes() {
        assert!(
            PICTURE.contains(&format!("drawtext=fontfile={INTER_FILE}:")),
            "{PICTURE}"
        );
    }

    #[test]
    fn master_arguments_take_the_length_and_file_name_from_the_seconds() {
        let arguments = master_arguments(300);

        let length = arguments.iter().position(|word| word == "-t").unwrap();
        assert_eq!(arguments[length + 1], "300");
        assert_eq!(arguments.last().unwrap(), "master-300.mkv");
    }

    #[test]
    fn mux_arguments_copy_the_master_and_attach_noto_sans_jp_into_the_output() {
        let expected = [
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
            "master-180.mkv",
            "-i",
            "subtitles.ass",
            "-attach",
            "NotoSansJP-Regular.otf",
            "-map",
            "0:v",
            "-map",
            "0:a",
            "-map",
            "1:s",
            "-c:v",
            "copy",
            "-c:a",
            "copy",
            "-c:s",
            "ass",
            "-metadata:s:t:0",
            "mimetype=font/otf",
            "-metadata:s:a:0",
            "language=jpn",
            "-metadata:s:s:0",
            "language=eng",
            "-metadata:s:s:0",
            "title=Full Subtitles",
            "-disposition:s:0",
            "default",
            "/library/3.mkv",
        ];

        assert_eq!(
            mux_arguments(180, Path::new("/library/3.mkv")),
            expected.map(OsString::from)
        );
    }

    #[test]
    fn mux_arguments_read_the_master_of_the_seconds_given() {
        let arguments = mux_arguments(300, Path::new("out.mkv"));

        assert_eq!(
            arguments[5..7],
            ["-i", "master-300.mkv"].map(OsString::from)
        );
    }
}
