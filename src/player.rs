//! The mpv player: its options, commands, observed properties and events.

use std::ffi::{CStr, c_int};
use std::path::Path;

use libmpv2::Mpv;

const DEFAULT_HWDEC: &str = "auto-safe";

/// Why the player could not be created.
#[derive(Debug, thiserror::Error)]
pub enum PlayerError {
    #[error("mpv log path is not valid UTF-8: {0}")]
    LogPath(String),
    #[error("mpv could not start: {0}")]
    Create(String),
}

/// The process's single mpv instance (`rules/platform.md`, RULE-007).
pub struct Player {
    mpv: &'static Mpv,
    hwdec: String,
}

impl Player {
    /// Creates mpv with `vo=libmpv`, `keep-open=yes` and the `hwdec` from `SHURIKEN_HWDEC`.
    ///
    /// # Errors
    ///
    /// Returns `PlayerError::LogPath` for a log path that is not UTF-8, and
    /// `PlayerError::Create` when mpv rejects an option or fails to initialise.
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

    #[test]
    fn player_reports_the_hwdec_it_was_created_with() {
        let player = Player::create(None, "vaapi-copy".to_owned()).unwrap();
        assert_eq!(player.hwdec(), "vaapi-copy");
    }
}
