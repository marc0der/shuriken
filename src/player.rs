//! The mpv player: its options, commands, observed properties and events.

use std::ffi::{CStr, CString, OsStr, OsString, c_char, c_int};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use libmpv2::events::PropertyData;
use libmpv2::{Format, Mpv};

use crate::app::Command;
use crate::diag::PlaybackStats;

const DEFAULT_HWDEC: &str = "auto-safe";

/// The observed mpv properties; each one's index is its observation id.
const PROPERTIES: [(&str, Format); 11] = [
    ("video-format", Format::String),
    ("video-params/w", Format::Int64),
    ("video-params/h", Format::Int64),
    ("video-params/pixelformat", Format::String),
    ("hwdec-current", Format::String),
    ("container-fps", Format::Double),
    ("eof-reached", Format::Flag),
    ("frame-drop-count", Format::Int64),
    ("decoder-frame-drop-count", Format::Int64),
    ("mistimed-frame-count", Format::Int64),
    ("vo-delayed-frame-count", Format::Int64),
];

/// Why mpv could not be created or could not take a command.
#[derive(Debug, thiserror::Error)]
pub enum PlayerError {
    #[error("mpv log path is not valid UTF-8: {0}")]
    LogPath(String),
    #[error("mpv could not start: {0}")]
    Create(String),
    #[error("mpv rejected `{command}`: {reason}")]
    Command { command: String, reason: String },
}

/// What happened in mpv that the rest of the app must act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerEvent {
    /// The file played to its end.
    Ended,
    /// The file failed to load or play, with mpv's reason.
    Failed(String),
    /// mpv rejected a command, with its reason; playback continues.
    CommandFailed(String),
    /// The file shows its first frame.
    Started,
}

/// The process's single mpv instance (`rules/platform.md`, RULE-007).
pub struct Player {
    mpv: &'static Mpv,
    hwdec: String,
}

impl Player {
    /// Creates mpv with `vo=libmpv`, `keep-open=yes` and the `hwdec` from `SHURIKEN_HWDEC`,
    /// observing the playback properties.
    ///
    /// # Errors
    ///
    /// Returns `PlayerError::LogPath` for a log path that is not UTF-8, and
    /// `PlayerError::Create` when mpv rejects an option, fails to initialise or cannot
    /// observe a property.
    pub fn new(log_file: Option<&Path>) -> Result<Self, PlayerError> {
        let hwdec = hwdec_option(std::env::var("SHURIKEN_HWDEC").ok().as_deref());
        Self::create(log_file, hwdec)
    }

    fn create(log_file: Option<&Path>, hwdec: String) -> Result<Self, PlayerError> {
        let log_file = log_file
            .map(|path| {
                path.to_str()
                    .ok_or_else(|| PlayerError::LogPath(path.display().to_string()))
            })
            .transpose()?;
        let mpv = Mpv::with_initializer(|init| {
            init.set_option("vo", "libmpv")?;
            init.set_option("keep-open", "yes")?;
            init.set_option("hwdec", hwdec.as_str())?;
            if let Some(log_file) = log_file {
                init.set_option("log-file", log_file)?;
            }
            Ok(())
        })
        .map_err(|error| PlayerError::Create(describe(&error)))?;
        for (id, (name, format)) in (0u64..).zip(PROPERTIES) {
            mpv.observe_property(name, format, id)
                .map_err(|error| PlayerError::Create(describe(&error)))?;
        }
        // rules/rust.md, RULE-104: mpv lives for the whole process, and the render context borrows it.
        let mpv: &'static Mpv = Box::leak(Box::new(mpv));
        Ok(Self { mpv, hwdec })
    }

    /// The `hwdec` value mpv was configured with.
    #[must_use]
    pub fn hwdec(&self) -> &str {
        &self.hwdec
    }

    /// The raw handle, for creating the render context in `video`.
    #[must_use]
    pub fn mpv_handle(&self) -> *mut libmpv2_sys::mpv_handle {
        self.mpv.ctx.as_ptr()
    }

    /// Queues the mpv commands for `command` without waiting for mpv (`rules/platform.md`, RULE-001).
    ///
    /// # Errors
    ///
    /// Returns `PlayerError::Command` when an argument holds a NUL byte or mpv cannot
    /// parse or queue a command. The commands after it are not sent.
    pub fn apply(&self, command: &Command) -> Result<(), PlayerError> {
        mpv_commands(command)
            .iter()
            .try_for_each(|args| self.send_async(args))
    }

