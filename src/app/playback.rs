//! The state of the video being played, and what mpv reports about it.

use std::time::Duration;

use super::pill::Pill;
use super::{App, seek};
use crate::segments::{Chapter, Segments};
use crate::tracks::TracksPlaying;

/// The state of the video being played, created fresh for every playback.
#[expect(
    clippy::struct_excessive_bools,
    reason = "debt: an enum of playback phases in place of the started, paused and OSD flags that must agree"
)]
#[derive(Debug)]
pub(super) struct Playback {
    /// The index of the played video in the scanned videos.
    pub(super) video: usize,
    pub(super) paused: bool,
    pub(super) info_visible: bool,
    /// The time of a tap on the video that a second tap can still turn into a double tap.
    pub(super) pending_tap: Option<Duration>,
    /// The time of the last tap on the paused glyph, which mutes taps on the video just after it.
    pub(super) glyph_tap: Option<Duration>,
    /// The latest `time-pos` mpv reported, in seconds; `None` while unknown.
    pub(super) position: Option<f64>,
    /// The latest `duration` mpv reported, in seconds; `None` while unknown.
    pub(super) duration: Option<f64>,
    /// `None` until mpv reports the tracks the file plays.
    pub(super) tracks: Option<seek::PlayedTracks>,
    /// The file's chapters; `None` until the first list is read, which stays.
    pub(super) chapters: Option<Vec<Chapter>>,
    /// `None` until the chapters and a duration are known, which works them out once.
    pub(super) segments: Option<Segments>,
    /// The indexes into the segments of the hints that B dismissed, away until the file closes.
    pub(super) dismissed: Vec<usize>,
    /// The index into the segments of the hint that a press skipped, away until the position
    /// lies outside the segment's hint window.
    pub(super) pressed: Option<usize>,
    /// The position the episode was saved at when this playback began; `None` when it had none.
    pub(super) resumed_from: Option<u32>,
    /// Whether the file's first frame has shown.
    pub(super) started: bool,
    /// Whether this playback has made its episode played and the series' last played.
    pub(super) counted_as_played: bool,
    /// When the progress was last saved, or the first frame showed.
    pub(super) last_saved: Duration,
    /// Whether a save has seen the position at or past the watched point.
    pub(super) watched_point_reached: bool,
    /// Whether this playback's stop is recorded. Quit records it and keeps the playback until the
    /// session ends, which must not record it again.
    pub(super) stop_recorded: bool,
    /// When the last input during this playback, or the last pause or resume, came.
    pub(super) last_input: Duration,
    /// Whether the paused OSD hid after `IDLE_HIDE` without input.
    pub(super) idle_hidden: bool,
    /// Whether the bottom panel shows while the video plays, until `OSD_TIMEOUT` without input.
    pub(super) playing_osd: bool,
    /// The pill at the overlay frame's top, while it shows.
    pub(super) pill: Option<Pill>,
    /// The seeks Shuriken asked mpv for that have not landed yet.
    pub(super) seeks: seek::SeeksUnderWay,
}

impl Playback {
    /// A playback of `video` that starts at `now`, playing, with nothing known of the file yet.
    pub(super) fn new(video: usize, resumed_from: Option<u32>, now: Duration) -> Self {
        Self {
            video,
            paused: false,
            info_visible: false,
            pending_tap: None,
            glyph_tap: None,
            position: None,
            duration: None,
            tracks: None,
            chapters: None,
            segments: None,
            dismissed: Vec::new(),
            pressed: None,
            resumed_from,
            started: false,
            counted_as_played: false,
            last_saved: now,
            watched_point_reached: false,
            stop_recorded: false,
            last_input: now,
            idle_hidden: false,
            playing_osd: false,
            pill: None,
            seeks: seek::SeeksUnderWay::default(),
        }
    }
}

impl App {
    /// Whether a video is playing, and so the screen is to stay awake: a file is open and not
    /// paused.
    pub fn wants_screen_awake(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|playback| !playback.paused)
    }

    /// Takes the played file's `time-pos` in seconds, `None` while mpv has none, which a known
    /// position may show as the landing of seeks under way. Does nothing outside playback.
    pub fn set_position(&mut self, position: Option<f64>) {
        if let Some(playback) = &mut self.playback {
            playback.position = position;
            if let Some(position) = position {
                playback.seeks.report(position);
            }
        }
    }

    /// Takes the played file's `duration` in seconds, `None` while mpv has none. Does nothing
    /// outside playback.
    pub fn set_duration(&mut self, duration: Option<f64>) {
        if let Some(playback) = &mut self.playback {
            playback.duration = duration;
        }
    }

    /// Takes the tracks the played file plays. Does nothing outside playback.
    pub fn set_tracks(&mut self, tracks: TracksPlaying) {
        if let Some(playback) = &mut self.playback {
            playback.tracks = Some(tracks.into());
        }
    }

    /// Takes the played file's chapters. The first list of a playback stays, and a list taken
    /// outside playback is dropped.
    pub fn set_chapters(&mut self, chapters: Vec<Chapter>) {
        if let Some(playback) = &mut self.playback {
            playback.chapters.get_or_insert(chapters);
        }
    }
}

#[cfg(test)]
mod tests;
