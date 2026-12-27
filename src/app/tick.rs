//! The passing of time in the application state: the OSD and the volume pill hiding, the timed
//! saves and the skip hints that the position moves.

use std::time::Duration;

use super::pill::VOLUME_PILL_TIME;
use super::{App, Command, IDLE_HIDE, OSD_TIMEOUT};

impl App {
    /// Takes the time since the process started and hides the paused OSD once it has shown for
    /// `IDLE_HIDE` without input, the playing OSD once it has shown for `OSD_TIMEOUT`
    /// without input, returning the subtitles to their usual place, and the volume pill once it
    /// has shown for `VOLUME_PILL_TIME`. The progress saves that
    /// `SAVE_INTERVAL` and the watched point call for come before that move, and the playback's
    /// `Command::SegmentsFound`, the one time its segments are worked out, comes between them.
    /// A pressed skip hint shows again once the position lies outside its hint window. The
    /// subtitles also move above a skip hint that shows and back when it goes. The
    /// `Command::Hint` lines of a hint that shows or goes come next, then the
    /// `Command::HintEdge` of a hint whose edge moved a physical pixel, and the
    /// `Command::PillGone` of a volume pill that hid comes last.
    #[must_use]
    pub fn tick(&mut self, now: Duration) -> Vec<Command> {
        self.now = now;
        let osd_was_visible = self.osd_visible();
        let mut pill_gone = false;
        if let Some(playback) = self.playback.as_mut() {
            let without_input = now.saturating_sub(playback.last_input);
            if playback.paused && without_input >= IDLE_HIDE {
                playback.idle_hidden = true;
            }
            if !playback.paused && without_input >= OSD_TIMEOUT {
                playback.playing_osd = false;
            }
            pill_gone = playback
                .volume_shown_at
                .take_if(|shown_at| now.saturating_sub(*shown_at) >= VOLUME_PILL_TIME)
                .is_some();
        }
        self.release_pressed_hint();
        let mut commands: Vec<Command> = self.timed_save().into_iter().collect();
        commands.extend(self.work_out_segments());
        commands.extend(self.subtitle_move(osd_was_visible));
        let hint_lines = self.hint_moves();
        let hint_moved = !hint_lines.is_empty();
        commands.extend(hint_lines);
        commands.extend(self.edge_move(hint_moved));
        if pill_gone {
            commands.push(Command::PillGone);
        }
        commands
    }
}
