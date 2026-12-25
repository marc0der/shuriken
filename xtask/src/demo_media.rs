//! The media of the demo library: what its files hold, how `ffmpeg` encodes them, and the demo
//! series.
//!
//! That is the lengths of its files, the fonts they attach, the subtitles each one carries, the
//! `ffmpeg` arguments that encode them, the record of which files the build made
//! (`specs/016-demo-library.md`, FR-2 to FR-7) and the demo series with its chapters and cues
//! (`specs/022-skip-countdown.md`, FR-8 to FR-10).

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::media::{Cue, FIRST_FLAGS, cues_script, subtitles_script, words};

/// The font that draws the time played in each picture.
pub const INTER_FILE: &str = "Inter-Regular.ttf";
/// The font attached to each file, so mpv draws its subtitles in Japanese without a system font.
pub const NOTO_SANS_JP_FILE: &str = "NotoSansJP-Regular.otf";
pub const SUBTITLES_FILE: &str = "subtitles.ass";
/// The file, in the folder `ffmpeg` runs in, that holds the chapters of a demo series episode.
pub const CHAPTERS_FILE: &str = "chapters.txt";

/// The folder at the top of the demo library where the build keeps what it needs between runs,
/// out of Shuriken's sight because it starts with a dot.
pub const STATE_FOLDER: &str = ".shuriken-demo";
/// The file of [`STATE_FOLDER`] that lists the demo files the build made, one path a line.
pub const MADE_FILE: &str = "made.txt";
/// The folder of [`STATE_FOLDER`] where the build encodes, until it moves a finished file to its
/// listed path.
pub const PARTIAL_FOLDER: &str = "partial";

const FILM_SECONDS: u32 = 300;
const EPISODE_SECONDS: u32 = 180;
/// How long each episode of [`DEMO_SERIES`] lasts: 22:52.
pub const SERIES_SECONDS: u32 = 1372;
const PART_A_START: u32 = 90;
const ENDING_START: u32 = 1265;
const PREVIEW_START: u32 = 1355;
const PLAY_WIDTH: u32 = 1280;
const PLAY_HEIGHT: u32 = 720;
const SUBTITLES_FONT: &str = "Noto Sans JP";
const SUBTITLES_FONT_SIZE: u32 = 48;

/// A black picture with a square crossing its lower part and the time played in [`INTER_FILE`]
/// at its centre. `ffmpeg` runs in the folder that holds the font, which `drawtext` finds by that
/// name alone.
const PICTURE: &str = concat!(
    r"color=c=black:s=1280x720:r=24[bg];color=c=white:s=80x80:r=24[square];[bg][square]overlay=x=mod(t*160\,1200):y=440",
    r",drawtext=fontfile=Inter-Regular.ttf:text=%{pts\\:hms}:fontsize=120:fontcolor=white:x=(w-text_w)/2:y=(h-text_h)/2",
);
/// Silence but for a 0.1 s beep at 1 kHz at every whole ten seconds.
const BEEPS: &str = r"aevalsrc=if(lt(mod(t\,10)\,0.1)\,0.5*sin(2*PI*1000*t)\,0):s=48000";

/// How long a file of the test library's list at `path`, below the demo library, lasts: 300
/// seconds for a film and 180 for an episode. A film is a file at the top of the library or in a
/// folder whose name ends in a year in brackets, such as `Spirited Away (2001)`. A demo series
/// episode lasts [`SERIES_SECONDS`] instead.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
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
    subtitles_script(
        PLAY_WIDTH,
        PLAY_HEIGHT,
        SUBTITLES_FONT,
        SUBTITLES_FONT_SIZE,
        seconds,
        name,
    )
}

/// An episode of the demo series, below the demo library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeriesEpisode {
    pub path: &'static str,
    /// The second where its `Part B` chapter starts.
    pub part_b: u32,
}

/// A named part of a demo series episode, from `start` to `end`, in seconds from the start of the
/// file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chapter {
    pub title: &'static str,
    pub start: u32,
    pub end: u32,
}

