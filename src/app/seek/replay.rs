//! The replay of `specs/027-chapter-seeks.md`, FR-10 to FR-12: the English subtitles that a Left
//! turns on until playback is back where it was, and the `replay` line of each start and end
//! (FR-17).

use crate::app::{App, Command};
use crate::diag;
use crate::shows::ReportLine;
use crate::tracks::{Track, TracksPlaying};

/// The tracks a playback plays, and its replay while one is on.
#[derive(Debug)]
pub(in crate::app) struct PlayedTracks {
    /// The tracks mpv plays; during a replay, the subtitle track is the replay's.
    pub(in crate::app) playing: TracksPlaying,
    replay: Option<Replay>,
}

impl From<TracksPlaying> for PlayedTracks {
    fn from(playing: TracksPlaying) -> Self {
        Self {
            playing,
            replay: None,
        }
    }
}

/// A replay that is on.
#[derive(Debug)]
struct Replay {
    /// Where the replay ends, in seconds: where the last seek under way lands at the Left that
    /// started the replay, or else the position mpv reported just before it.
    mark: f64,
    /// The subtitle track that showed before the replay, which its end brings back.
    before: Option<Track>,
}

/// What ends a replay, the `reason` of its `off` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum ReplayEnd {
    /// Playback reached the mark.
    Mark,
    /// Right or a recap, intro or credits hint acted.
    Seek,
    /// Up or Down acted.
    Chapter,
    /// Playback of the file stopped; mpv is told nothing, as the next file chooses its tracks.
    Stop,
}

impl ReplayEnd {
    fn reason(self) -> &'static str {
        match self {
            Self::Mark => "mark",
            Self::Seek => "seek",
            Self::Chapter => "chapter",
            Self::Stop => "stop",
        }
    }
}

impl Replay {
    /// The `replay` line of a start, `action` `on`, or an end, `action` `off`, with `sub` the
    /// subtitle track that plays after it.
    fn line(
        &self,
        action: &str,
        reason: &str,
        sub: Option<&Track>,
        position: Option<f64>,
    ) -> Command {
        Command::Report(ReportLine {
            label: "replay",
            fields: vec![
                ("action", action.to_owned()),
                ("reason", reason.to_owned()),
                ("sub", diag::playing_id(sub)),
                ("mark", format!("{:.2}", self.mark)),
                ("position", diag::decimals(position, 2)),
            ],
            quoted: &[],
        })
    }
}

impl PlayedTracks {
    /// Starts a replay with its mark at `mark`, its `on` line at the reported `position`, unless
    /// one is on, full subtitles show or the file has no English full subtitles; a replay that
    /// is on keeps its mark.
    fn start_replay(&mut self, mark: f64, position: f64) -> Vec<Command> {
        if self.replay.is_some() || self.playing.shows_full_subtitles() {
            return Vec::new();
        }
        let Some(track) = self.playing.replay_track().cloned() else {
            return Vec::new();
        };
        let switch = Command::Subtitles(Some(track.id));
        let replay = Replay {
            mark,
            before: self.playing.sub.replace(track),
        };
        let line = replay.line("on", "left", self.playing.sub.as_ref(), Some(position));
        self.replay = Some(replay);
        vec![switch, line]
    }

    /// Ends the replay that is on and brings back the track that showed before it: the switch to
    /// that track, unless `end` is `ReplayEnd::Stop`, then the `off` line at `position`.
    fn end_replay(&mut self, end: ReplayEnd, position: Option<f64>) -> Vec<Command> {
        let Some(replay) = self.replay.take() else {
            return Vec::new();
        };
        self.playing.sub.clone_from(&replay.before);
        let sub = self.playing.sub.as_ref();
        let line = replay.line("off", end.reason(), sub, position);
        if end == ReplayEnd::Stop {
            vec![line]
        } else {
            vec![Command::Subtitles(sub.map(|track| track.id)), line]
        }
    }

    /// Ends the replay that is on once playback at `position` is at or past its mark.
    fn replay_tick(&mut self, position: f64) -> Vec<Command> {
        if self
            .replay
            .as_ref()
            .is_some_and(|replay| position >= replay.mark)
        {
            self.end_replay(ReplayEnd::Mark, Some(position))
        } else {
            Vec::new()
        }
    }
}

impl App {
    /// Starts a replay before a Left's seek when `specs/027-chapter-seeks.md`, FR-10 holds: the
    /// switch to its subtitle track, then its `on` line.
    ///
    /// The mark is the counted position, so a seek under way marks where it lands (FR-20).
    ///
    /// Gives nothing before mpv reports a position or the file's tracks, and keeps a replay that
    /// is on with its mark.
    pub(super) fn start_replay(&mut self) -> Vec<Command> {
        let Some(mark) = self.counted_position() else {
            return Vec::new();
        };
        self.with_position_and_tracks(|tracks, position| tracks.start_replay(mark, position))
    }

    /// Ends the replay that is on when playback reaches its mark (`specs/027-chapter-seeks.md`,
    /// FR-12), while no seek is under way (FR-20).
    ///
    /// Gives the switch back to the track that showed before it, then its `off` line; nothing
    /// while no replay is on, a seek is under way or the position is unknown.
    pub(in crate::app) fn replay_tick(&mut self) -> Vec<Command> {
        let seek_under_way = self
            .playback
            .as_ref()
            .is_some_and(|playback| playback.seeks.landing().is_some());
        if seek_under_way {
            return Vec::new();
        }
        self.with_position_and_tracks(PlayedTracks::replay_tick)
    }

    /// Runs `act` on the playback's tracks with its latest position; gives nothing until mpv has
    /// reported both the position and the tracks.
    fn with_position_and_tracks(
        &mut self,
        act: impl FnOnce(&mut PlayedTracks, f64) -> Vec<Command>,
    ) -> Vec<Command> {
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };
        match (playback.position, &mut playback.tracks) {
            (Some(position), Some(tracks)) => act(tracks, position),
            _ => Vec::new(),
        }
    }

    /// Whether a replay is on.
    pub(in crate::app) fn replay_is_on(&self) -> bool {
        self.playback
            .as_ref()
            .and_then(|playback| playback.tracks.as_ref())
            .is_some_and(|tracks| tracks.replay.is_some())
    }

    /// Ends the replay that is on for `end` (`specs/027-chapter-seeks.md`, FR-12, FR-23), at the
    /// latest position.
    ///
    /// Gives nothing while no replay is on.
    pub(in crate::app) fn end_replay(&mut self, end: ReplayEnd) -> Vec<Command> {
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };
        let position = playback.position;
        playback
            .tracks
            .as_mut()
            .map_or_else(Vec::new, |tracks| tracks.end_replay(end, position))
    }
}

#[cfg(test)]
mod tests;