    fn send_async(&self, args: &[OsString]) -> Result<(), PlayerError> {
        let rejected = |reason: String| PlayerError::Command {
            command: args
                .iter()
                .map(|arg| arg.to_string_lossy())
                .collect::<Vec<_>>()
                .join(" "),
            reason,
        };
        let args = args
            .iter()
            .map(|arg| CString::new(arg.as_bytes()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| rejected("an argument contains a NUL byte".to_owned()))?;
        let mut pointers: Vec<*const c_char> = args.iter().map(|arg| arg.as_ptr()).collect();
        pointers.push(std::ptr::null());
        // SAFETY: the handle lives for the whole process, and `pointers` is a NULL-terminated
        // array of C strings owned by `args`, which mpv parses and copies before it returns.
        let result =
            unsafe { libmpv2_sys::mpv_command_async(self.mpv_handle(), 0, pointers.as_mut_ptr()) };
        if result < 0 {
            return Err(rejected(mpv_error_text(result)));
        }
        Ok(())
    }
}

fn mpv_commands(command: &Command) -> Vec<Vec<OsString>> {
    let args = |parts: &[&OsStr]| parts.iter().map(|part| part.to_os_string()).collect();
    let pause = |paused: bool| {
        args(&[
            "set".as_ref(),
            "pause".as_ref(),
            if paused { "yes" } else { "no" }.as_ref(),
        ])
    };
    match command {
        Command::Play(path) => vec![
            pause(false),
            args(&["loadfile".as_ref(), path.as_os_str(), "replace".as_ref()]),
        ],
        Command::Pause(paused) => vec![pause(*paused)],
        Command::Seek(seconds) => vec![args(&[
            "seek".as_ref(),
            seconds.to_string().as_ref(),
            "relative".as_ref(),
        ])],
        Command::Stop => vec![args(&["stop".as_ref()])],
        Command::Snapshot | Command::Quit => Vec::new(),
    }
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Player::poll will pass each property change to it"
    )
)]
fn apply_property(
    stats: &mut PlaybackStats,
    name: &str,
    data: PropertyData<'_>,
) -> Option<PlayerEvent> {
    match name {
        "video-format" => stats.codec = text(data),
        "video-params/w" => stats.width = integer(data),
        "video-params/h" => stats.height = integer(data),
        "video-params/pixelformat" => stats.pixfmt = text(data),
        "hwdec-current" => stats.hwdec = text(data),
        "container-fps" => stats.fps = float(data),
        "eof-reached" => {
            return matches!(data, PropertyData::Flag(true)).then_some(PlayerEvent::Ended);
        }
        "frame-drop-count" => stats.dropped_vo = integer(data),
        "decoder-frame-drop-count" => stats.dropped_decoder = integer(data),
        "mistimed-frame-count" => stats.mistimed = integer(data),
        "vo-delayed-frame-count" => stats.delayed = integer(data),
        _ => {}
    }
    None
}

fn text(data: PropertyData<'_>) -> Option<String> {
    match data {
        PropertyData::Str(value) | PropertyData::OsdStr(value) => Some(value.to_owned()),
        _ => None,
    }
}

fn integer(data: PropertyData<'_>) -> Option<i64> {
    match data {
        PropertyData::Int64(value) => Some(value),
        _ => None,
    }
}

fn float(data: PropertyData<'_>) -> Option<f64> {
    match data {
        PropertyData::Double(value) => Some(value),
        _ => None,
    }
}

fn hwdec_option(shuriken_hwdec: Option<&str>) -> String {
    shuriken_hwdec
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_HWDEC)
        .to_owned()
}

fn describe(error: &libmpv2::Error) -> String {
    match error {
        libmpv2::Error::Raw(code) => mpv_error_text(*code),
        other => other.to_string(),
    }
}