/// The episodes the demo library holds besides the test library's list, each of
/// [`SERIES_SECONDS`].
pub const DEMO_SERIES: [SeriesEpisode; 3] = [
    SeriesEpisode {
        path: "Gantz/Gantz - S01E01.mkv",
        part_b: 674,
    },
    SeriesEpisode {
        path: "Gantz/Gantz - S01E02.mkv",
        part_b: 640,
    },
    SeriesEpisode {
        path: "Gantz/Gantz - S01E03.mkv",
        part_b: 717,
    },
];

impl SeriesEpisode {
    /// Its five chapters in order, each ending where the next starts and `Preview` at
    /// [`SERIES_SECONDS`]: the intro is `Opening`, the end `Ending` and `Preview`.
    #[must_use]
    pub fn chapters(&self) -> [Chapter; 5] {
        const TITLES: [&str; 5] = ["Opening", "Part A", "Part B", "Ending", "Preview"];
        let starts = [0, PART_A_START, self.part_b, ENDING_START, PREVIEW_START];
        std::array::from_fn(|index| Chapter {
            title: TITLES[index],
            start: starts[index],
            end: starts.get(index + 1).copied().unwrap_or(SERIES_SECONDS),
        })
    }
}

/// The ASS script of a demo series episode: one cue for each of its chapters, for the whole of
/// that chapter, reading the file's name without its extension, a middle dot and the chapter's
/// title, bottom centre, in Noto Sans JP.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[must_use]
pub fn series_subtitles(episode: &SeriesEpisode) -> String {
    let name = Path::new(episode.path)
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let cues: Vec<Cue> = episode
        .chapters()
        .iter()
        .map(|chapter| Cue {
            start: chapter.start,
            end: chapter.end,
            text: format!("{name} · {}", chapter.title),
        })
        .collect();
    cues_script(
        PLAY_WIDTH,
        PLAY_HEIGHT,
        SUBTITLES_FONT,
        SUBTITLES_FONT_SIZE,
        &cues,
    )
}

