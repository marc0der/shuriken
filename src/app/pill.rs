//! The volume in the application state, and the pill that shows it after a volume press.

use std::time::Duration;

use super::{App, Command};
use crate::volume;

/// How long the volume pill shows after the last volume press.
pub(super) const VOLUME_PILL_TIME: Duration = Duration::from_millis(1500);

impl App {
    /// Takes the player's volume, as kept from the last run, capped at `volume::MAX_LEVEL`.
    pub fn set_volume(&mut self, level: u32) {
        self.volume = level.min(volume::MAX_LEVEL);
    }

    /// The player's volume, in percent.
    #[must_use]
    pub fn volume(&self) -> u32 {
        self.volume
    }

    /// The volume pill's text, such as `70 %`, while it shows after a volume press.
    #[must_use]
    pub fn volume_pill(&self) -> Option<String> {
        self.playback
            .as_ref()
            .and_then(|playback| playback.volume_shown_at)
            .map(|_| format!("{} %", self.volume))
    }

    /// Shows the volume pill and sets the volume to `level`, telling the player only when it
    /// changed.
    pub(super) fn change_volume(&mut self, level: u32) -> Vec<Command> {
        if let Some(playback) = &mut self.playback {
            playback.volume_shown_at = Some(self.now);
        }
        if level == self.volume {
            return Vec::new();
        }
        self.volume = level;
        vec![Command::Volume(level)]
    }
}