fn mpv_error_text(code: c_int) -> String {
    // SAFETY: mpv_error_string returns a pointer to a static NUL-terminated string for any code.
    let text = unsafe { CStr::from_ptr(libmpv2_sys::mpv_error_string(code)) };
    text.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hwdec_option_defaults_to_auto_safe() {
        assert_eq!(hwdec_option(None), "auto-safe");
    }

    #[test]
    fn hwdec_option_takes_the_shuriken_hwdec_value() {
        assert_eq!(hwdec_option(Some("vaapi-copy")), "vaapi-copy");
    }

    #[test]
    fn empty_shuriken_hwdec_counts_as_unset() {
        assert_eq!(hwdec_option(Some("")), "auto-safe");
    }

    #[test]
    fn mpv_error_text_names_the_error() {
        assert_eq!(
            mpv_error_text(libmpv2_sys::mpv_error_MPV_ERROR_COMMAND),
            "error running command"
        );
    }

    #[test]
    fn new_writes_the_mpv_log() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("mpv.log");
        Player::new(Some(&log)).unwrap();
        assert!(log.exists());
    }

    #[test]
    fn non_utf8_log_path_is_rejected() {
        use std::os::unix::ffi::OsStrExt;
        let log = Path::new(std::ffi::OsStr::from_bytes(b"/tmp/\xff.log"));
        assert!(matches!(
            Player::new(Some(log)),
            Err(PlayerError::LogPath(_))
        ));
    }

    fn strings(lists: Vec<Vec<OsString>>) -> Vec<Vec<String>> {
        lists
            .into_iter()
            .map(|list| {
                list.into_iter()
                    .map(|arg| arg.into_string().unwrap())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn play_sends_unpause_then_loadfile() {
        let commands = mpv_commands(&Command::Play("/media/a b.mkv".into()));
        assert_eq!(
            strings(commands),
            vec![
                vec!["set", "pause", "no"],
                vec!["loadfile", "/media/a b.mkv", "replace"],
            ]
        );
    }

    #[test]
    fn play_keeps_a_non_utf8_path_unchanged() {
        let path = OsStr::from_bytes(b"/media/\xff.mkv");
        let commands = mpv_commands(&Command::Play(path.into()));
        assert_eq!(commands[1][1], path);
    }

    #[test]
    fn pause_true_sets_pause_yes() {
        assert_eq!(
            strings(mpv_commands(&Command::Pause(true))),
            vec![vec!["set", "pause", "yes"]]
        );
    }

    #[test]
    fn pause_false_sets_pause_no() {
        assert_eq!(
            strings(mpv_commands(&Command::Pause(false))),
            vec![vec!["set", "pause", "no"]]
        );
    }

    #[test]
    fn seek_back_sends_a_negative_relative_seek() {
        assert_eq!(
            strings(mpv_commands(&Command::Seek(-10))),
            vec![vec!["seek", "-10", "relative"]]
        );
    }

    #[test]
    fn seek_forward_sends_a_positive_relative_seek() {
        assert_eq!(
            strings(mpv_commands(&Command::Seek(60))),
            vec![vec!["seek", "60", "relative"]]
        );
    }

    #[test]
    fn stop_sends_stop() {
        assert_eq!(strings(mpv_commands(&Command::Stop)), vec![vec!["stop"]]);
    }

    #[test]
    fn snapshot_sends_nothing_to_mpv() {
        assert!(mpv_commands(&Command::Snapshot).is_empty());
    }

    #[test]
    fn quit_sends_nothing_to_mpv() {
        assert!(mpv_commands(&Command::Quit).is_empty());
    }

    #[test]
    fn apply_queues_a_command_that_mpv_replies_to() {
        let player = Player::create(None, "no".to_owned()).unwrap();
        player.apply(&Command::Stop).unwrap();
        let reply = (0..100).find_map(|_| {
            // SAFETY: the handle lives for the whole process; the test thread is its only client.
            let event = unsafe { &*libmpv2_sys::mpv_wait_event(player.mpv_handle(), 1.0) };
            (event.event_id == libmpv2_sys::mpv_event_id_MPV_EVENT_COMMAND_REPLY)
                .then_some(event.error)
        });
        assert_eq!(reply, Some(0));
    }

    #[test]
    fn apply_rejects_a_path_with_a_nul_byte() {
        let player = Player::create(None, "no".to_owned()).unwrap();
        let error = player
            .apply(&Command::Play("/media/a\0b.mkv".into()))
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "mpv rejected `loadfile /media/a\0b.mkv replace`: an argument contains a NUL byte"
        );
    }

    #[test]
    fn send_async_reports_mpv_error_text_for_an_unknown_command() {
        let player = Player::create(None, "no".to_owned()).unwrap();
        let error = player
            .send_async(&[OsString::from("no-such-command")])
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            format!(
                "mpv rejected `no-such-command`: {}",
                mpv_error_text(libmpv2_sys::mpv_error_MPV_ERROR_INVALID_PARAMETER)
            )
        );
    }

    fn applied(name: &str, data: PropertyData<'_>) -> (PlaybackStats, Option<PlayerEvent>) {
        let mut stats = PlaybackStats::default();
        let event = apply_property(&mut stats, name, data);
        (stats, event)
    }

    #[test]
    fn apply_property_sets_codec() {
        let (stats, _) = applied("video-format", PropertyData::Str("hevc"));
        assert_eq!(stats.codec.as_deref(), Some("hevc"));
    }

    #[test]
    fn apply_property_sets_width() {
        let (stats, _) = applied("video-params/w", PropertyData::Int64(1920));
        assert_eq!(stats.width, Some(1920));
    }

    #[test]
    fn apply_property_sets_height() {
        let (stats, _) = applied("video-params/h", PropertyData::Int64(1080));
        assert_eq!(stats.height, Some(1080));
    }

    #[test]
    fn apply_property_sets_pixfmt() {
        let (stats, _) = applied("video-params/pixelformat", PropertyData::Str("vaapi"));
        assert_eq!(stats.pixfmt.as_deref(), Some("vaapi"));
    }

    #[test]
    fn apply_property_sets_hwdec() {
        let (stats, _) = applied("hwdec-current", PropertyData::Str("vaapi"));
        assert_eq!(stats.hwdec.as_deref(), Some("vaapi"));
    }

    #[test]
    fn apply_property_sets_fps() {
        let (stats, _) = applied("container-fps", PropertyData::Double(59.94));
        assert_eq!(stats.fps, Some(59.94));
    }

    #[test]
    fn apply_property_sets_dropped_vo_from_frame_drop_count() {
        let (stats, _) = applied("frame-drop-count", PropertyData::Int64(3));
        assert_eq!(stats.dropped_vo, Some(3));
    }

    #[test]
    fn apply_property_sets_dropped_decoder_from_decoder_frame_drop_count() {
        let (stats, _) = applied("decoder-frame-drop-count", PropertyData::Int64(4));
        assert_eq!(stats.dropped_decoder, Some(4));
    }

    #[test]
    fn apply_property_sets_mistimed() {
        let (stats, _) = applied("mistimed-frame-count", PropertyData::Int64(5));
        assert_eq!(stats.mistimed, Some(5));
    }

    #[test]
    fn apply_property_sets_delayed() {
        let (stats, _) = applied("vo-delayed-frame-count", PropertyData::Int64(6));
        assert_eq!(stats.delayed, Some(6));
    }

    #[test]
    fn stat_changes_give_no_event() {
        let (_, event) = applied("hwdec-current", PropertyData::Str("vaapi"));
        assert_eq!(event, None);
    }

    #[test]
    fn unavailable_property_clears_its_value() {
        let mut stats = PlaybackStats {
            hwdec: Some("vaapi".to_owned()),
            ..PlaybackStats::default()
        };
        apply_property(&mut stats, "hwdec-current", PropertyData::None);
        assert_eq!(stats.hwdec, None);
    }

    #[test]
    fn eof_reached_true_gives_ended() {
        let (stats, event) = applied("eof-reached", PropertyData::Flag(true));
        assert_eq!(event, Some(PlayerEvent::Ended));
        assert_eq!(stats, PlaybackStats::default());
    }

    #[test]
    fn eof_reached_false_gives_no_event() {
        let (_, event) = applied("eof-reached", PropertyData::Flag(false));
        assert_eq!(event, None);
    }

    #[test]
    fn every_observed_stat_property_changes_the_stats() {
        for (name, format) in PROPERTIES
            .into_iter()
            .filter(|(name, _)| *name != "eof-reached")
        {
            let data = match format {
                Format::String => PropertyData::Str("x"),
                Format::Int64 => PropertyData::Int64(1),
                Format::Double => PropertyData::Double(1.0),
                other => panic!("{name} has no test value for {other:?}"),
            };
            let (stats, _) = applied(name, data);
            assert_ne!(stats, PlaybackStats::default(), "{name} changed nothing");
        }
    }

    #[test]
    fn create_observes_every_property() {
        let player = Player::create(None, "no".to_owned()).unwrap();
        let mut observed = std::collections::BTreeSet::new();
        for _ in 0..100 {
            // SAFETY: the handle lives for the whole process; the test thread is its only client.
            let event = unsafe { &*libmpv2_sys::mpv_wait_event(player.mpv_handle(), 1.0) };
            if event.event_id == libmpv2_sys::mpv_event_id_MPV_EVENT_PROPERTY_CHANGE {
                observed.insert(event.reply_userdata);
            }
            if observed.len() == PROPERTIES.len() {
                break;
            }
        }
        assert_eq!(observed, (0..PROPERTIES.len() as u64).collect());
    }

    #[test]
    fn player_reports_the_hwdec_it_was_created_with() {
        let player = Player::create(None, "vaapi-copy".to_owned()).unwrap();
        assert_eq!(player.hwdec(), "vaapi-copy");
    }
}