/// The `ffmpeg` metadata file, written to [`CHAPTERS_FILE`], that gives a demo series episode its
/// chapters: each from its `start` to its `end`, in whole seconds, under its title.
#[must_use]
pub fn chapters_metadata(episode: &SeriesEpisode) -> String {
    let chapters: String = episode
        .chapters()
        .iter()
        .map(|chapter| {
            format!(
                "[CHAPTER]\nTIMEBASE=1/1\nSTART={}\nEND={}\ntitle={}\n",
                chapter.start, chapter.end, chapter.title
            )
        })
        .collect();
    format!(";FFMETADATA1\n{chapters}")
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
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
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
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[must_use]
pub fn mux_arguments(seconds: u32, output: &Path) -> Vec<OsString> {
    mux_words(seconds, output, &[], &[])
}

/// The arguments of [`mux_arguments`] for [`SERIES_SECONDS`], with [`CHAPTERS_FILE`] as a third
/// input, an `ffmpeg` metadata file, whose chapters the output takes.
#[must_use]
pub fn series_mux_arguments(output: &Path) -> Vec<OsString> {
    mux_words(
        SERIES_SECONDS,
        output,
        &["-f", "ffmetadata", "-i", CHAPTERS_FILE],
        &["-map_chapters", "2"],
    )
}

/// The words of [`mux_arguments`], with `more_inputs` after its two inputs and `more_maps` after
/// its three maps.
fn mux_words(
    seconds: u32,
    output: &Path,
    more_inputs: &[&str],
    more_maps: &[&str],
) -> Vec<OsString> {
    [
        words(&FIRST_FLAGS),
        vec!["-i".into(), master_file(seconds).into()],
        words(&["-i", SUBTITLES_FILE]),
        words(more_inputs),
        words(&["-attach", NOTO_SANS_JP_FILE]),
        words(&["-map", "0:v", "-map", "0:a", "-map", "1:s"]),
        words(more_maps),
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

fn made_file(folder: &Path) -> PathBuf {
    folder.join(STATE_FOLDER).join(MADE_FILE)
}

/// The paths, relative to `folder`, that earlier runs recorded with [`record_made`]; none when
/// the demo library holds no record.
///
/// # Errors
///
/// Returns the error of reading the record when it exists and cannot be read.
pub fn made(folder: &Path) -> io::Result<HashSet<PathBuf>> {
    let record = match fs::read(made_file(folder)) {
        Ok(record) => record,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashSet::new()),
        Err(error) => return Err(error),
    };
    Ok(record
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| PathBuf::from(OsStr::from_bytes(line)))
        .collect())
}

/// Records `path`, relative to `folder`, as a demo file the build made, and syncs the record to
/// disk before it returns, so the record outlives a crash that follows.
///
/// # Errors
///
/// Returns the error of creating [`STATE_FOLDER`] or of writing the record.
pub fn record_made(folder: &Path, path: &Path) -> io::Result<()> {
    fs::create_dir_all(folder.join(STATE_FOLDER))?;
    let mut line = path.as_os_str().as_bytes().to_vec();
    line.push(b'\n');
    let mut record = OpenOptions::new()
        .create(true)
        .append(true)
        .open(made_file(folder))?;
    record.write_all(&line)?;
    record.sync_data()
}

/// The first file below `folder` that is not in `made`, as a path relative to `folder`; none when
/// `folder` does not exist or holds no such file. A folder is no file, but a symbolic link is, and
/// the walk never follows one. It skips the [`STATE_FOLDER`] at the top and takes each folder's
/// entries in name order.
///
/// # Errors
///
/// Returns the error of reading a folder or an entry of the walk, except that `folder` itself
/// missing is no error.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
pub fn foreign_file(folder: &Path, made: &HashSet<PathBuf>) -> io::Result<Option<PathBuf>> {
    foreign_file_below(folder, Path::new(""), made)
}

fn foreign_file_below(
    folder: &Path,
    relative: &Path,
    made: &HashSet<PathBuf>,
) -> io::Result<Option<PathBuf>> {
    let mut names = match fs::read_dir(folder.join(relative)) {
        Ok(entries) => entries
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<Vec<_>>>()?,
        Err(error)
            if relative.as_os_str().is_empty() && error.kind() == io::ErrorKind::NotFound =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    names.sort();
    for name in names {
        let path = relative.join(name);
        if path == Path::new(STATE_FOLDER) {
            continue;
        }
        if fs::symlink_metadata(folder.join(&path))?.is_dir() {
            if let Some(foreign) = foreign_file_below(folder, &path, made)? {
                return Ok(Some(foreign));
            }
        } else if !made.contains(&path) {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library;
    use std::os::unix::fs::symlink;
    use tempfile::TempDir;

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

    fn chapter(title: &'static str, start: u32, end: u32) -> Chapter {
        Chapter { title, start, end }
    }

    #[test]
    fn series_lists_the_three_gantz_episodes_with_their_breaks() {
        assert_eq!(
            DEMO_SERIES.map(|episode| (episode.path, episode.part_b)),
            [
                ("Gantz/Gantz - S01E01.mkv", 674),
                ("Gantz/Gantz - S01E02.mkv", 640),
                ("Gantz/Gantz - S01E03.mkv", 717),
            ]
        );
    }

    #[test]
    fn series_chapters_of_each_episode_break_at_its_part_b_and_end_at_the_length() {
        for (episode, part_b) in DEMO_SERIES.iter().zip([674, 640, 717]) {
            assert_eq!(
                episode.chapters(),
                [
                    chapter("Opening", 0, 90),
                    chapter("Part A", 90, part_b),
                    chapter("Part B", part_b, 1265),
                    chapter("Ending", 1265, 1355),
                    chapter("Preview", 1355, 1372),
                ],
                "{}",
                episode.path
            );
        }
    }

    #[test]
    fn series_subtitles_hold_one_cue_for_each_chapter_of_gantz_s01e01() {
        let script = series_subtitles(&DEMO_SERIES[0]);

        assert_eq!(
            script
                .lines()
                .filter(|line| line.starts_with("Dialogue: "))
                .collect::<Vec<_>>(),
            [
                "Dialogue: 0,0:00:00.00,0:01:30.00,Default,,0,0,0,,Gantz - S01E01 · Opening",
                "Dialogue: 0,0:01:30.00,0:11:14.00,Default,,0,0,0,,Gantz - S01E01 · Part A",
                "Dialogue: 0,0:11:14.00,0:21:05.00,Default,,0,0,0,,Gantz - S01E01 · Part B",
                "Dialogue: 0,0:21:05.00,0:22:35.00,Default,,0,0,0,,Gantz - S01E01 · Ending",
                "Dialogue: 0,0:22:35.00,0:22:52.00,Default,,0,0,0,,Gantz - S01E01 · Preview",
            ]
        );
    }

    #[test]
    fn series_subtitles_name_the_episode_and_show_in_noto_sans_jp_on_a_1280_by_720_script() {
        let script = series_subtitles(&DEMO_SERIES[2]);

        assert!(script.contains("\nPlayResX: 1280\n"), "{script}");
        assert!(script.contains("\nPlayResY: 720\n"), "{script}");
        assert!(
            script.contains("\nStyle: Default,Noto Sans JP,48,"),
            "{script}"
        );
        assert!(script.contains(",,Gantz - S01E03 · Part B\n"), "{script}");
    }

    #[test]
    fn chapters_metadata_lists_each_chapter() {
        let expected = [
            ";FFMETADATA1",
            "[CHAPTER]",
            "TIMEBASE=1/1",
            "START=0",
            "END=90",
            "title=Opening",
            "[CHAPTER]",
            "TIMEBASE=1/1",
            "START=90",
            "END=674",
            "title=Part A",
            "[CHAPTER]",
            "TIMEBASE=1/1",
            "START=674",
            "END=1265",
            "title=Part B",
            "[CHAPTER]",
            "TIMEBASE=1/1",
            "START=1265",
            "END=1355",
            "title=Ending",
            "[CHAPTER]",
            "TIMEBASE=1/1",
            "START=1355",
            "END=1372",
            "title=Preview",
        ];

        assert_eq!(
            chapters_metadata(&DEMO_SERIES[0]),
            format!("{}\n", expected.join("\n"))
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

    #[test]
    fn series_mux_arguments_map_the_chapters_of_the_third_input() {
        let expected = [
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-i",
            "master-1372.mkv",
            "-i",
            "subtitles.ass",
            "-f",
            "ffmetadata",
            "-i",
            "chapters.txt",
            "-attach",
            "NotoSansJP-Regular.otf",
            "-map",
            "0:v",
            "-map",
            "0:a",
            "-map",
            "1:s",
            "-map_chapters",
            "2",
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
            "/library/Gantz/Gantz - S01E01.mkv",
        ];

        assert_eq!(
            series_mux_arguments(Path::new("/library/Gantz/Gantz - S01E01.mkv")),
            expected.map(OsString::from)
        );
    }

    fn touch(file: &Path) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }

    fn paths(list: &[&str]) -> HashSet<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn made_is_empty_for_a_folder_without_a_record_and_for_a_missing_folder() {
        let folder = TempDir::new().unwrap();

        assert_eq!(made(folder.path()).unwrap(), HashSet::new());
        assert_eq!(
            made(&folder.path().join("missing")).unwrap(),
            HashSet::new()
        );
    }

    #[test]
    fn made_lists_every_path_that_record_made_appended() {
        let folder = TempDir::new().unwrap();
        for path in ["Akira (1988).mkv", "Cowboy Bebop/葬送 - S01E01.mkv"] {
            record_made(folder.path(), Path::new(path)).unwrap();
        }

        assert_eq!(
            made(folder.path()).unwrap(),
            paths(&["Akira (1988).mkv", "Cowboy Bebop/葬送 - S01E01.mkv"])
        );
    }

    #[test]
    fn made_fails_when_the_record_exists_and_cannot_be_read() {
        let folder = TempDir::new().unwrap();
        fs::create_dir_all(made_file(folder.path())).unwrap();

        assert!(made(folder.path()).is_err());
    }

    #[test]
    fn record_made_appends_one_line_per_path_to_the_record_in_the_state_folder() {
        let folder = TempDir::new().unwrap();

        record_made(folder.path(), Path::new("a.mkv")).unwrap();
        record_made(folder.path(), Path::new("Show/b.mkv")).unwrap();

        assert_eq!(
            fs::read_to_string(folder.path().join(".shuriken-demo/made.txt")).unwrap(),
            "a.mkv\nShow/b.mkv\n"
        );
    }

    #[test]
    fn record_made_creates_the_folder_and_its_parents() {
        let folder = TempDir::new().unwrap();
        let library = folder.path().join(".cache/shuriken-demo");

        record_made(&library, Path::new("a.mkv")).unwrap();

        assert_eq!(made(&library).unwrap(), paths(&["a.mkv"]));
    }

    #[test]
    fn foreign_file_is_none_for_a_missing_folder() {
        let folder = TempDir::new().unwrap();

        assert_eq!(
            foreign_file(&folder.path().join("missing"), &HashSet::new()).unwrap(),
            None
        );
    }

    #[test]
    fn foreign_file_is_none_for_a_folder_that_holds_only_folders() {
        let folder = TempDir::new().unwrap();
        fs::create_dir_all(folder.path().join("Show/Season 1")).unwrap();

        assert_eq!(foreign_file(folder.path(), &HashSet::new()).unwrap(), None);
    }

    #[test]
    fn foreign_file_is_none_when_every_file_is_made() {
        let folder = TempDir::new().unwrap();
        touch(&folder.path().join("a.mkv"));
        touch(&folder.path().join("Show/b.mkv"));

        let foreign = foreign_file(folder.path(), &paths(&["a.mkv", "Show/b.mkv"])).unwrap();

        assert_eq!(foreign, None);
    }

    #[test]
    fn foreign_file_names_a_stranger_beside_made_files_relative_to_the_folder() {
        let folder = TempDir::new().unwrap();
        touch(&folder.path().join("a.mkv"));
        touch(&folder.path().join("Show/Season 1/b.mkv"));
        touch(&folder.path().join("Show/Season 1/notes.txt"));

        let foreign = foreign_file(folder.path(), &paths(&["a.mkv", "Show/Season 1/b.mkv"]));

        assert_eq!(
            foreign.unwrap(),
            Some(PathBuf::from("Show/Season 1/notes.txt"))
        );
    }

    #[test]
    fn foreign_file_takes_the_entries_of_each_folder_in_name_order() {
        let folder = TempDir::new().unwrap();
        touch(&folder.path().join("b.mkv"));
        touch(&folder.path().join("a/z.mkv"));
        touch(&folder.path().join("a/y.mkv"));

        let foreign = foreign_file(folder.path(), &HashSet::new()).unwrap();

        assert_eq!(foreign, Some(PathBuf::from("a/y.mkv")));
    }

    #[test]
    fn foreign_file_skips_the_state_folder_at_the_top_only() {
        let folder = TempDir::new().unwrap();
        record_made(folder.path(), Path::new("a.mkv")).unwrap();
        touch(&folder.path().join("a.mkv"));
        touch(&folder.path().join(".shuriken-demo/partial/master-180.mkv"));
        assert_eq!(
            foreign_file(folder.path(), &made(folder.path()).unwrap()).unwrap(),
            None
        );

        touch(&folder.path().join("Show/.shuriken-demo/made.txt"));

        assert_eq!(
            foreign_file(folder.path(), &made(folder.path()).unwrap()).unwrap(),
            Some(PathBuf::from("Show/.shuriken-demo/made.txt"))
        );
    }

    #[test]
    fn foreign_file_counts_a_symbolic_link_as_a_file_and_never_follows_it() {
        let folder = TempDir::new().unwrap();
        let elsewhere = TempDir::new().unwrap();
        touch(&elsewhere.path().join("stranger.mkv"));
        let library = folder.path().join("library");
        fs::create_dir(&library).unwrap();
        symlink(elsewhere.path(), library.join("link")).unwrap();

        assert_eq!(
            foreign_file(&library, &HashSet::new()).unwrap(),
            Some(PathBuf::from("link"))
        );
        assert_eq!(foreign_file(&library, &paths(&["link"])).unwrap(), None);
    }

    #[test]
    fn foreign_file_fails_when_the_folder_is_a_file() {
        let folder = TempDir::new().unwrap();
        touch(&folder.path().join("a.mkv"));

        assert!(foreign_file(&folder.path().join("a.mkv"), &HashSet::new()).is_err());
    }
}
