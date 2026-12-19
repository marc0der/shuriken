//! What every `ffmpeg` run of the harness shares: the clip Layer B plays and the files of the demo
//! library start with the same flags and carry the same kind of subtitles
//! (`specs/006-playback-overlays.md`, `specs/016-demo-library.md`).

use std::ffi::OsString;

/// The flags every `ffmpeg` run starts with: no keyboard, no banner, errors only, and overwrite.
pub const FIRST_FLAGS: [&str; 5] = ["-nostdin", "-hide_banner", "-loglevel", "error", "-y"];

const SECONDS_IN_MINUTE: u32 = 60;
const SECONDS_IN_HOUR: u32 = 3600;

/// Each of `list` as an argument of a command.
#[must_use]
pub fn words(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

/// An ASS script of `play_width` by `play_height` that shows `text` in `font` at `font_size`,
/// bottom centre (`Alignment` 2), from the start to `seconds`.
#[must_use]
pub fn subtitles_script(
    play_width: u32,
    play_height: u32,
    font: &str,
    font_size: u32,
    seconds: u32,
    text: &str,
) -> String {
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
PlayResX: {play_width}
PlayResY: {play_height}

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,{font},{font_size},&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,20,20,20,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:00.00,{end},Default,,0,0,0,,{text}
"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_turn_each_str_into_one_argument_in_order() {
        assert_eq!(
            words(&["-i", "in put.mkv"]),
            [OsString::from("-i"), OsString::from("in put.mkv")]
        );
    }

    #[test]
    fn subtitles_script_lays_out_the_size_font_cue_end_and_text_given() {
        let expected = "\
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

        assert_eq!(
            subtitles_script(640, 360, "Inter", 24, 90, "The Journey's End"),
            expected
        );
    }

    #[test]
    fn subtitles_script_ends_its_cue_in_hours_minutes_and_seconds() {
        for (seconds, end) in [
            (59, "0:00:59.00"),
            (180, "0:03:00.00"),
            (3661, "1:01:01.00"),
        ] {
            let cue = format!("\nDialogue: 0,0:00:00.00,{end},Default,,0,0,0,,Text\n");

            assert!(
                subtitles_script(1, 1, "Font", 1, seconds, "Text").ends_with(&cue),
                "{seconds}"
            );
        }
    }
}
