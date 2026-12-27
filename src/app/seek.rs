//! The seeks of playback, and the pill that shows their step.

use super::pill::PillKind;
use super::{App, Command};

impl App {
    /// Seeks by `seconds` and shows the step pill, and shows the playing OSD while the video
    /// plays.
    pub(super) fn seek(&mut self, seconds: i32) -> Vec<Command> {
        if let Some(playback) = self.playback.as_mut().filter(|playback| !playback.paused) {
            playback.playing_osd = true;
        }
        self.show_pill(PillKind::Step(seconds));
        vec![Command::Seek(seconds)]
    }
}
