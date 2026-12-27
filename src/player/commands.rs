//! The mpv commands that carry out each application command.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::app::{Command, USUAL_SUBTITLE_POSITION};

pub(super) fn mpv_commands(command: &Command) -> Vec<Vec<OsString>> {
    let args = |parts: &[&OsStr]| parts.iter().map(|part| part.to_os_string()).collect();
    let pause = |paused: bool| {
        args(&[
            "set".as_ref(),
            "pause".as_ref(),
            if paused { "yes" } else { "no" }.as_ref(),
        ])
    };
    let sub_pos = |position: u32| {
        args(&[
            "set".as_ref(),
            "sub-pos".as_ref(),
            position.to_string().as_ref(),
        ])
    };
    let loadfile = |path: &Path, start: Option<u32>| {
        let mut loadfile: Vec<OsString> =
            args(&["loadfile".as_ref(), path.as_os_str(), "replace".as_ref()]);
        if let Some(seconds) = start {
            // The unused index -1 comes before the options, which mpv resets when the file ends.
            loadfile.push("-1".into());
            loadfile.push(format!("start={seconds}").into());
        }
        loadfile
    };
    match command {
        Command::Play(path, start) => vec![
            sub_pos(USUAL_SUBTITLE_POSITION),
            pause(false),
            loadfile(path, *start),
        ],
        Command::Pause(paused) => vec![pause(*paused)],
        Command::Seek(seconds) => vec![args(&[
            "seek".as_ref(),
            seconds.to_string().as_ref(),
            "relative".as_ref(),
        ])],
        Command::SeekTo(position) => vec![args(&[
            "seek".as_ref(),
            format!("{:.3}", position.as_secs_f64()).as_ref(),
            "absolute".as_ref(),
        ])],
        Command::Stop => vec![args(&["stop".as_ref()])],
        Command::SubtitlePosition(position) => vec![sub_pos(*position)],
        Command::Subtitles(track) => vec![args(&[
            "set".as_ref(),
            "sid".as_ref(),
            track
                .map_or_else(|| "no".to_owned(), |id| id.to_string())
                .as_ref(),
        ])],
        Command::Volume(level) => vec![args(&[
            "set".as_ref(),
            "volume".as_ref(),
            level.to_string().as_ref(),
        ])],
        Command::Snapshot
        | Command::SaveProgress
        | Command::ProgressStopped(_)
        | Command::ProgressMarked(_)
        | Command::SegmentsFound(_)
        | Command::Hint(_)
        | Command::HintEdge
        | Command::Report(_)
        | Command::PillGone
        | Command::Quit => Vec::new(),
    }
}
