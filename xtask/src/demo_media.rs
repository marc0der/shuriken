//! The media of the demo library: the lengths of its files, the fonts they attach and the
//! subtitles each one carries (`specs/016-demo-library.md`, FR-5 and FR-6).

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
}
