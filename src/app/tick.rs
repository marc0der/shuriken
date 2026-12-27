//! The passing of time in the application state: the OSD and the pill hiding, the timed
//! saves, the skip hints that the position moves and the end of a replay at its mark.

use std::time::Duration;

use super::pill::PILL_TIME;
use super::{App, Command, IDLE_HIDE, OSD_TIMEOUT};

impl App {
    /// Takes the time since the process started and hides the paused OSD once it has shown for
    /// `IDLE_HIDE` without input, the playing OSD once it has shown for `OSD_TIMEOUT`
    /// without input, returning the subtitles to their usual place, and the pill once it has
    /// shown for `PILL_TIME`. The progress saves that
    /// `SAVE_INTERVAL` and the watched point call for come before that move, and the playback's
    /// `Command::SegmentsFound`, the one time its segments are worked out, comes between them.
    /// A seek under way counts as landed 2 s after its press, whatever position mpv reports.
    /// A pressed skip hint shows again once the position lies outside its hint window. The
    /// subtitles also move above a skip hint that shows and back when it goes. The
    /// `Command::Hint` lines of a hint that shows or goes come next, then the
    /// `Command::HintEdge` of a hint whose edge moved a physical pixel, then the switch of track
    /// and the `replay` line of a replay that reached its mark, and the `Command::PillGone` of a
    /// pill that hid comes last.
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
                .pill
                .take_if(|pill| now.saturating_sub(pill.shown_at) >= PILL_TIME)
                .is_some();
            playback.seeks.expire(now);
        }
        self.release_pressed_hint();
        let mut commands: Vec<Command> = self.timed_save().into_iter().collect();
        commands.extend(self.work_out_segments());
        commands.extend(self.subtitle_move(osd_was_visible));
        let hint_lines = self.hint_moves();
        let hint_moved = !hint_lines.is_empty();
        commands.extend(hint_lines);
        commands.extend(self.edge_move(hint_moved));
        commands.extend(self.replay_tick());
        if pill_gone {
            commands.push(Command::PillGone);
        }
        commands
    }
}
