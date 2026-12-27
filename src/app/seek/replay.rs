//! The replay of `specs/027-chapter-seeks.md`, FR-10 to FR-12: the English subtitles that a Left
//! turns on until playback is back where it was, and the `replay` line of each start and end
//! (FR-17).

use std::time::Duration;

use super::SEEK_STEP_SECONDS;
use crate::app::{App, Command};
use crate::diag;
use crate::shows::ReportLine;
use crate::tracks::{Track, TracksPlaying};

/// How long after its last seek a replay counts its seeks as landed, though no position near their
/// landing showed it (`specs/027-chapter-seeks.md`, Decisions, 'A replay waits for its seek').
const LANDING_WAIT: Duration = Duration::from_secs(2);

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
    /// The position in seconds just before the Left that started the replay, where it ends.
    mark: f64,
    /// The subtitle track that showed before the replay, which its end brings back.
    before: Option<Track>,
    /// Where the replay's seeks under way land, in seconds; `None` once they have landed.
    landing: Option<f64>,
    /// The position in seconds that playback was at when the seeks under way began, which mpv
    /// goes on reporting until they land.
    sought_from: f64,
    /// The time of the last seek of the replay, since the process started.
    sought_at: Duration,
}

/// What ends a replay, the `reason` of its `off` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum ReplayEnd {
    /// Playback reached the mark.
    Mark,
    /// A seek lands at or past the mark.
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
        })
    }

    /// Makes a seek to `target` at `now` the replay's seek under way.
    ///
    /// While no earlier seek is under way, the seek begins at `position`.
    fn lands_at(&mut self, target: f64, position: Option<f64>, now: Duration) {
        if self.landing.is_none()
            && let Some(position) = position
        {
            self.sought_from = position;
        }
        self.landing = Some(target);
        self.sought_at = now;
    }

    /// Counts the replay's seeks under way as landed at `now` when `position` lies nearer to
    /// their landing than to where they began, or `LANDING_WAIT` has passed since the last.
    fn watch_landing(&mut self, position: f64, now: Duration) {
        let near_landing = self.landing.is_some_and(|landing| {
            (position - landing).abs() < (position - self.sought_from).abs()
        });
        if near_landing || now.saturating_sub(self.sought_at) >= LANDING_WAIT {
            self.landing = None;
        }
    }
}

/// Where a Left from `seconds` lands: one step back, at least 0:00.
fn one_step_back(seconds: f64) -> f64 {
    (seconds - f64::from(SEEK_STEP_SECONDS)).max(0.0)
}

impl PlayedTracks {
    /// Starts a replay at `now` with its mark at `position`, unless one is on, full subtitles
    /// show or the file has no English full subtitles.
    ///
    /// A replay that is on keeps its mark, and the Left becomes its seek under way, one step back
    /// from where its seeks count from.
    fn start_replay(&mut self, position: f64, now: Duration) -> Vec<Command> {
        if let Some(from) = self.seeks_from(Some(position))
            && let Some(replay) = &mut self.replay
        {
            replay.lands_at(one_step_back(from), Some(position), now);
            return Vec::new();
        }
        if self.playing.shows_full_subtitles() {
            return Vec::new();
        }
        let Some(track) = self.playing.replay_track().cloned() else {
            return Vec::new();
        };
        let switch = Command::Subtitles(Some(track.id));
        let replay = Replay {
            mark: position,
            before: self.playing.sub.replace(track),
            landing: Some(one_step_back(position)),
            sought_from: position,
            sought_at: now,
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

    /// Where a seek of the replay that is on counts from: where its seeks under way land, or else
    /// `position`.
    fn seeks_from(&self, position: Option<f64>) -> Option<f64> {
        self.replay.as_ref()?.landing.or(position)
    }

    /// Ends the replay that is on, at `position`, for a seek to `target` at or past its mark.
    ///
    /// A seek short of the mark at `now` becomes the replay's seek under way.
    fn replay_seeks_to(
        &mut self,
        target: f64,
        position: Option<f64>,
        now: Duration,
    ) -> Vec<Command> {
        let Some(replay) = &mut self.replay else {
            return Vec::new();
        };
        if target >= replay.mark {
            return self.end_replay(ReplayEnd::Seek, position);
        }
        replay.lands_at(target, position, now);
        Vec::new()
    }

    /// Ends the replay that is on once its seeks have landed and playback is at or past its
    /// mark; a `position` nearer to their landing than to where they began shows that they have
    /// landed.
    fn replay_tick(&mut self, position: f64, now: Duration) -> Vec<Command> {
        let Some(replay) = &mut self.replay else {
            return Vec::new();
        };
        replay.watch_landing(position, now);
        if position >= replay.mark && replay.landing.is_none() {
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
    /// Gives nothing before mpv reports a position or the file's tracks, and keeps a replay that
    /// is on with its mark.
    pub(super) fn start_replay(&mut self) -> Vec<Command> {
        self.with_position_and_tracks(PlayedTracks::start_replay)
    }

    /// Ends the replay that is on when playback reaches its mark (`specs/027-chapter-seeks.md`,
    /// FR-12), once its seeks have landed.
    ///
    /// Gives the switch back to the track that showed before it, then its `off` line; nothing
    /// while no replay is on or the position is unknown.
    pub(in crate::app) fn replay_tick(&mut self) -> Vec<Command> {
        self.with_position_and_tracks(PlayedTracks::replay_tick)
    }

    /// Runs `act` on the playback's tracks with its latest position and the time of the last
    /// tick; gives nothing until mpv has reported both the position and the tracks.
    fn with_position_and_tracks(
        &mut self,
        act: impl FnOnce(&mut PlayedTracks, f64, Duration) -> Vec<Command>,
    ) -> Vec<Command> {
        let now = self.now;
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };
        match (playback.position, &mut playback.tracks) {
            (Some(position), Some(tracks)) => act(tracks, position, now),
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

    /// Where a seek during the replay that is on counts from: where its seeks under way land, or
    /// else the latest position.
    ///
    /// `None` while no replay is on or neither is known.
    pub(in crate::app) fn replay_seeks_from(&self) -> Option<f64> {
        let playback = self.playback.as_ref()?;
        playback.tracks.as_ref()?.seeks_from(playback.position)
    }

    /// Ends the replay that is on when a seek to `target` seconds lands at or past its mark
    /// (`specs/027-chapter-seeks.md`, FR-12): the switch back to the track that showed before it,
    /// then its `off` line.
    ///
    /// A seek short of the mark keeps the replay, and gives nothing.
    pub(in crate::app) fn replay_seeks_to(&mut self, target: f64) -> Vec<Command> {
        let now = self.now;
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };
        let position = playback.position;
        playback.tracks.as_mut().map_or_else(Vec::new, |tracks| {
            tracks.replay_seeks_to(target, position, now)
        })
    }

    /// Ends the replay that is on for `end` (`specs/027-chapter-seeks.md`, FR-12), at the latest
    /// position.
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
