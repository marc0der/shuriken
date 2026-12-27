//! The seeks of playback, and the pill that shows their step.

use super::pill::PillKind;
use super::{App, Command};

impl App {
    /// Seeks by `seconds` and shows the step pill, and leaves the OSD as it is.
    pub(super) fn seek(&mut self, seconds: i32) -> Vec<Command> {
        self.show_pill(PillKind::Step(seconds));
        vec![Command::Seek(seconds)]
    }
}
