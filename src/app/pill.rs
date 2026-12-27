//! The volume in the application state, and the pill at the overlay frame's top that a volume
//! press or a seek shows.

use std::time::Duration;

use super::{App, Command};
use crate::volume;

/// How long the pill shows after the last press that showed it.
pub(super) const PILL_TIME: Duration = Duration::from_millis(1500);

/// What the pill shows: the volume after a volume press, or the step after a seek.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PillKind {
    Volume,
    Step,
}

/// The pill that shows, and when the press that showed it came.
#[derive(Debug)]
pub(super) struct Pill {
    pub(super) kind: PillKind,
    pub(super) shown_at: Duration,
}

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
            .and_then(|playback| playback.pill.as_ref())
            .filter(|pill| pill.kind == PillKind::Volume)
            .map(|_| format!("{} %", self.volume))
    }

    /// Shows the pill of `kind` from now, in place of any pill that shows.
    pub(super) fn show_pill(&mut self, kind: PillKind) {
        if let Some(playback) = &mut self.playback {
            playback.pill = Some(Pill {
                kind,
                shown_at: self.now,
            });
        }
    }

    /// Shows the volume pill and sets the volume to `level`, telling the player only when it
    /// changed.
    pub(super) fn change_volume(&mut self, level: u32) -> Vec<Command> {
        self.show_pill(PillKind::Volume);
        if level == self.volume {
            return Vec::new();
        }
        self.volume = level;
        vec![Command::Volume(level)]
    }
}
