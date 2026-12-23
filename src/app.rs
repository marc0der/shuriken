//! Application state and the handling of every input action.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::library::Video;
use crate::progress::{self, Mark, Stopped, Store};
use crate::segments::{Chapter, Segments, Summary};
use crate::shows::{self, EpisodeAt, Shows};
use crate::tracks::TracksPlaying;
use crate::volume;

pub mod browse;
pub mod frame;
mod next_up;
pub mod osd;
mod skip;
mod watch;

pub use skip::{HintAction, HintKind, HintLine};

use browse::{Browse, Hint, Layout, QuitChoice};
use osd::{Chips, Heading, Scrubber};

/// A second tap on the video within this time of the first is a double tap, and a tap on the
/// video within this time of a tap on the paused glyph or on the skip hint is ignored.
const DOUBLE_TAP_WINDOW: Duration = Duration::from_millis(300);

/// How long the paused OSD shows without input before it hides, so that it cannot burn into an
/// OLED screen.
const IDLE_HIDE: Duration = Duration::from_secs(300);

/// How long the playing OSD shows without input before it hides.
const OSD_TIMEOUT: Duration = Duration::from_secs(5);

/// How long a started, unpaused playback goes between saves of its progress, so that a crash
/// loses at most this much.
const SAVE_INTERVAL: Duration = Duration::from_secs(10);

/// How far one volume press moves the level, in percent.
const VOLUME_STEP: u32 = 5;

/// How long the volume pill shows after the last volume press.
const VOLUME_PILL_TIME: Duration = Duration::from_millis(1500);

/// The `sub-pos` that leaves subtitles in their usual place. mpv's `sub-pos` places them at a
/// percentage of the window's height from its top.
pub const USUAL_SUBTITLE_POSITION: u32 = 100;

fn within_double_tap(earlier: Duration, at: Duration) -> bool {
    at.saturating_sub(earlier) <= DOUBLE_TAP_WINDOW
}

/// mpv's seconds rounded down; `None` for a time that is not a point in the file.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "finite and non-negative; rounds down, saturates at u32::MAX"
)]
fn whole_seconds(seconds: f64) -> Option<u32> {
    (seconds.is_finite() && seconds >= 0.0).then_some(seconds as u32)
}

/// `Stop`, then the commands that recording the stop asked for.
fn stop_and(recorded: Vec<Command>) -> Vec<Command> {
    let mut commands = vec![Command::Stop];
    commands.extend(recorded);
    commands
}

/// What the user asked for, independent of the gamepad, keyboard or touch that asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    PageUp,
    PageDown,
    Confirm,
    ToggleInfo,
    Snapshot,
    /// Marks the focused card's episode watched, or new again when it is watched.
    ToggleWatched,
    Back,
    Quit,
    /// A tap on a series tile, counted from the first visible tile.
    TapTile(usize),
    /// A tap on a season pill, by its index into `Series::seasons`.
    TapSeason(usize),
    /// A tap on a card, by its row from the first visible row and its column.
    TapCard(usize, usize),
    /// A touch held on a card, by its row from the first visible row and its column.
    LongPressCard(usize, usize),
    TapSeriesName,
    /// A drag of the series row by whole tiles, positive towards later series.
    ScrollTiles(i32),
    /// A drag of the grid by whole card rows, positive towards later rows.
    ScrollGrid(i32),
    TilesDragEnded,
    GridDragEnded,
    /// A tap on the video, at its time since the process started.
    TapVideo(Duration),
    /// A tap on the paused glyph, at its time since the process started.
    TapPausedGlyph(Duration),
    /// A tap on the skip hint, at its time since the process started.
    TapSkipHint(Duration),
    TapBottomPanel,
    /// A tap on the quit dialog's Cancel button, or beside its panel.
    TapCancelQuit,
    /// A tap on the quit dialog's Quit button.
    TapQuit,
    VolumeDown,
    VolumeUp,
}

impl Action {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "Up",
            Self::Down => "Down",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::MoveUp => "MoveUp",
            Self::MoveDown => "MoveDown",
            Self::MoveLeft => "MoveLeft",
            Self::MoveRight => "MoveRight",
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::Confirm => "Confirm",
            Self::ToggleInfo => "ToggleInfo",
            Self::Snapshot => "Snapshot",
            Self::ToggleWatched => "ToggleWatched",
            Self::Back => "Back",
            Self::Quit => "Quit",
            Self::TapTile(_) => "TapTile",
            Self::TapSeason(_) => "TapSeason",
            Self::TapCard(..) => "TapCard",
            Self::LongPressCard(..) => "LongPressCard",
            Self::TapSeriesName => "TapSeriesName",
            Self::ScrollTiles(_) => "ScrollTiles",
            Self::ScrollGrid(_) => "ScrollGrid",
            Self::TilesDragEnded => "TilesDragEnded",
            Self::GridDragEnded => "GridDragEnded",
            Self::TapVideo(_) => "TapVideo",
            Self::TapPausedGlyph(_) => "TapPausedGlyph",
            Self::TapSkipHint(_) => "TapSkipHint",
            Self::TapBottomPanel => "TapBottomPanel",
            Self::TapCancelQuit => "TapCancelQuit",
            Self::TapQuit => "TapQuit",
            Self::VolumeDown => "VolumeDown",
            Self::VolumeUp => "VolumeUp",
        }
    }
}

/// A side effect for the shell to carry out after `App::handle`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Plays the file from the given second, or from its start when `None`.
    Play(PathBuf, Option<u32>),
    Pause(bool),
    /// A relative seek in seconds, negative to go back.
    Seek(i32),
    /// An absolute seek to this time from the start of the file.
    SeekTo(Duration),
    Stop,
    /// Places the subtitles mpv draws at the bottom of the picture at this `sub-pos`.
    SubtitlePosition(u32),
    /// Sets the player's volume to this level, in percent.
    Volume(u32),
    Snapshot,
    /// The progress store changed: write `App::progress_snapshot` to disk.
    SaveProgress,
    /// An episode stopped and its stop was recorded: the shell writes its `progress` line.
    ProgressStopped(Stopped),
    /// An episode was marked by hand and saved: the shell writes its `progress` line.
    ProgressMarked(Mark),
    /// The played file's segments were worked out: the shell writes its `segments` line.
    SegmentsFound(Summary),
    /// A moment of a skip hint for the report: the shell writes its `hint` line.
    Hint(HintLine),
    /// The edge of the skip hint moved a physical pixel or more: the shell syncs the UI
    /// (`specs/022-skip-countdown.md`, FR-6).
    HintEdge,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Browse,
    Playing,
}

/// The state of the video being played, created fresh for every playback.
#[expect(
    clippy::struct_excessive_bools,
    reason = "debt: an enum of playback phases in place of the started, paused and OSD flags that must agree"
)]
#[derive(Debug)]
struct Playback {
    /// The index of the played video in the scanned videos.
    video: usize,
    paused: bool,
    info_visible: bool,
    /// The time of a tap on the video that a second tap can still turn into a double tap.
    pending_tap: Option<Duration>,
    /// The time of the last tap on the paused glyph, which mutes taps on the video just after it.
    glyph_tap: Option<Duration>,
    /// The latest `time-pos` mpv reported, in seconds; `None` while unknown.
    position: Option<f64>,
    /// The latest `duration` mpv reported, in seconds; `None` while unknown.
    duration: Option<f64>,
    /// `None` until mpv reports the tracks the file plays.
    tracks: Option<TracksPlaying>,
    /// The file's chapters; `None` until the first list is read, which stays.
    chapters: Option<Vec<Chapter>>,
    /// `None` until the chapters and a duration are known, which works them out once.
    segments: Option<Segments>,
    /// The indexes into the segments of the hints that B dismissed, away until the file closes.
    dismissed: Vec<usize>,
    /// The index into the segments of the hint that a press skipped, away until the position
    /// lies outside the segment's hint window.
    pressed: Option<usize>,
    /// The position the episode was saved at when this playback began; `None` when it had none.
    resumed_from: Option<u32>,
    /// Whether the file's first frame has shown.
    started: bool,
    /// Whether this playback has made its episode played and the series' last played.
    counted_as_played: bool,
    /// When the progress was last saved, or the first frame showed.
    last_saved: Duration,
    /// Whether a save has seen the position at or past the watched point.
    watched_point_reached: bool,
    /// Whether this playback's stop is recorded. Quit records it and keeps the playback until the
    /// session ends, which must not record it again.
    stop_recorded: bool,
    /// When the last input during this playback, or the last pause or resume, came.
    last_input: Duration,
    /// Whether the paused OSD hid after `IDLE_HIDE` without input.
    idle_hidden: bool,
    /// Whether the bottom panel shows while the video plays, until `OSD_TIMEOUT` without input.
    playing_osd: bool,
    /// When the last volume press came, while the volume pill shows.
    volume_shown_at: Option<Duration>,
}

/// The single owner of application state.
#[derive(Debug)]
pub struct App {
    folder: PathBuf,
    /// The user's home folder, shown as `~` at the start of `folder`.
    home: Option<PathBuf>,
    /// `None` until the background scan hands over its result.
    videos: Option<Vec<Video>>,
    /// The same videos grouped into series; `None` until the scan finishes.
    shows: Option<Shows>,
    /// The browse screen's focus, kept through playback so that it returns to the played card.
    browse: Browse,
    /// What the browse screen shows at once, kept through every scan.
    layout: Layout,
    /// The quit dialog's focused button; `None` while the dialog is closed.
    quit_dialog: Option<QuitChoice>,
    /// `None` in `Screen::Browse`.
    playback: Option<Playback>,
    /// Why the last playback failed, shown on the browse screen until the next playback starts.
    error: Option<String>,
    /// The time since the process started, as of the last `App::tick`.
    now: Duration,
    /// The time of the last tap on the skip hint, which mutes taps on the video just after it,
    /// also in the playback that a press of `Next Episode` starts.
    hint_tap: Option<Duration>,
    /// The hint last reported as shown, with the last position seen while it showed; `None` while
    /// no reported hint shows.
    hint_shown: Option<HintLine>,
    /// The skip hint's drawn width in physical pixels, as the UI last measured it; 0 until then.
    hint_pixels: f32,
    /// The hint's time left as `edge_move` last wrote it: when a hint shows and at each
    /// `Command::HintEdge`; `None` while no hint shows.
    edge_shown: Option<f32>,
    /// The `sub-pos` that draws subtitles above the bottom panel while it shows.
    subtitle_lift: u32,
    /// The `sub-pos` the player has the subtitles at; a new playback starts at the usual one.
    subtitles_at: u32,
    /// Where mpv last reported the picture; kept through playbacks, as mpv reports only changes.
    picture: Option<frame::Margins>,
    /// The window and the overlays as the UI last measured them.
    overlay_sizes: frame::Sizes,
    /// Every episode's progress. Changed through `Arc::make_mut` only, so a snapshot handed to
    /// the saver never changes.
    progress: Arc<Store>,
    /// The `progress::key` of each scanned video, by its index in `videos`.
    keys: Vec<String>,
    /// The Unix time in milliseconds at which the process started.
    epoch_ms: u64,
    /// The player's volume, in percent; kept through playbacks.
    volume: u32,
}

impl App {
    #[must_use]
    pub fn new(folder: &Path, home: Option<&Path>) -> Self {
        Self {
            folder: folder.to_path_buf(),
            home: home.map(Path::to_path_buf),
            videos: None,
            shows: None,
            browse: Browse::default(),
            layout: Layout::default(),
            quit_dialog: None,
            playback: None,
            error: None,
            now: Duration::ZERO,
            hint_tap: None,
            hint_shown: None,
            hint_pixels: 0.0,
            edge_shown: None,
            subtitle_lift: USUAL_SUBTITLE_POSITION,
            subtitles_at: USUAL_SUBTITLE_POSITION,
            picture: None,
            overlay_sizes: frame::Sizes::default(),
            progress: Arc::default(),
            keys: Vec::new(),
            epoch_ms: 0,
            volume: volume::MAX_LEVEL,
        }
    }

    /// Takes the player's volume, as kept from the last run, capped at `volume::MAX_LEVEL`.
    pub fn set_volume(&mut self, level: u32) {
        self.volume = level.min(volume::MAX_LEVEL);
    }

    /// The player's volume, in percent.
    #[must_use]
    pub fn volume(&self) -> u32 {
        self.volume
    }

    /// Takes the time since the process started and hides the paused OSD once it has shown for
    /// `IDLE_HIDE` without input, the playing OSD once it has shown for `OSD_TIMEOUT`
    /// without input, returning the subtitles to their usual place, and the volume pill once it
    /// has shown for `VOLUME_PILL_TIME`. The progress saves that
    /// `SAVE_INTERVAL` and the watched point call for come before that move, and the playback's
    /// `Command::SegmentsFound`, the one time its segments are worked out, comes between them.
    /// A pressed skip hint shows again once the position lies outside its hint window. The
    /// subtitles also move above a skip hint that shows and back when it goes. The
    /// `Command::Hint` lines of a hint that shows or goes come next to last, and the
    /// `Command::HintEdge` of a hint whose edge moved a physical pixel comes last.
    #[must_use]
    pub fn tick(&mut self, now: Duration) -> Vec<Command> {
        self.now = now;
        let osd_was_visible = self.osd_visible();
        if let Some(playback) = self.playback.as_mut() {
            let without_input = now.saturating_sub(playback.last_input);
            if playback.paused && without_input >= IDLE_HIDE {
                playback.idle_hidden = true;
            }
            if !playback.paused && without_input >= OSD_TIMEOUT {
                playback.playing_osd = false;
            }
            if playback
                .volume_shown_at
                .is_some_and(|shown_at| now.saturating_sub(shown_at) >= VOLUME_PILL_TIME)
            {
                playback.volume_shown_at = None;
            }
        }
        self.release_pressed_hint();
        let mut commands: Vec<Command> = self.timed_save().into_iter().collect();
        commands.extend(self.work_out_segments());
        commands.extend(self.subtitle_move(osd_was_visible));
        let hint_lines = self.hint_moves();
        let hint_moved = !hint_lines.is_empty();
        commands.extend(hint_lines);
        commands.extend(self.edge_move(hint_moved));
        commands
    }

    /// Takes the width the skip hint is drawn at, times the window's scale factor: its width in
    /// physical pixels, which sets how far the position moves its edge before the UI redraws it.
    pub fn set_hint_pixels(&mut self, drawn_width: f32, scale_factor: f32) {
        self.hint_pixels = drawn_width * scale_factor;
    }

    /// Takes the `sub-pos` that draws subtitles above the bottom panel's top edge, capped at
    /// `USUAL_SUBTITLE_POSITION`. A changed lift moves the subtitles at once while the bottom panel
    /// shows and no skip hint sits higher, and otherwise the next time it shows.
    #[must_use]
    pub fn set_subtitle_lift(&mut self, position: u32) -> Vec<Command> {
        self.subtitle_lift = position.min(USUAL_SUBTITLE_POSITION);
        self.subtitle_move(self.osd_visible()).into_iter().collect()
    }

    /// Takes where mpv draws the picture, `None` while it reports none or a size of nothing.
    pub fn set_picture(&mut self, picture: Option<frame::Margins>) {
        self.picture = picture;
    }

    /// Takes the sizes of the window and the overlays that the UI measured.
    pub fn set_overlay_sizes(&mut self, sizes: frame::Sizes) {
        self.overlay_sizes = sizes;
    }

    /// The picture in the window's lengths; the window until mpv reports one.
    #[must_use]
    pub fn picture(&self) -> frame::Rect {
        frame::picture(self.picture, &self.overlay_sizes)
    }

    /// Where the Back button, the info panel, the bottom panel and the volume pill sit. They
    /// depend on the picture and the window only, never on which overlays show.
    #[must_use]
    pub fn overlay_places(&self) -> frame::Places {
        frame::places(self.picture(), &self.overlay_sizes)
    }

    /// The `sub-pos` that draws subtitles above the higher of the bottom panel, while it shows,
    /// and the skip hint, while it shows (`specs/019-skip-hints.md`, FR-19).
    fn wanted_subtitle_position(&self) -> u32 {
        self.osd_visible()
            .then_some(self.subtitle_lift)
            .into_iter()
            .chain(self.hint_lift())
            .min()
            .unwrap_or(USUAL_SUBTITLE_POSITION)
    }

    /// The subtitles' new place, the one `wanted_subtitle_position` gives, when the bottom panel
    /// has shown or hidden since `osd_was_visible`, or when it is not where the player has them.
    fn subtitle_move(&mut self, osd_was_visible: bool) -> Option<Command> {
        let wanted = self.wanted_subtitle_position();
        (self.osd_visible() != osd_was_visible || wanted != self.subtitles_at).then(|| {
            self.subtitles_at = wanted;
            Command::SubtitlePosition(wanted)
        })
    }

    pub fn finish_scan(&mut self, videos: Vec<Video>) {
        let shows = shows::group(&self.folder, &videos);
        self.keys = videos.iter().map(progress::key).collect();
        self.browse = Browse::after_scan(&shows);
        self.shows = Some(shows);
        self.videos = Some(videos);
        self.select_most_recently_played_series();
    }

    #[must_use]
    pub fn shows(&self) -> Option<&Shows> {
        self.shows.as_ref()
    }

    #[must_use]
    pub fn screen(&self) -> Screen {
        if self.playback.is_some() {
            Screen::Playing
        } else {
            Screen::Browse
        }
    }

    #[must_use]
    pub fn playing(&self) -> Option<&Video> {
        let video = self.playback.as_ref()?.video;
        self.videos.as_ref()?.get(video)
    }

    #[must_use]
    pub fn playing_episode(&self) -> Option<EpisodeAt> {
        let video = self.playback.as_ref()?.video;
        self.shows.as_ref()?.locate(video)
    }

    #[must_use]
    pub fn paused(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|playback| playback.paused)
    }

    #[must_use]
    pub fn info_visible(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|playback| playback.info_visible)
    }

    /// Whether the paused OSD shows: the Back button, the paused glyph and the bottom panel.
    #[must_use]
    pub fn paused_osd_visible(&self) -> bool {
        self.playback
            .as_ref()
            .is_some_and(|playback| playback.paused && !playback.idle_hidden)
    }

    /// Whether the bottom panel shows: with the paused OSD, or as the playing OSD.
    #[must_use]
    pub fn osd_visible(&self) -> bool {
        self.paused_osd_visible()
            || self
                .playback
                .as_ref()
                .is_some_and(|playback| !playback.paused && playback.playing_osd)
    }

    /// The volume pill's text, such as `70 %`, while it shows after a volume press.
    #[must_use]
    pub fn volume_pill(&self) -> Option<String> {
        self.playback
            .as_ref()
            .and_then(|playback| playback.volume_shown_at)
            .map(|_| format!("{} %", self.volume))
    }

    /// The bottom panel's hints: the paused rows with the paused OSD, the playing rows with the
    /// playing OSD, and none while the bottom panel is hidden. While a skip hint shows, the playing
    /// rows' A hint reads its label (`specs/019-skip-hints.md`, FR-17).
    #[must_use]
    pub fn osd_hints(&self) -> Vec<Hint> {
        let (hints, hints_with_info, skip_label) = if self.paused_osd_visible() {
            (osd::PAUSED_HINTS, osd::PAUSED_HINTS_WITH_INFO, None)
        } else if self.osd_visible() {
            (
                osd::PLAYING_HINTS,
                osd::PLAYING_HINTS_WITH_INFO,
                self.skip_hint(),
            )
        } else {
            return Vec::new();
        };
        let row = if self.info_visible() {
            hints_with_info
        } else {
            hints
        };
        skip_label.map_or_else(|| row.to_vec(), |label| osd::with_a_label(row, label))
    }

    /// The heading of the played episode; empty outside playback.
    #[must_use]
    pub fn heading(&self) -> Heading {
        self.played_heading().unwrap_or_default()
    }

    fn played_heading(&self) -> Option<Heading> {
        let at = self.playing_episode()?;
        let series = self.shows.as_ref()?.series.get(at.series)?;
        let season = series.seasons.get(at.season)?;
        let episode = season.episodes.get(at.episode)?;
        Some(osd::heading(series, season, episode))
    }

    /// The scrubber at the latest position and duration of the played file, both unknown outside
    /// playback.
    #[must_use]
    pub fn scrubber(&self) -> Scrubber {
        let (position, duration) = self.playback.as_ref().map_or((None, None), |playback| {
            (playback.position, playback.duration)
        });
        osd::scrubber(position, duration)
    }

    /// The chips of the tracks the played file plays; none until they are known.
    #[must_use]
    pub fn chips(&self) -> Chips {
        osd::chips(self.tracks())
    }

    /// The tracks the played file plays; `None` until mpv reports them, and outside playback.
    #[must_use]
    pub fn tracks(&self) -> Option<&TracksPlaying> {
        self.playback.as_ref()?.tracks.as_ref()
    }

    /// Takes the played file's `time-pos` in seconds, `None` while mpv has none. Does nothing
    /// outside playback.
    pub fn set_position(&mut self, position: Option<f64>) {
        if let Some(playback) = &mut self.playback {
            playback.position = position;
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
            playback.tracks = Some(tracks);
        }
    }

    /// Takes the played file's chapters. The first list of a playback stays, and a list taken
    /// outside playback is dropped.
    pub fn set_chapters(&mut self, chapters: Vec<Chapter>) {
        if let Some(playback) = &mut self.playback {
            playback.chapters.get_or_insert(chapters);
        }
    }

    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The played file reached its end: focus the series' next up, or the next card in its
    /// season when it has none, or keep the played film's card in Movies. A file that a playback resumed at or past its end plays again
    /// from 0:00 instead.
    #[must_use]
    pub fn playback_ended(&mut self) -> Vec<Command> {
        let mut commands = match self.restart_after_resuming_past_the_end() {
            Some(restart) => restart,
            None => self.end_playback(),
        };
        commands.extend(self.hint_moves());
        commands
    }

    /// Records the played file as played to its end and returns to the browse screen with the
    /// focus that the end of a file gives.
    pub(super) fn end_playback(&mut self) -> Vec<Command> {
        let recorded = self.record_stop(true);
        if self.playback.take().is_none() {
            return Vec::new();
        }
        self.subtitles_at = USUAL_SUBTITLE_POSITION;
        self.focus_next_up_after_end();
        stop_and(recorded)
    }

    /// The played file could not be loaded or played: keep its card focused and show why.
    #[must_use]
    pub fn playback_failed(&mut self, reason: &str) -> Vec<Command> {
        let mut commands = self.fail_playback(reason);
        commands.extend(self.hint_moves());
        commands
    }

    fn fail_playback(&mut self, reason: &str) -> Vec<Command> {
        let recorded = self.record_stop(false);
        let Some(playback) = self.playback.take() else {
            return Vec::new();
        };
        self.subtitles_at = USUAL_SUBTITLE_POSITION;
        let name = self
            .videos
            .as_ref()
            .and_then(|videos| videos.get(playback.video))
            .map_or("", |video| video.name.as_str());
        self.error = Some(format!("Could not play {name}: {reason}"));
        stop_and(recorded)
    }

    /// Acts on `action`. During playback, every action is input that starts the playing OSD's
    /// timeout and the idle hide's five minutes again, and the first after the idle hide only
    /// brings the paused OSD back. While a skip hint shows, A and a tap on it press it, and B
    /// dismisses it, each with a `Command::Hint` line first. When the bottom panel shows or hides,
    /// or a skip hint shows or goes, the commands hold the subtitles' new place. A hint that the
    /// position brought since the last tick has its `Shown` line before the action's commands, and
    /// a hint that went has its `Hidden` line after them.
    #[must_use]
    pub fn handle(&mut self, action: Action) -> Vec<Command> {
        let osd_was_visible = self.osd_visible();
        let mut commands = self.hint_moves();
        commands.extend(self.act(action));
        commands.extend(self.subtitle_move(osd_was_visible));
        commands.extend(self.hint_moves());
        commands
    }

    fn act(&mut self, action: Action) -> Vec<Command> {
        if self.quit_dialog.is_some() && action != Action::Quit {
            return self.handle_quit_dialog(action);
        }
        if let Some(playback) = self.playback.as_mut() {
            playback.last_input = self.now;
            if std::mem::take(&mut playback.idle_hidden) {
                return Vec::new();
            }
        }
        match (self.screen(), action) {
            (_, Action::Snapshot) => vec![Command::Snapshot],
            (Screen::Playing, Action::Quit) => {
                let mut commands = self.record_stop(false);
                commands.push(Command::Quit);
                commands
            }
            (_, Action::Quit) => vec![Command::Quit],
            (Screen::Browse, _) => self.handle_browse(action),
            (Screen::Playing, Action::Up) => self.seek(60),
            (Screen::Playing, Action::Down) => self.seek(-60),
            (Screen::Playing, Action::Left) => self.seek(-10),
            (Screen::Playing, Action::Right) => self.seek(10),
            (Screen::Playing, Action::Confirm) => self.confirm_playback(),
            (Screen::Playing, Action::ToggleInfo) => {
                if let Some(playback) = &mut self.playback {
                    playback.info_visible = !playback.info_visible;
                }
                Vec::new()
            }
            (Screen::Playing, Action::Back) => self.back_from_playback(),
            (Screen::Playing, Action::TapVideo(at)) => self.tap_video(at),
            (Screen::Playing, Action::TapPausedGlyph(at)) => self.tap_paused_glyph(at),
            (Screen::Playing, Action::TapSkipHint(at)) => self.tap_skip_hint(at),
            (Screen::Playing, Action::VolumeDown) => {
                self.change_volume(self.volume.saturating_sub(VOLUME_STEP))
            }
            (Screen::Playing, Action::VolumeUp) => self.change_volume(
                self.volume
                    .saturating_add(VOLUME_STEP)
                    .min(volume::MAX_LEVEL),
            ),
            (Screen::Playing, _) => Vec::new(),
        }
    }

    fn start_playback(&mut self, video: usize) -> Vec<Command> {
        let Some(path) = self
            .videos
            .as_ref()
            .and_then(|videos| videos.get(video))
            .map(|video| video.path.clone())
        else {
            return Vec::new();
        };
        self.error = None;
        let saved = self.progress_of(video);
        let start = saved.and_then(progress::resume_start);
        let resumed_from = saved.and_then(|entry| entry.position);
        self.subtitles_at = USUAL_SUBTITLE_POSITION;
        self.playback = Some(Playback {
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
            last_saved: self.now,
            watched_point_reached: false,
            stop_recorded: false,
            last_input: self.now,
            idle_hidden: false,
            playing_osd: false,
            volume_shown_at: None,
        });
        vec![Command::Play(path, start)]
    }

    /// Presses the skip hint that shows. Otherwise shows the playing OSD while the video plays
    /// without it, and otherwise pauses or resumes.
    fn confirm_playback(&mut self) -> Vec<Command> {
        if let Some(commands) = self.press_hint() {
            return commands;
        }
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };
        if playback.paused || playback.playing_osd {
            self.toggle_pause()
        } else {
            playback.playing_osd = true;
            Vec::new()
        }
    }

    /// Shows the volume pill and sets the volume to `level`, telling the player only when it
    /// changed.
    fn change_volume(&mut self, level: u32) -> Vec<Command> {
        if let Some(playback) = &mut self.playback {
            playback.volume_shown_at = Some(self.now);
        }
        if level == self.volume {
            return Vec::new();
        }
        self.volume = level;
        vec![Command::Volume(level)]
    }

    /// Seeks by `seconds`, and shows the playing OSD while the video plays.
    fn seek(&mut self, seconds: i32) -> Vec<Command> {
        if let Some(playback) = self.playback.as_mut().filter(|playback| !playback.paused) {
            playback.playing_osd = true;
        }
        vec![Command::Seek(seconds)]
    }

    /// Pauses with the paused OSD, or resumes with the playing OSD.
    fn toggle_pause(&mut self) -> Vec<Command> {
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };
        playback.paused = !playback.paused;
        playback.idle_hidden = false;
        playback.playing_osd = !playback.paused;
        playback.last_input = self.now;
        let mut commands = vec![Command::Pause(playback.paused)];
        if playback.paused {
            commands.extend(self.save_position());
        }
        commands
    }

    fn tap_video(&mut self, at: Duration) -> Vec<Command> {
        let after_hint_tap = self
            .hint_tap
            .is_some_and(|hint| within_double_tap(hint, at));
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };
        if after_hint_tap
            || playback
                .glyph_tap
                .is_some_and(|glyph| within_double_tap(glyph, at))
        {
            return Vec::new();
        }
        playback.info_visible = !playback.info_visible;
        match playback.pending_tap.take() {
            Some(first) if within_double_tap(first, at) => self.toggle_pause(),
            _ => {
                playback.pending_tap = Some(at);
                Vec::new()
            }
        }
    }

    /// Resumes a paused playback. The tap ends a double tap on the video in progress and never
    /// starts one.
    fn tap_paused_glyph(&mut self, at: Duration) -> Vec<Command> {
        let Some(playback) = self.playback.as_mut().filter(|playback| playback.paused) else {
            return Vec::new();
        };
        playback.pending_tap = None;
        playback.glyph_tap = Some(at);
        self.toggle_pause()
    }

    /// Dismisses the skip hint that shows, then hides the playing OSD while it shows, and
    /// otherwise leaves playback.
    fn back_from_playback(&mut self) -> Vec<Command> {
        if let Some(line) = self.dismiss_hint() {
            return vec![line];
        }
        if let Some(playback) = self
            .playback
            .as_mut()
            .filter(|playback| !playback.paused && playback.playing_osd)
        {
            playback.playing_osd = false;
            return Vec::new();
        }
        self.stop_playback()
    }

    /// Back from playback: records the stop and focuses the series' next up when the stop was at
    /// or past the watched point, or else keeps the played card focused (FR-15).
    fn stop_playback(&mut self) -> Vec<Command> {
        let watched_by_stop = self
            .playback
            .as_ref()
            .is_some_and(Playback::watched_by_stop);
        let recorded = self.record_stop(false);
        if self.playback.take().is_none() {
            return Vec::new();
        }
        if watched_by_stop {
            self.focus_next_up();
        }
        stop_and(recorded)
    }

    /// The text shown in place of the browse screen, if any.
    #[must_use]
    pub fn message(&self) -> Option<String> {
        match &self.videos {
            None => Some(format!("Scanning {}…", self.header_folder())),
            Some(videos) if videos.is_empty() => {
                Some(format!("No videos were found in {}", self.header_folder()))
            }
            Some(_) => None,
        }
    }

    /// The series count the header shows after the media folder, once a scan has finished.
    #[must_use]
    pub fn header_count(&self) -> Option<String> {
        let shows = self.shows.as_ref()?;
        Some(format!(" · {} series", shows.series.len()))
    }

    /// The media folder with a leading home folder written as `~`, as the header and the messages
    /// show it.
    #[must_use]
    pub fn header_folder(&self) -> String {
        let below_home = self
            .home
            .as_deref()
            .filter(|home| home.is_absolute() && home.parent().is_some())
            .and_then(|home| self.folder.strip_prefix(home).ok());
        match below_home {
            Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
            Some(rest) => format!("~/{}", rest.display()),
            None => self.folder.display().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::browse::Zone;
    use crate::app::browse::tests::focus;

    pub(super) fn video(name: &str) -> Video {
        Video::new(Path::new("/media"), Path::new("/media").join(name), 0)
    }

    /// One series, `Show`, with one season of `episodes` episodes, focused on its tile.
    pub(super) fn browsing(episodes: usize) -> App {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(
            (1..=episodes)
                .map(|number| video(&format!("Show/Show - {number:02}.mkv")))
                .collect(),
        );
        app
    }

    /// Plays card `card` of `browsing(episodes)`, reached by ending each card before it.
    pub(super) fn playing_card(episodes: usize, card: usize) -> App {
        let mut app = browsing(episodes);
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);
        for _ in 0..card {
            let _ = app.playback_ended();
            let _ = app.handle(Action::Confirm);
        }
        app
    }

    fn playing_name(app: &App) -> Option<&str> {
        app.playing().map(|video| video.name.as_str())
    }

    #[test]
    fn playing_card_plays_the_card_it_names() {
        let app = playing_card(5, 3);

        assert_eq!(playing_name(&app), Some("Show - 04.mkv"));
        assert_eq!(app.card(), Some(3));
    }

    #[test]
    fn confirm_without_a_zone_does_not_play() {
        let mut scanning = App::new(Path::new("/media"), None);
        let mut empty = browsing(0);

        for app in [&mut scanning, &mut empty] {
            assert_eq!(app.handle(Action::Confirm), Vec::new());
            assert_eq!(app.screen(), Screen::Browse);
            assert_eq!(app.playing(), None);
        }
    }

    #[test]
    fn playback_starts_unpaused() {
        let app = playing_card(3, 0);

        assert!(!app.paused());
    }

    /// The commands of a pause, which lifts the subtitles to `lift`.
    fn pause_lifting_to(lift: u32) -> Vec<Command> {
        vec![Command::Pause(true), Command::SubtitlePosition(lift)]
    }

    fn usual_subtitles() -> Command {
        Command::SubtitlePosition(USUAL_SUBTITLE_POSITION)
    }

    /// The commands of a resume, which keeps the bottom panel up as the playing OSD.
    fn resume() -> Vec<Command> {
        vec![Command::Pause(false)]
    }

    /// The commands of a seek while the video plays with no OSD and the subtitle lift at the
    /// usual place: the seek, then the playing OSD's subtitle move.
    fn seek_showing_the_osd(seconds: i32) -> Vec<Command> {
        vec![Command::Seek(seconds), usual_subtitles()]
    }

    /// Presses A twice while playing: the first shows the playing OSD, the second pauses.
    pub(super) fn press_pause(app: &mut App) -> Vec<Command> {
        let mut commands = app.handle(Action::Confirm);
        commands.extend(app.handle(Action::Confirm));
        commands
    }

    /// The commands of `press_pause`: the playing OSD lifts the subtitles to `lift`, then the
    /// pause.
    fn osd_then_pause_lifting_to(lift: u32) -> Vec<Command> {
        vec![Command::SubtitlePosition(lift), Command::Pause(true)]
    }

    #[test]
    fn confirm_while_playing_pauses_and_resumes() {
        let mut app = playing_card(3, 0);

        assert_eq!(press_pause(&mut app), osd_then_pause_lifting_to(100));
        assert!(app.paused());

        assert_eq!(app.handle(Action::Confirm), resume());
        assert!(!app.paused());
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn toggle_info_while_playing_shows_and_hides_panel() {
        let mut app = playing_card(3, 0);

        assert_eq!(app.handle(Action::ToggleInfo), Vec::new());
        assert!(app.info_visible());

        assert_eq!(app.handle(Action::ToggleInfo), Vec::new());
        assert!(!app.info_visible());
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn toggle_info_on_the_browse_screen_has_no_effect() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);

        assert_eq!(app.handle(Action::ToggleInfo), Vec::new());
        assert!(!app.info_visible());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn info_panel_hidden_when_playback_starts() {
        let mut app = playing_card(3, 0);
        let _ = app.handle(Action::ToggleInfo);
        assert!(app.info_visible());

        let _ = app.handle(Action::Back);
        let _ = app.handle(Action::Confirm);

        assert_eq!(app.screen(), Screen::Playing);
        assert!(!app.info_visible());
    }

    #[test]
    fn pause_is_cleared_when_playback_starts() {
        let mut app = playing_card(3, 0);
        let _ = press_pause(&mut app);
        assert!(app.paused());

        let _ = app.handle(Action::Back);
        let _ = app.handle(Action::Confirm);

        assert!(!app.paused());
    }

    #[test]
    fn back_while_playing_stops_and_keeps_the_played_card_focused() {
        let mut app = playing_card(5, 3);

        assert_eq!(app.handle(Action::Back), vec![Command::Stop]);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.playing(), None);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(3));
    }

    #[test]
    fn back_while_playing_keeps_the_played_series_and_season_selected() {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(vec![video("A.mkv"), video("B/B - 01.mkv")]);
        let _ = app.handle(Action::Right);
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);
        assert_eq!(playing_name(&app), Some("B - 01.mkv"));

        let _ = app.handle(Action::Back);

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn quit_dialog_opens_with_cancel_focused_on_back_in_the_series_row() {
        let mut app = browsing(3);
        assert_eq!(app.quit_dialog(), None);

        assert_eq!(app.handle(Action::Back), Vec::new());
        assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel));
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(0));
    }

    #[test]
    fn quit_dialog_opens_on_back_while_scanning() {
        let mut app = App::new(Path::new("/media"), None);

        assert_eq!(app.handle(Action::Back), Vec::new());
        assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel));
        assert_eq!(app.zone(), None);
    }

    #[test]
    fn quit_dialog_opens_on_back_when_the_scan_found_no_videos() {
        let mut app = browsing(0);

        assert_eq!(app.handle(Action::Back), Vec::new());
        assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel));
        assert_eq!(app.zone(), None);
    }

    #[test]
    fn quit_dialog_closes_on_back_with_the_focus_where_it_was() {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(vec![video("A.mkv"), video("B/B - 01.mkv")]);
        let _ = app.handle(Action::Right);
        let _ = app.handle(Action::Back);
        assert!(app.quit_dialog().is_some());

        assert_eq!(app.handle(Action::Back), Vec::new());
        assert_eq!(app.quit_dialog(), None);
        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(1));
    }

    /// Five series, `A` to `E`, on three tiles across, focused on the tile of `C`, which has two
    /// seasons of six episodes on two cards across and one row.
    fn in_the_middle() -> App {
        let mut app = App::new(Path::new("/media"), None);
        app.set_layout(Layout {
            tiles: 3,
            columns: 2,
            rows: 1,
        });
        let seasons_of_c = (1..=2).flat_map(|season| {
            (1..=6).map(move |number| video(&format!("C/Season {season}/C - {number:02}.mkv")))
        });
        app.finish_scan(
            [video("A.mkv"), video("B.mkv")]
                .into_iter()
                .chain(seasons_of_c)
                .chain([video("D.mkv"), video("E.mkv")])
                .collect(),
        );
        let _ = app.handle(Action::Right);
        let _ = app.handle(Action::Right);
        assert_eq!(app.selected_series(), Some(2));
        app
    }

    /// `in_the_middle` with the quit dialog open.
    fn asking_to_quit_in_the_middle() -> App {
        let mut app = in_the_middle();
        let _ = app.handle(Action::Back);
        assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel));
        app
    }

    #[test]
    fn quit_dialog_ignores_every_other_browse_action() {
        for action in [
            Action::Down,
            Action::MoveDown,
            Action::PageUp,
            Action::PageDown,
            Action::TapTile(0),
            Action::TapSeason(0),
            Action::TapCard(0, 0),
            Action::LongPressCard(0, 0),
            Action::ScrollTiles(1),
            Action::ScrollGrid(1),
        ] {
            let mut without_the_dialog = in_the_middle();
            let before = focus(&without_the_dialog);
            let _ = without_the_dialog.handle(action);
            assert_ne!(focus(&without_the_dialog), before, "{action:?}");

            let mut app = asking_to_quit_in_the_middle();
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel), "{action:?}");
            assert_eq!(focus(&app), before, "{action:?}");
            assert_eq!(app.screen(), Screen::Browse, "{action:?}");
        }
    }

    #[test]
    fn quit_dialog_lets_quit_through() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Back);

        assert_eq!(app.handle(Action::Quit), vec![Command::Quit]);
    }

    /// `App::tiles`' focused flags, in order.
    fn focused_tiles(app: &App) -> Vec<bool> {
        app.tiles().iter().map(|tile| tile.focused).collect()
    }

    /// Two series, `A` and `B`, both on screen and focused on `B`'s tile, with the quit dialog
    /// open.
    fn asking_to_quit_on_b() -> App {
        let mut app = App::new(Path::new("/media"), None);
        app.set_layout(Layout {
            tiles: 3,
            columns: 2,
            rows: 2,
        });
        app.finish_scan(vec![video("A.mkv"), video("B/B - 01.mkv")]);
        let _ = app.handle(Action::Right);
        let _ = app.handle(Action::Back);
        assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel));
        app
    }

    #[test]
    fn quit_dialog_moves_between_its_buttons_on_left_and_right_and_nothing_else_moves() {
        let before = focus(&in_the_middle());
        let mut app = asking_to_quit_in_the_middle();

        for (action, choice) in [
            (Action::Right, QuitChoice::Quit),
            (Action::Right, QuitChoice::Quit),
            (Action::Left, QuitChoice::Cancel),
            (Action::Left, QuitChoice::Cancel),
            (Action::MoveRight, QuitChoice::Quit),
            (Action::MoveLeft, QuitChoice::Cancel),
        ] {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            assert_eq!(app.quit_dialog(), Some(choice), "{action:?}");
            assert_eq!(focus(&app), before, "{action:?}");
        }
    }

    #[test]
    fn quit_dialog_holds_the_only_focus() {
        let mut app = asking_to_quit_on_b();

        assert_eq!(focused_tiles(&app), [false, false]);

        let _ = app.handle(Action::Back);
        assert_eq!(focused_tiles(&app), [false, true]);
    }

    #[test]
    fn quit_dialog_closes_on_confirm_on_cancel_with_the_focus_on_the_tile() {
        let mut app = asking_to_quit_on_b();

        assert_eq!(app.handle(Action::Confirm), Vec::new());
        assert_eq!(app.quit_dialog(), None);
        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.card(), None);
        assert_eq!(focused_tiles(&app), [false, true]);
    }

    #[test]
    fn quit_dialog_closes_on_back_while_quit_has_the_focus() {
        let mut app = asking_to_quit_on_b();
        let _ = app.handle(Action::Right);
        assert_eq!(app.quit_dialog(), Some(QuitChoice::Quit));

        assert_eq!(app.handle(Action::Back), Vec::new());
        assert_eq!(app.quit_dialog(), None);
        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(focused_tiles(&app), [false, true]);
    }

    #[test]
    fn quit_dialog_quits_on_confirm_on_quit() {
        let mut app = asking_to_quit_on_b();
        let _ = app.handle(Action::Right);

        assert_eq!(app.handle(Action::Confirm), vec![Command::Quit]);
    }

    #[test]
    fn quit_dialog_closes_on_a_cancel_tap_with_the_focus_on_the_tile() {
        for focused in [QuitChoice::Cancel, QuitChoice::Quit] {
            let mut app = asking_to_quit_on_b();
            if focused == QuitChoice::Quit {
                let _ = app.handle(Action::Right);
            }

            assert_eq!(app.handle(Action::TapCancelQuit), Vec::new(), "{focused:?}");
            assert_eq!(app.quit_dialog(), None, "{focused:?}");
            assert_eq!(focused_tiles(&app), [false, true], "{focused:?}");
        }
    }

    #[test]
    fn quit_dialog_quits_on_a_quit_tap() {
        for focused in [QuitChoice::Cancel, QuitChoice::Quit] {
            let mut app = asking_to_quit_on_b();
            if focused == QuitChoice::Quit {
                let _ = app.handle(Action::Right);
            }

            assert_eq!(
                app.handle(Action::TapQuit),
                vec![Command::Quit],
                "{focused:?}"
            );
        }
    }

    #[test]
    fn quit_dialog_takes_no_snapshot() {
        let mut app = asking_to_quit_on_b();

        assert_eq!(app.handle(Action::Snapshot), Vec::new());
        assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel));
    }

    #[test]
    fn osd_visibility_follows_pause_and_resume() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);
        assert!(!app.osd_visible());

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.screen(), Screen::Playing);
        assert!(!app.osd_visible());

        assert_eq!(press_pause(&mut app), osd_then_pause_lifting_to(100));
        assert!(app.osd_visible());

        assert_eq!(app.handle(Action::Confirm), resume());
        assert!(app.osd_visible());
        assert!(!app.paused_osd_visible());

        assert_eq!(app.handle(Action::Confirm), vec![Command::Pause(true)]);
        assert!(app.paused_osd_visible());

        assert_eq!(
            app.handle(Action::Back),
            vec![Command::Stop, usual_subtitles()]
        );
        assert_eq!(app.screen(), Screen::Browse);
        assert!(!app.osd_visible());
    }

    fn glyphs_and_labels(hints: &[Hint]) -> Vec<(&str, &str)> {
        hints.iter().map(|hint| (hint.glyph, hint.label)).collect()
    }

    #[test]
    fn the_osd_hints_are_resume_both_seeks_info_and_back() {
        let mut app = playing_card(3, 0);
        let _ = press_pause(&mut app);

        assert_eq!(
            glyphs_and_labels(&app.osd_hints()),
            [
                ("A", "Resume"),
                ("◀ ▶", "10 s"),
                ("▲ ▼", "60 s"),
                ("Y", "Info"),
                ("B", "Back"),
            ]
        );
    }

    #[test]
    fn the_osd_hints_label_y_hide_while_the_info_panel_shows() {
        let mut app = playing_card(3, 0);
        let _ = press_pause(&mut app);

        assert_eq!(app.handle(Action::ToggleInfo), Vec::new());
        assert_eq!(
            glyphs_and_labels(&app.osd_hints()),
            [
                ("A", "Resume"),
                ("◀ ▶", "10 s"),
                ("▲ ▼", "60 s"),
                ("Y", "Hide"),
                ("B", "Back"),
            ]
        );

        let _ = app.handle(Action::ToggleInfo);
        assert_eq!(glyphs_and_labels(&app.osd_hints())[3], ("Y", "Info"));
    }

    #[test]
    fn no_osd_hints_show_while_browsing_or_playing_without_an_osd() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);
        assert_eq!(app.osd_hints(), &[]);

        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::ToggleInfo);
        assert_eq!(app.screen(), Screen::Playing);
        assert!(!app.osd_visible());
        assert_eq!(app.osd_hints(), &[]);
    }

    #[test]
    fn the_playing_osd_hints_are_pause_both_seeks_info_and_hide() {
        let mut app = playing_card(3, 0);
        let _ = app.handle(Action::Confirm);

        assert!(!app.paused());
        assert_eq!(
            glyphs_and_labels(&app.osd_hints()),
            [
                ("A", "Pause"),
                ("◀ ▶", "10 s"),
                ("▲ ▼", "60 s"),
                ("Y", "Info"),
                ("B", "Hide"),
            ]
        );
        assert_eq!(app.osd_hints(), osd::PLAYING_HINTS);
    }

    #[test]
    fn the_playing_osd_hints_label_y_hide_while_the_info_panel_shows() {
        let mut app = playing_card(3, 0);
        let _ = app.handle(Action::Confirm);

        let _ = app.handle(Action::ToggleInfo);
        assert_eq!(
            glyphs_and_labels(&app.osd_hints()),
            [
                ("A", "Pause"),
                ("◀ ▶", "10 s"),
                ("▲ ▼", "60 s"),
                ("Y", "Hide"),
                ("B", "Hide"),
            ]
        );
        assert_eq!(app.osd_hints(), osd::PLAYING_HINTS_WITH_INFO);

        let _ = app.handle(Action::ToggleInfo);
        assert_eq!(app.osd_hints(), osd::PLAYING_HINTS);
    }

    #[test]
    fn the_playing_osd_hints_show_after_a_seek_and_a_resume() {
        let mut app = playing_card(3, 0);
        let _ = app.handle(Action::Right);
        assert_eq!(app.osd_hints(), osd::PLAYING_HINTS);

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.osd_hints(), osd::PAUSED_HINTS);

        let _ = app.handle(Action::ToggleInfo);
        let _ = app.handle(Action::Confirm);
        assert!(!app.paused());
        assert_eq!(app.osd_hints(), osd::PLAYING_HINTS_WITH_INFO);
    }

    #[test]
    fn the_playing_osd_hints_go_when_it_hides_by_timeout_or_b() {
        let mut app = playing_card(3, 0);
        tick_at(&mut app, 1_000);
        let _ = app.handle(Action::Confirm);
        tick_at(&mut app, 6_000);
        assert!(!app.osd_visible());
        assert_eq!(app.osd_hints(), &[]);

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.osd_hints(), osd::PLAYING_HINTS);
        let _ = app.handle(Action::Back);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(app.osd_hints(), &[]);
    }

    #[test]
    fn snapshot_returns_snapshot_command_on_both_screens() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);
        assert_eq!(app.handle(Action::Snapshot), vec![Command::Snapshot]);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.card(), Some(0));

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.handle(Action::Snapshot), vec![Command::Snapshot]);
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn quit_returns_quit_command_on_both_screens() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);
        assert_eq!(app.handle(Action::Quit), vec![Command::Quit]);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.zone(), Some(Zone::Grid));

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.handle(Action::Quit), vec![Command::Quit]);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(playing_name(&app), Some("Show - 01.mkv"));
    }

    #[test]
    fn up_while_playing_seeks_60_forward() {
        let mut app = playing_card(3, 1);

        assert_eq!(app.handle(Action::Up), seek_showing_the_osd(60));
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn down_while_playing_seeks_60_back() {
        let mut app = playing_card(3, 1);

        assert_eq!(app.handle(Action::Down), seek_showing_the_osd(-60));
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn left_while_playing_seeks_10_back() {
        let mut app = playing_card(3, 1);

        assert_eq!(app.handle(Action::Left), seek_showing_the_osd(-10));
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn right_while_playing_seeks_10_forward() {
        let mut app = playing_card(3, 1);

        assert_eq!(app.handle(Action::Right), seek_showing_the_osd(10));
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn seeking_keeps_the_played_card_and_pause_state() {
        let mut app = playing_card(3, 1);
        let _ = press_pause(&mut app);

        for action in [Action::Up, Action::Down, Action::Left, Action::Right] {
            let _ = app.handle(action);
        }

        assert_eq!(playing_name(&app), Some("Show - 02.mkv"));
        assert!(app.paused());
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn stick_and_page_moves_while_playing_have_no_effect() {
        let mut app = playing_card(10, 1);

        for action in [
            Action::MoveUp,
            Action::MoveDown,
            Action::MoveLeft,
            Action::MoveRight,
            Action::PageUp,
            Action::PageDown,
        ] {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            assert_eq!(app.screen(), Screen::Playing, "{action:?}");
            assert_eq!(playing_name(&app), Some("Show - 02.mkv"), "{action:?}");
            assert_eq!(app.card(), Some(1), "{action:?}");
        }
    }

    fn tap_video_at(app: &mut App, millis: u64) -> Vec<Command> {
        app.handle(Action::TapVideo(Duration::from_millis(millis)))
    }

    #[test]
    fn tap_video_toggles_info_panel() {
        let mut app = playing_card(3, 0);

        assert_eq!(tap_video_at(&mut app, 1_000), Vec::new());
        assert!(app.info_visible());
        assert!(!app.paused());
    }

    #[test]
    fn double_tap_restores_panel_and_toggles_pause() {
        let mut app = playing_card(3, 0);

        let _ = tap_video_at(&mut app, 1_000);
        assert_eq!(tap_video_at(&mut app, 1_300), pause_lifting_to(100));
        assert!(!app.info_visible());
        assert!(app.paused());

        let _ = tap_video_at(&mut app, 2_000);
        assert_eq!(tap_video_at(&mut app, 2_100), resume());
        assert!(!app.info_visible());
        assert!(!app.paused());
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn tap_after_300_ms_toggles_panel_again() {
        let mut app = playing_card(3, 0);

        let _ = tap_video_at(&mut app, 1_000);
        assert_eq!(tap_video_at(&mut app, 1_301), Vec::new());
        assert!(!app.info_visible());
        assert!(!app.paused());
    }

    #[test]
    fn tap_after_double_tap_starts_a_new_tap() {
        let mut app = playing_card(3, 0);
        let _ = tap_video_at(&mut app, 1_000);
        let _ = tap_video_at(&mut app, 1_100);

        assert_eq!(tap_video_at(&mut app, 1_200), Vec::new());
        assert!(app.info_visible());
        assert!(app.paused());
    }

    #[test]
    fn tap_video_on_the_browse_screen_has_no_effect() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);

        assert_eq!(tap_video_at(&mut app, 1_000), Vec::new());
        assert_eq!(tap_video_at(&mut app, 1_100), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.card(), Some(0));
        assert!(!app.info_visible());
    }

    #[test]
    fn pending_tap_is_cleared_when_playback_starts() {
        let mut app = playing_card(3, 0);
        let _ = tap_video_at(&mut app, 1_000);
        let _ = app.handle(Action::Back);
        let _ = app.handle(Action::Confirm);

        assert_eq!(tap_video_at(&mut app, 1_100), Vec::new());
        assert!(app.info_visible());
        assert!(!app.paused());
    }

    fn tap_paused_glyph_at(app: &mut App, millis: u64) -> Vec<Command> {
        app.handle(Action::TapPausedGlyph(Duration::from_millis(millis)))
    }

    /// `playing_card(3, 0)` paused, with the info panel showing when `info_visible`.
    fn paused_with_info(info_visible: bool) -> App {
        let mut app = playing_card(3, 0);
        if info_visible {
            let _ = app.handle(Action::ToggleInfo);
        }
        let _ = press_pause(&mut app);
        assert!(app.paused());
        assert_eq!(app.info_visible(), info_visible);
        app
    }

    #[test]
    fn a_tap_on_the_paused_glyph_resumes_and_keeps_the_info_panel() {
        for info_visible in [false, true] {
            let mut app = paused_with_info(info_visible);

            assert_eq!(tap_paused_glyph_at(&mut app, 1_000), resume());
            assert!(!app.paused());
            assert!(app.osd_visible());
            assert!(!app.paused_osd_visible());
            assert_eq!(app.info_visible(), info_visible);
            assert_eq!(app.screen(), Screen::Playing);
        }
    }

    #[test]
    fn two_quick_taps_at_the_paused_glyph_leave_playback_playing() {
        for info_visible in [false, true] {
            let mut app = paused_with_info(info_visible);
            let _ = tap_paused_glyph_at(&mut app, 1_000);

            assert_eq!(tap_video_at(&mut app, 1_300), Vec::new());
            assert!(!app.paused());
            assert_eq!(app.info_visible(), info_visible);
        }
    }

    #[test]
    fn a_video_tap_301_ms_after_a_glyph_tap_starts_a_tap_as_usual() {
        let mut app = paused_with_info(false);
        let _ = tap_paused_glyph_at(&mut app, 1_000);

        assert_eq!(tap_video_at(&mut app, 1_301), Vec::new());
        assert!(app.info_visible());
        assert!(!app.paused());

        assert_eq!(tap_video_at(&mut app, 1_400), vec![Command::Pause(true)]);
        assert!(!app.info_visible());
        assert!(app.paused());
    }

    #[test]
    fn a_video_tap_ignored_after_a_glyph_tap_starts_no_double_tap() {
        let mut app = paused_with_info(false);
        let _ = tap_paused_glyph_at(&mut app, 1_000);
        let _ = tap_video_at(&mut app, 1_200);

        assert_eq!(tap_video_at(&mut app, 1_400), Vec::new());
        assert!(app.info_visible());
        assert!(!app.paused());
    }

    #[test]
    fn a_tap_on_the_paused_glyph_while_playing_has_no_effect() {
        let mut app = playing_card(3, 0);

        assert_eq!(tap_paused_glyph_at(&mut app, 1_000), Vec::new());
        assert!(!app.paused());
        assert!(!app.info_visible());

        assert_eq!(tap_video_at(&mut app, 1_100), Vec::new());
        assert!(app.info_visible());
    }

    #[test]
    fn the_glyph_tap_is_cleared_when_playback_starts() {
        let mut app = paused_with_info(false);
        let _ = tap_paused_glyph_at(&mut app, 1_000);
        let _ = app.handle(Action::Back);
        let _ = app.handle(Action::Back);
        assert_eq!(app.screen(), Screen::Browse);
        let _ = app.handle(Action::Confirm);

        assert_eq!(tap_video_at(&mut app, 1_100), Vec::new());
        assert!(app.info_visible());
        assert!(!app.paused());
    }

    #[test]
    fn a_tap_on_the_bottom_panel_has_no_effect() {
        for info_visible in [false, true] {
            let mut app = paused_with_info(info_visible);

            assert_eq!(app.handle(Action::TapBottomPanel), Vec::new());
            assert!(app.paused());
            assert!(app.osd_visible());
            assert_eq!(app.info_visible(), info_visible);

            let _ = app.handle(Action::Confirm);
            assert_eq!(app.handle(Action::TapBottomPanel), Vec::new());
            assert!(!app.paused());
            assert_eq!(app.info_visible(), info_visible);
        }
    }

    #[test]
    fn paused_glyph_and_bottom_panel_taps_on_the_browse_screen_have_no_effect() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);

        assert_eq!(tap_paused_glyph_at(&mut app, 1_000), Vec::new());
        assert_eq!(app.handle(Action::TapBottomPanel), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(0));
        assert!(!app.paused());
        assert!(!app.info_visible());
    }

    fn tick_at(app: &mut App, millis: u64) {
        let _ = app.tick(Duration::from_millis(millis));
    }

    /// `paused_with_info(info_visible)`, paused at 0 s, after its OSD hid at 300 s.
    fn idle_hidden(info_visible: bool) -> App {
        let mut app = paused_with_info(info_visible);
        tick_at(&mut app, 300_000);
        assert!(!app.osd_visible());
        app
    }

    #[test]
    fn the_paused_osd_shows_while_paused_until_the_idle_hide() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);
        assert!(!app.paused_osd_visible());

        let _ = app.handle(Action::Confirm);
        assert!(!app.paused_osd_visible());
        assert!(app.osd_visible());

        let _ = app.handle(Action::Confirm);
        assert!(app.paused_osd_visible());

        assert!(!idle_hidden(false).paused_osd_visible());
    }

    /// Every action that can reach playback, each a press, a stick move past the dead zone or a
    /// tap.
    const PLAYBACK_INPUTS: [Action; 22] = [
        Action::Up,
        Action::Down,
        Action::Left,
        Action::Right,
        Action::MoveUp,
        Action::MoveDown,
        Action::MoveLeft,
        Action::MoveRight,
        Action::PageUp,
        Action::PageDown,
        Action::Confirm,
        Action::ToggleInfo,
        Action::Snapshot,
        Action::ToggleWatched,
        Action::Back,
        Action::Quit,
        Action::TapVideo(Duration::from_secs(300)),
        Action::TapPausedGlyph(Duration::from_secs(300)),
        Action::TapSkipHint(Duration::from_secs(300)),
        Action::TapBottomPanel,
        Action::VolumeDown,
        Action::VolumeUp,
    ];

    #[test]
    fn the_paused_osd_hides_after_five_minutes_without_input() {
        let mut app = playing_card(3, 0);
        tick_at(&mut app, 10_000);
        let _ = press_pause(&mut app);
        assert!(app.osd_visible());

        tick_at(&mut app, 309_999);
        assert!(app.osd_visible());

        tick_at(&mut app, 310_000);
        assert!(!app.osd_visible());
        assert_eq!(app.osd_hints(), &[]);
        assert!(app.paused());
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn the_five_minutes_start_at_the_pause() {
        let mut app = playing_card(3, 0);
        tick_at(&mut app, 400_000);
        let _ = press_pause(&mut app);
        assert!(app.osd_visible());

        tick_at(&mut app, 699_999);
        assert!(app.osd_visible());

        tick_at(&mut app, 700_000);
        assert!(!app.osd_visible());
    }

    #[test]
    fn every_input_while_paused_starts_the_five_minutes_again() {
        let ending_the_pause = [
            Action::Confirm,
            Action::Back,
            Action::TapPausedGlyph(Duration::from_secs(300)),
        ];
        for action in PLAYBACK_INPUTS
            .into_iter()
            .filter(|action| !ending_the_pause.contains(action))
        {
            let mut app = paused_with_info(false);
            tick_at(&mut app, 200_000);
            let _ = app.handle(action);
            assert!(app.paused(), "{action:?}");

            tick_at(&mut app, 499_999);
            assert!(app.osd_visible(), "{action:?}");

            tick_at(&mut app, 500_000);
            assert!(!app.osd_visible(), "{action:?}");
        }
    }

    #[test]
    fn ticks_and_observed_changes_do_not_restart_the_five_minutes() {
        let mut app = paused_with_info(false);
        tick_at(&mut app, 200_000);
        app.set_position(Some(40.0));
        app.set_duration(Some(1440.0));
        app.set_tracks(osd::tests::japanese_tracks());
        tick_at(&mut app, 299_999);
        assert!(app.osd_visible());

        tick_at(&mut app, 300_000);
        assert!(!app.osd_visible());
    }

    /// `playing_card(3, 0)` with the subtitle lift at 83, showing the playing OSD from 1 s.
    fn showing_the_playing_osd() -> App {
        let mut app = playing_card(3, 0);
        let _ = app.set_subtitle_lift(83);
        tick_at(&mut app, 1_000);
        let _ = app.handle(Action::Confirm);
        assert!(app.osd_visible());
        app
    }

    #[test]
    fn playing_osd_shows_on_a_without_pausing_or_the_back_button_and_glyph() {
        let mut app = playing_card(3, 0);
        let _ = app.set_subtitle_lift(83);
        assert!(!app.osd_visible());

        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::SubtitlePosition(83)]
        );
        assert!(app.osd_visible());
        assert!(!app.paused_osd_visible());
        assert!(!app.paused());
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn playing_osd_pauses_on_the_second_a_and_keeps_the_bottom_panel() {
        let mut app = showing_the_playing_osd();

        assert_eq!(app.handle(Action::Confirm), vec![Command::Pause(true)]);
        assert!(app.paused());
        assert!(app.osd_visible());
        assert!(app.paused_osd_visible());
        assert_eq!(app.osd_hints(), osd::PAUSED_HINTS);
    }

    #[test]
    fn playing_osd_hides_5_s_after_the_a_and_not_before() {
        let mut app = showing_the_playing_osd();

        assert_eq!(app.tick(Duration::from_millis(5_999)), Vec::new());
        assert!(app.osd_visible());

        assert_eq!(
            app.tick(Duration::from_millis(6_000)),
            vec![usual_subtitles()]
        );
        assert!(!app.osd_visible());
        assert!(!app.paused());
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn playing_osd_shows_again_on_an_a_after_it_hid() {
        let mut app = showing_the_playing_osd();
        tick_at(&mut app, 6_000);

        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::SubtitlePosition(83)]
        );
        assert!(app.osd_visible());
        assert!(!app.paused());
    }

    #[test]
    fn playing_osd_starts_its_5_s_again_on_every_input() {
        let ending_the_playing_osd = [Action::Confirm, Action::Back, Action::Quit];
        for action in PLAYBACK_INPUTS
            .into_iter()
            .filter(|action| !ending_the_playing_osd.contains(action))
        {
            let mut app = showing_the_playing_osd();
            tick_at(&mut app, 3_000);
            let _ = app.handle(action);

            tick_at(&mut app, 7_999);
            assert!(app.osd_visible(), "{action:?}");
            assert!(!app.paused(), "{action:?}");

            tick_at(&mut app, 8_000);
            assert!(!app.osd_visible(), "{action:?}");
        }
    }

    #[test]
    fn playing_osd_keeps_its_5_s_through_ticks_and_observed_changes() {
        let mut app = showing_the_playing_osd();
        tick_at(&mut app, 2_000);
        app.set_position(Some(40.0));
        app.set_duration(Some(1440.0));
        app.set_tracks(osd::tests::japanese_tracks());
        let _ = app.set_subtitle_lift(70);
        tick_at(&mut app, 5_999);
        assert!(app.osd_visible());

        tick_at(&mut app, 6_000);
        assert!(!app.osd_visible());
    }

    #[test]
    fn playing_osd_shows_on_a_seek_and_hides_5_s_after_it() {
        for (action, seconds) in [
            (Action::Left, -10),
            (Action::Right, 10),
            (Action::Up, 60),
            (Action::Down, -60),
        ] {
            let mut app = playing_card(3, 0);
            let _ = app.set_subtitle_lift(83);
            tick_at(&mut app, 1_000);

            assert_eq!(
                app.handle(action),
                vec![Command::Seek(seconds), Command::SubtitlePosition(83)],
                "{action:?}"
            );
            assert!(app.osd_visible(), "{action:?}");
            assert!(!app.paused_osd_visible(), "{action:?}");
            assert!(!app.paused(), "{action:?}");

            tick_at(&mut app, 5_999);
            assert!(app.osd_visible(), "{action:?}");

            tick_at(&mut app, 6_000);
            assert!(!app.osd_visible(), "{action:?}");
        }
    }

    #[test]
    fn playing_osd_seeks_on_a_seek_while_it_shows() {
        let mut app = showing_the_playing_osd();

        assert_eq!(app.handle(Action::Right), vec![Command::Seek(10)]);
        assert!(app.osd_visible());
        assert!(!app.paused());
    }

    #[test]
    fn playing_osd_shows_on_a_resume_by_a_the_glyph_or_a_double_tap_and_hides_5_s_later() {
        let resumes: [&[Action]; 3] = [
            &[Action::Confirm],
            &[Action::TapPausedGlyph(Duration::from_millis(1_000))],
            &[
                Action::TapVideo(Duration::from_millis(1_000)),
                Action::TapVideo(Duration::from_millis(1_100)),
            ],
        ];
        for actions in resumes {
            let mut app = playing_card(3, 0);
            let _ = app.set_subtitle_lift(83);
            let _ = press_pause(&mut app);
            tick_at(&mut app, 1_000);

            let commands: Vec<Command> = actions
                .iter()
                .flat_map(|action| app.handle(*action))
                .collect();

            assert_eq!(commands, resume(), "{actions:?}");
            assert!(!app.paused(), "{actions:?}");
            assert!(app.osd_visible(), "{actions:?}");
            assert!(!app.paused_osd_visible(), "{actions:?}");

            assert_eq!(app.tick(Duration::from_millis(5_999)), Vec::new());
            assert_eq!(
                app.tick(Duration::from_millis(6_000)),
                vec![usual_subtitles()],
                "{actions:?}"
            );
            assert!(!app.osd_visible(), "{actions:?}");
        }
    }

    #[test]
    fn playing_osd_hides_on_b_and_playback_goes_on() {
        let mut app = showing_the_playing_osd();

        assert_eq!(app.handle(Action::Back), vec![usual_subtitles()]);
        assert!(!app.osd_visible());
        assert!(!app.paused());
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(playing_name(&app), Some("Show - 01.mkv"));
    }

    #[test]
    fn playing_osd_hidden_lets_b_leave_playback() {
        let mut never_shown = playing_card(3, 0);
        let mut timed_out = showing_the_playing_osd();
        tick_at(&mut timed_out, 6_000);
        let mut hidden_by_b = showing_the_playing_osd();
        let _ = hidden_by_b.handle(Action::Back);

        for app in [&mut never_shown, &mut timed_out, &mut hidden_by_b] {
            assert!(!app.osd_visible());
            assert_eq!(app.handle(Action::Back), vec![Command::Stop]);
            assert_eq!(app.screen(), Screen::Browse);
        }
    }

    #[test]
    fn playing_osd_lifts_the_subtitles_and_returns_them_when_it_hides() {
        let mut app = playing_card(3, 0);
        let _ = app.set_subtitle_lift(83);

        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::SubtitlePosition(83)]
        );
        assert_eq!(
            app.set_subtitle_lift(70),
            vec![Command::SubtitlePosition(70)]
        );
        assert_eq!(app.tick(Duration::from_secs(5)), vec![usual_subtitles()]);

        assert_eq!(
            app.handle(Action::Left),
            vec![Command::Seek(-10), Command::SubtitlePosition(70)]
        );
        assert_eq!(app.handle(Action::Back), vec![usual_subtitles()]);
    }

    #[test]
    fn playing_osd_gives_way_to_the_paused_osd_on_a_double_tap() {
        let mut app = showing_the_playing_osd();
        let _ = tap_video_at(&mut app, 2_000);

        assert_eq!(tap_video_at(&mut app, 2_100), vec![Command::Pause(true)]);
        assert!(app.paused());
        assert!(app.paused_osd_visible());
        assert!(!app.info_visible());
    }

    #[test]
    fn playing_osd_times_out_beside_the_info_panel_which_stays() {
        let mut app = showing_the_playing_osd();
        let _ = app.handle(Action::ToggleInfo);

        tick_at(&mut app, 6_000);
        assert!(!app.osd_visible());
        assert!(app.info_visible());
        assert!(!app.paused());
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn the_first_input_after_the_idle_hide_only_wakes_the_osd() {
        for info_visible in [false, true] {
            for action in PLAYBACK_INPUTS {
                let mut app = idle_hidden(info_visible);
                let _ = app.set_subtitle_lift(83);

                assert_eq!(
                    app.handle(action),
                    vec![Command::SubtitlePosition(83)],
                    "{action:?}"
                );
                assert!(app.osd_visible(), "{action:?}");
                assert!(app.paused(), "{action:?}");
                assert_eq!(app.screen(), Screen::Playing, "{action:?}");
                assert_eq!(app.info_visible(), info_visible, "{action:?}");
            }
        }
    }

    #[test]
    fn the_input_after_the_wake_acts_as_usual() {
        let acting = [
            (Action::Confirm, resume()),
            (Action::TapPausedGlyph(Duration::from_secs(301)), resume()),
            (Action::Back, vec![Command::Stop, usual_subtitles()]),
            (Action::Left, vec![Command::Seek(-10)]),
            (Action::Up, vec![Command::Seek(60)]),
            (Action::Snapshot, vec![Command::Snapshot]),
            (Action::Quit, vec![Command::Quit]),
        ];
        for (action, commands) in acting {
            let mut app = idle_hidden(false);
            let _ = app.handle(Action::TapBottomPanel);

            assert_eq!(app.handle(action), commands, "{action:?}");
        }
    }

    #[test]
    fn y_after_the_wake_toggles_the_info_panel() {
        let mut app = idle_hidden(false);
        let _ = app.handle(Action::ToggleInfo);
        assert!(!app.info_visible());

        let _ = app.handle(Action::ToggleInfo);
        assert!(app.info_visible());
    }

    #[test]
    fn a_tap_where_the_glyph_was_wakes_and_a_tap_on_the_glyph_then_resumes() {
        let mut app = idle_hidden(false);

        assert_eq!(tap_video_at(&mut app, 300_000), vec![usual_subtitles()]);
        assert!(app.osd_visible());
        assert!(app.paused());
        assert!(!app.info_visible());

        assert_eq!(tap_paused_glyph_at(&mut app, 300_100), resume());
        assert!(!app.paused());
    }

    #[test]
    fn a_waking_tap_on_the_video_starts_no_double_tap() {
        let mut app = idle_hidden(false);
        let _ = tap_video_at(&mut app, 300_000);

        assert_eq!(tap_video_at(&mut app, 300_100), Vec::new());
        assert!(app.info_visible());
        assert!(app.paused());
    }

    #[test]
    fn the_wake_starts_the_five_minutes_again() {
        let mut app = idle_hidden(false);
        tick_at(&mut app, 400_000);
        let _ = app.handle(Action::Left);

        tick_at(&mut app, 699_999);
        assert!(app.osd_visible());

        tick_at(&mut app, 700_000);
        assert!(!app.osd_visible());
    }

    #[test]
    fn the_info_panel_stays_through_the_idle_hide() {
        let app = idle_hidden(true);

        assert!(app.info_visible());
        assert_eq!(app.osd_hints(), &[]);
    }

    /// No input resumes while the OSD is hidden today; `toggle_pause` stands in for a later way.
    #[test]
    fn a_resume_while_the_osd_is_hidden_shows_the_playing_osd_and_the_next_pause_its_osd() {
        let mut app = idle_hidden(false);
        assert_eq!(app.toggle_pause(), vec![Command::Pause(false)]);
        assert!(app.osd_visible());
        assert!(!app.paused_osd_visible());

        assert_eq!(app.handle(Action::Confirm), vec![Command::Pause(true)]);
        assert!(app.paused_osd_visible());
    }

    #[test]
    fn pausing_lifts_the_subtitles_to_the_reported_position() {
        let mut app = browsing(3);
        let _ = app.set_subtitle_lift(83);
        let _ = app.handle(Action::Down);
        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::Play(
                PathBuf::from("/media/Show/Show - 01.mkv"),
                None
            )]
        );

        assert_eq!(press_pause(&mut app), osd_then_pause_lifting_to(83));

        let _ = app.handle(Action::Confirm);
        tick_at(&mut app, 5_000);
        assert!(!app.osd_visible());
        let _ = tap_video_at(&mut app, 6_000);
        assert_eq!(tap_video_at(&mut app, 6_100), pause_lifting_to(83));
    }

    #[test]
    fn the_subtitle_lift_is_capped_at_the_usual_position() {
        let mut app = playing_card(3, 0);
        let _ = app.set_subtitle_lift(150);

        assert_eq!(press_pause(&mut app), osd_then_pause_lifting_to(100));
    }

    #[test]
    fn a_new_subtitle_lift_is_kept_for_the_next_pause() {
        let mut app = playing_card(3, 0);
        let _ = app.set_subtitle_lift(83);
        let _ = press_pause(&mut app);

        let _ = app.set_subtitle_lift(70);
        assert_eq!(app.handle(Action::Confirm), resume());
        assert_eq!(app.tick(Duration::from_secs(5)), vec![usual_subtitles()]);
        assert_eq!(press_pause(&mut app), osd_then_pause_lifting_to(70));
    }

    #[test]
    fn a_new_subtitle_lift_while_paused_moves_the_subtitles() {
        let mut app = playing_card(3, 0);
        assert_eq!(app.set_subtitle_lift(83), Vec::new());

        let _ = press_pause(&mut app);
        assert_eq!(
            app.set_subtitle_lift(70),
            vec![Command::SubtitlePosition(70)]
        );
        assert_eq!(
            app.set_subtitle_lift(150),
            vec![usual_subtitles()],
            "capped at the usual position"
        );
    }

    #[test]
    fn an_unchanged_subtitle_lift_while_paused_moves_nothing() {
        let mut app = paused_with_info(false);
        assert_eq!(app.set_subtitle_lift(100), Vec::new());

        let _ = app.set_subtitle_lift(83);
        assert_eq!(app.set_subtitle_lift(83), Vec::new());

        assert_eq!(app.set_subtitle_lift(100), vec![usual_subtitles()]);
        assert_eq!(app.set_subtitle_lift(150), Vec::new());
    }

    #[test]
    fn a_new_subtitle_lift_while_the_osd_is_hidden_moves_the_subtitles_at_the_wake() {
        let mut app = idle_hidden(false);

        assert_eq!(app.set_subtitle_lift(83), Vec::new());
        assert_eq!(
            app.handle(Action::Left),
            vec![Command::SubtitlePosition(83)]
        );
    }

    #[test]
    fn a_new_subtitle_lift_on_the_browse_screen_moves_nothing() {
        let mut app = browsing(3);

        assert_eq!(app.set_subtitle_lift(83), Vec::new());
    }

    #[test]
    fn waking_the_osd_lifts_the_subtitles() {
        let mut app = idle_hidden(false);
        let _ = app.set_subtitle_lift(83);

        assert_eq!(
            app.handle(Action::Left),
            vec![Command::SubtitlePosition(83)]
        );
    }

    #[test]
    fn the_idle_hide_returns_the_subtitles_to_their_usual_place() {
        let mut app = paused_with_info(false);
        let _ = app.set_subtitle_lift(83);

        assert_eq!(app.tick(Duration::from_millis(299_999)), Vec::new());
        assert_eq!(
            app.tick(Duration::from_millis(300_000)),
            vec![usual_subtitles()]
        );
        assert_eq!(app.tick(Duration::from_millis(300_008)), Vec::new());
    }

    #[test]
    fn back_while_paused_returns_the_subtitles_to_their_usual_place() {
        let mut app = playing_card(3, 0);
        let _ = app.set_subtitle_lift(83);
        let _ = press_pause(&mut app);

        assert_eq!(
            app.handle(Action::Back),
            vec![Command::Stop, usual_subtitles()]
        );
    }

    #[test]
    fn input_that_keeps_the_paused_osd_leaves_the_subtitles_in_place() {
        let keeping = [
            (Action::Left, vec![Command::Seek(-10)]),
            (Action::Right, vec![Command::Seek(10)]),
            (Action::Up, vec![Command::Seek(60)]),
            (Action::Down, vec![Command::Seek(-60)]),
            (Action::ToggleInfo, Vec::new()),
            (Action::TapVideo(Duration::from_millis(1_000)), Vec::new()),
            (Action::TapBottomPanel, Vec::new()),
            (Action::Snapshot, vec![Command::Snapshot]),
            (Action::Quit, vec![Command::Quit]),
        ];
        for (action, commands) in keeping {
            let mut app = paused_with_info(false);
            let _ = app.set_subtitle_lift(83);

            assert_eq!(app.handle(action), commands, "{action:?}");
            assert!(app.osd_visible(), "{action:?}");
        }
    }

    /// A 2:1 picture in a 1280×800 window: 80 px bars above and below.
    fn two_to_one_picture() -> frame::Margins {
        frame::Margins {
            width: 1280,
            height: 800,
            top: 80,
            bottom: 80,
            left: 0,
            right: 0,
        }
    }

    /// A 16:9 picture in a 1280×800 window: 40 px bars above and below.
    fn sixteen_to_nine_picture() -> frame::Margins {
        frame::Margins {
            top: 40,
            bottom: 40,
            ..two_to_one_picture()
        }
    }

    /// The places for `two_to_one_picture`: it is too short for both panels, so the frame sits on
    /// the window, and only the Back button moves clear of the picture's top.
    fn two_to_one_places() -> frame::Places {
        frame::Places {
            back_x: 40.0,
            back_y: 12.0,
            volume_centre: 640.0,
            info_right: 1240.0,
            info_top: 40.0,
            panel_left: 40.0,
            panel_right: 1240.0,
            panel_bottom: 760.0,
        }
    }

    fn window_places() -> frame::Places {
        frame::Places {
            back_y: 40.0,
            ..two_to_one_places()
        }
    }

    fn with_two_to_one_picture(mut app: App) -> App {
        app.set_overlay_sizes(frame::tests::sizes_1280_by_800());
        app.set_picture(Some(two_to_one_picture()));
        app
    }

    #[test]
    fn overlay_places_ignore_which_overlays_show() {
        let mut app = with_two_to_one_picture(playing_card(3, 0));
        let mut seen = vec![("playing", app.overlay_places())];

        let _ = app.handle(Action::Confirm);
        seen.push(("playing OSD", app.overlay_places()));
        let _ = app.handle(Action::Confirm);
        seen.push(("paused", app.overlay_places()));
        let _ = app.handle(Action::VolumeDown);
        assert!(app.volume_pill().is_some());
        seen.push(("paused with the volume pill", app.overlay_places()));
        let _ = app.handle(Action::ToggleInfo);
        seen.push(("paused with info", app.overlay_places()));
        tick_at(&mut app, 300_000);
        assert!(!app.osd_visible());
        seen.push(("idle-hidden with info", app.overlay_places()));
        let _ = app.handle(Action::Left);
        let _ = app.handle(Action::Confirm);
        seen.push(("resumed with info", app.overlay_places()));
        tick_at(&mut app, 305_000);
        assert!(!app.paused() && !app.osd_visible() && app.info_visible());
        seen.push(("info alone", app.overlay_places()));

        for (state, places) in seen {
            assert_eq!(places, two_to_one_places(), "{state}");
        }
    }

    #[test]
    fn overlay_places_follow_a_new_picture_while_paused() {
        let mut app = with_two_to_one_picture(paused_with_info(true));
        assert_eq!(app.overlay_places(), two_to_one_places());

        app.set_picture(Some(sixteen_to_nine_picture()));
        assert_eq!(
            app.overlay_places(),
            frame::Places {
                back_y: 60.0,
                info_top: 60.0,
                panel_bottom: 740.0,
                ..two_to_one_places()
            }
        );
        assert_eq!(
            app.picture(),
            frame::Rect {
                left: 0.0,
                top: 40.0,
                right: 1280.0,
                bottom: 760.0,
            }
        );

        app.set_picture(None);
        assert_eq!(app.overlay_places(), window_places());
        assert!(app.osd_visible());
    }

    #[test]
    fn overlay_places_keep_the_last_picture_in_the_next_playback() {
        let mut app = with_two_to_one_picture(playing_card(3, 0));

        assert_eq!(app.handle(Action::Back), vec![Command::Stop]);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.overlay_places(), two_to_one_places());

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(app.overlay_places(), two_to_one_places());

        let _ = app.playback_ended();
        let _ = app.handle(Action::Confirm);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(app.overlay_places(), two_to_one_places());
    }

    #[test]
    fn overlay_places_sit_on_the_window_until_a_picture_is_reported() {
        let mut app = playing_card(3, 0);
        app.set_overlay_sizes(frame::tests::sizes_1280_by_800());

        assert_eq!(app.overlay_places(), window_places());
        assert_eq!(
            app.picture(),
            frame::Rect {
                left: 0.0,
                top: 0.0,
                right: 1280.0,
                bottom: 800.0,
            }
        );
    }

    #[test]
    fn end_of_an_episode_focuses_the_next_card() {
        let mut app = playing_card(5, 1);

        assert_eq!(app.playback_ended(), vec![Command::Stop]);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.playing(), None);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(2));
        assert_eq!(app.error(), None);
    }

    #[test]
    fn end_of_last_episode_keeps_its_card_focused() {
        let mut app = playing_card(3, 2);

        assert_eq!(app.playback_ended(), vec![Command::Stop]);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(2));
    }

    #[test]
    fn failed_file_shows_error_and_keeps_its_card_focused() {
        let mut app = playing_card(5, 1);

        assert_eq!(
            app.playback_failed("unsupported codec"),
            vec![Command::Stop]
        );
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.playing(), None);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(1));
        assert_eq!(
            app.error(),
            Some("Could not play Show - 02.mkv: unsupported codec")
        );
    }

    #[test]
    fn error_stays_on_the_browse_screen_until_next_playback_starts() {
        let mut app = playing_card(5, 1);
        let _ = app.playback_failed("unsupported codec");

        let _ = app.handle(Action::Down);
        assert_eq!(
            app.error(),
            Some("Could not play Show - 02.mkv: unsupported codec")
        );

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(app.error(), None);
    }

    #[test]
    fn playback_ended_on_the_browse_screen_has_no_effect() {
        let mut app = browsing(5);
        let _ = app.handle(Action::Down);

        assert_eq!(app.playback_ended(), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn playback_failed_on_the_browse_screen_has_no_effect() {
        let mut app = browsing(5);
        let _ = app.handle(Action::Down);

        assert_eq!(app.playback_failed("unsupported codec"), Vec::new());
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.card(), Some(0));
        assert_eq!(app.error(), None);
    }

    #[test]
    fn scanning_shows_message_without_focus() {
        let app = App::new(Path::new("/media"), None);

        assert_eq!(app.message().as_deref(), Some("Scanning /media…"));
        assert_eq!(app.zone(), None);
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn finished_scan_shows_no_message() {
        let mut app = App::new(Path::new("/media"), None);

        app.finish_scan(vec![video("A.mkv"), video("B.mkv")]);

        assert_eq!(app.message(), None);
    }

    #[test]
    fn empty_scan_shows_no_videos_message() {
        let mut app = App::new(Path::new("/media"), None);

        app.finish_scan(Vec::new());

        assert_eq!(
            app.message().as_deref(),
            Some("No videos were found in /media"),
        );
        assert_eq!(app.zone(), None);
    }

    fn in_home(folder: &str, home: &str) -> App {
        App::new(Path::new(folder), Some(Path::new(home)))
    }

    #[test]
    fn header_shows_home_as_tilde_and_the_series_count() {
        let mut app = in_home("/home/me/Videos", "/home/me");
        app.finish_scan(vec![
            Video::new(
                Path::new("/home/me/Videos"),
                PathBuf::from("/home/me/Videos/A.mkv"),
                0,
            ),
            Video::new(
                Path::new("/home/me/Videos"),
                PathBuf::from("/home/me/Videos/B/B - 01.mkv"),
                0,
            ),
        ]);

        assert_eq!(app.header_folder(), "~/Videos");
        assert_eq!(app.header_count().as_deref(), Some(" · 2 series"));
    }

    #[test]
    fn header_shows_only_the_folder_while_scanning() {
        let app = in_home("/home/me/Videos", "/home/me");

        assert_eq!(app.header_folder(), "~/Videos");
        assert_eq!(app.header_count(), None);
    }

    #[test]
    fn header_counts_no_series_after_an_empty_scan() {
        let mut app = App::new(Path::new("/media"), None);

        app.finish_scan(Vec::new());

        assert_eq!(app.header_folder(), "/media");
        assert_eq!(app.header_count().as_deref(), Some(" · 0 series"));
    }

    #[test]
    fn home_itself_shows_as_tilde() {
        assert_eq!(in_home("/home/me", "/home/me").header_folder(), "~");
        assert_eq!(in_home("/home/me/", "/home/me").header_folder(), "~");
    }

    #[test]
    fn root_as_home_keeps_the_folder() {
        assert_eq!(in_home("/media", "/").header_folder(), "/media");
    }

    #[test]
    fn a_relative_or_empty_home_keeps_the_folder() {
        assert_eq!(in_home("/media", "").header_folder(), "/media");
        assert_eq!(in_home("me/media", "me").header_folder(), "me/media");
    }

    #[test]
    fn a_folder_outside_home_keeps_its_path() {
        assert_eq!(
            in_home("/home/mel/Videos", "/home/me").header_folder(),
            "/home/mel/Videos"
        );
        assert_eq!(in_home("/media", "/home/me").header_folder(), "/media");
    }

    #[test]
    fn messages_show_home_as_tilde() {
        let mut app = in_home("/home/me/Videos", "/home/me");
        assert_eq!(app.message().as_deref(), Some("Scanning ~/Videos…"));

        app.finish_scan(Vec::new());

        assert_eq!(
            app.message().as_deref(),
            Some("No videos were found in ~/Videos"),
        );
    }

    #[test]
    fn scanning_has_no_shows() {
        let app = App::new(Path::new("/media"), None);

        assert_eq!(app.shows(), None);
    }

    #[test]
    fn empty_scan_has_no_series() {
        let mut app = App::new(Path::new("/media"), None);

        app.finish_scan(Vec::new());

        assert_eq!(app.shows(), Some(&Shows::default()));
    }

    fn sized_video(path: &str, size: u64) -> Video {
        Video::new(Path::new("/media"), PathBuf::from(path), size)
    }

    /// An episode's title, overline, meta line and video index.
    type EpisodeLabels<'a> = (&'a str, Option<&'a str>, &'a str, usize);

    #[test]
    fn finished_scan_groups_the_videos() {
        let mut app = App::new(Path::new("/media"), None);

        app.finish_scan(vec![
            sized_video("/media/Gantz/Season 2/Gantz - 01.mkv", 1536),
            sized_video("/media/a.mkv", 512),
            sized_video("/media/Gantz/Season 1/Gantz S01E02.mkv", 2048),
            sized_video("/media/Gantz/Special.mkv", 0),
        ]);

        let shows = app.shows().unwrap();
        let series: Vec<(&str, &str, &str, usize)> = shows
            .series
            .iter()
            .map(|series| {
                (
                    series.name.as_str(),
                    series.meta.as_str(),
                    series.short_meta.as_str(),
                    series.tint,
                )
            })
            .collect();
        let gantz_episodes: Vec<(&str, Vec<EpisodeLabels>)> = shows.series[1]
            .seasons
            .iter()
            .map(|season| {
                let episodes = season
                    .episodes
                    .iter()
                    .map(|episode| {
                        (
                            episode.title.as_str(),
                            episode.overline.as_deref(),
                            episode.meta.as_str(),
                            episode.video,
                        )
                    })
                    .collect();
                (season.name.as_str(), episodes)
            })
            .collect();

        assert_eq!(
            series,
            [
                ("a", "1 episode", "1 episode", 4),
                ("Gantz", "3 seasons · 3 episodes", "3 seasons", 7),
            ]
        );
        assert_eq!(
            gantz_episodes,
            [
                ("Episodes", vec![("Special", None, "0 B", 3)]),
                ("Season 1", vec![("Episode 2", Some("EP 02"), "2.0 KB", 2)]),
                ("Season 2", vec![("Episode 1", Some("EP 01"), "1.5 KB", 0)]),
            ]
        );
    }

    #[test]
    fn playing_episode_locates_the_played_video() {
        let paths = ["/media/Show/b.mkv", "/media/Movie.mkv", "/media/Show/a.mkv"];
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(paths.iter().map(|path| sized_video(path, 0)).collect());
        let _ = app.handle(Action::Right);
        let _ = app.handle(Action::Down);
        assert_eq!(app.playing_episode(), None);

        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::Play(PathBuf::from(paths[2]), None)]
        );
        assert_eq!(
            app.playing_episode(),
            Some(EpisodeAt {
                series: 1,
                season: 0,
                episode: 0,
            })
        );

        let _ = app.playback_ended();
        assert_eq!(app.playing_episode(), None);
        assert_eq!(
            app.handle(Action::Confirm),
            vec![Command::Play(PathBuf::from(paths[0]), None)]
        );
        assert_eq!(
            app.playing_episode(),
            Some(EpisodeAt {
                series: 1,
                season: 0,
                episode: 1,
            })
        );
    }

    /// Plays the first episode of the first season of the first series in a library of `paths`.
    fn playing_first_episode(paths: &[&str]) -> App {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(paths.iter().map(|path| sized_video(path, 0)).collect());
        let _ = app.handle(Action::Down);
        if app.zone() == Some(Zone::Seasons) {
            let _ = app.handle(Action::Down);
        }
        let _ = app.handle(Action::Confirm);
        assert_eq!(app.screen(), Screen::Playing);
        app
    }

    fn heading(series: Option<&str>, title: &str) -> Heading {
        Heading {
            series: series.map(str::to_owned),
            title: Some(title.to_owned()),
        }
    }

    #[test]
    fn the_heading_shows_the_series_and_season_over_the_episode_title() {
        let app = playing_first_episode(&[
            "/media/Frieren/Season 1/Frieren - 01.mkv",
            "/media/Frieren/Season 2/Frieren - 29.mkv",
        ]);

        assert_eq!(
            app.heading(),
            heading(Some("Frieren · Season 1"), "Episode 1")
        );
    }

    #[test]
    fn the_heading_of_a_lone_episodes_season_shows_the_series_alone() {
        let app = playing_card(3, 1);

        assert_eq!(app.heading(), heading(Some("Show"), "Episode 2"));
    }

    #[test]
    fn the_heading_names_an_episodes_season_beside_other_seasons() {
        let app = playing_first_episode(&[
            "/media/Show/Show - 01.mkv",
            "/media/Show/Season 1/Show - 02.mkv",
        ]);

        assert_eq!(app.heading(), heading(Some("Show · Episodes"), "Episode 1"));
    }

    #[test]
    fn the_heading_names_a_lone_season_folder() {
        let app = playing_first_episode(&["/media/Show/Season 1/Show - 01.mkv"]);

        assert_eq!(app.heading(), heading(Some("Show · Season 1"), "Episode 1"));
    }

    #[test]
    fn the_heading_leaves_the_series_out_when_it_equals_the_episode_title() {
        let in_a_season = playing_first_episode(&["/media/Show/Season 1/Show.mkv"]);
        let in_the_media_folder = playing_first_episode(&["/media/Movie.mkv"]);

        assert_eq!(in_a_season.heading(), heading(None, "Show"));
        assert_eq!(in_the_media_folder.heading(), heading(None, "Movie"));
    }

    #[test]
    fn no_heading_shows_outside_playback() {
        let mut app = playing_card(3, 0);
        let _ = app.handle(Action::Back);

        assert_eq!(app.heading(), Heading::default());
        assert_eq!(browsing(3).heading(), Heading::default());
    }

    fn times(app: &App) -> (String, Option<String>) {
        let scrubber = app.scrubber();
        (scrubber.position, scrubber.remaining)
    }

    fn shown(position: &str, remaining: Option<&str>) -> (String, Option<String>) {
        (position.to_owned(), remaining.map(str::to_owned))
    }

    #[test]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "debt: a named helper that narrows f64 to f32 and says how it rounds"
    )]
    fn the_times_follow_the_position_observed_after_a_seek_while_paused() {
        let mut app = playing_card(3, 0);
        app.set_duration(Some(1440.0));
        app.set_position(Some(30.0));
        let _ = press_pause(&mut app);
        assert_eq!(times(&app), shown("0:30", Some("−23:30")));

        assert_eq!(app.handle(Action::Right), vec![Command::Seek(10)]);
        assert_eq!(times(&app), shown("0:30", Some("−23:30")));

        app.set_position(Some(40.0));
        assert!(app.paused());
        assert_eq!(times(&app), shown("0:40", Some("−23:20")));
        assert_eq!(app.scrubber().progress, Some((40.0_f64 / 1440.0) as f32));
    }

    #[test]
    fn the_remaining_time_shows_once_the_duration_is_observed() {
        let mut app = playing_card(3, 0);
        let _ = press_pause(&mut app);
        app.set_position(Some(30.0));
        assert_eq!(times(&app), shown("0:30", None));

        app.set_duration(Some(1440.0));
        assert_eq!(times(&app), shown("0:30", Some("−23:30")));

        app.set_duration(None);
        assert_eq!(times(&app), shown("0:30", None));
    }

    #[test]
    fn the_chips_appear_when_the_tracks_arrive_during_a_pause() {
        let mut app = playing_card(3, 0);
        let _ = press_pause(&mut app);
        let _ = app.handle(Action::Right);
        assert_eq!(app.chips(), Chips::default());
        assert_eq!(app.tracks(), None);

        app.set_tracks(osd::tests::japanese_tracks());

        assert_eq!(app.tracks(), Some(&osd::tests::japanese_tracks()));
        assert_eq!(
            app.chips(),
            Chips {
                audio: Some("Japanese".to_owned()),
                subtitles: Some("English · Full Subtitles".to_owned()),
            }
        );
        assert!(app.paused());
    }

    #[test]
    fn times_and_tracks_observed_outside_playback_are_dropped() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);
        app.set_position(Some(30.0));
        app.set_duration(Some(1440.0));
        app.set_tracks(osd::tests::japanese_tracks());
        assert_eq!(app.tracks(), None);

        let _ = app.handle(Action::Confirm);

        assert_eq!(times(&app), shown("0:00", None));
        assert_eq!(app.tracks(), None);
        assert_eq!(app.chips(), Chips::default());
    }

    #[test]
    fn a_new_playback_starts_without_the_last_times_or_tracks() {
        let mut app = playing_card(3, 0);
        app.set_position(Some(30.0));
        app.set_duration(Some(1440.0));
        app.set_tracks(osd::tests::japanese_tracks());

        let _ = app.handle(Action::Back);
        let _ = app.handle(Action::Confirm);

        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(times(&app), shown("0:00", None));
        assert_eq!(app.tracks(), None);
        assert_eq!(app.chips(), Chips::default());
    }

    #[test]
    fn volume_starts_at_100_and_takes_the_kept_level_capped_at_100() {
        let mut app = browsing(3);
        assert_eq!(app.volume(), 100);

        app.set_volume(70);
        assert_eq!(app.volume(), 70);

        app.set_volume(250);
        assert_eq!(app.volume(), 100);
    }

    #[test]
    fn volume_steps_by_5_while_playing_or_paused_and_shows_no_osd() {
        let mut playing = playing_card(3, 0);
        let mut paused = paused_with_info(false);
        for app in [&mut playing, &mut paused] {
            let osd_visible = app.osd_visible();
            app.set_volume(70);

            assert_eq!(app.handle(Action::VolumeDown), vec![Command::Volume(65)]);
            assert_eq!(app.volume(), 65);
            assert_eq!(app.handle(Action::VolumeUp), vec![Command::Volume(70)]);
            assert_eq!(app.handle(Action::VolumeUp), vec![Command::Volume(75)]);
            assert_eq!(app.volume(), 75);
            assert_eq!(app.osd_visible(), osd_visible);
            assert_eq!(app.screen(), Screen::Playing);
        }
        assert!(!playing.paused());
        assert!(paused.paused());
    }

    #[test]
    fn volume_stops_at_0_and_at_100_without_a_command() {
        let mut app = playing_card(3, 0);

        assert_eq!(app.handle(Action::VolumeUp), Vec::new());
        assert_eq!(app.volume(), 100);

        app.set_volume(3);
        assert_eq!(app.handle(Action::VolumeDown), vec![Command::Volume(0)]);
        assert_eq!(app.handle(Action::VolumeDown), Vec::new());
        assert_eq!(app.volume(), 0);

        app.set_volume(98);
        assert_eq!(app.handle(Action::VolumeUp), vec![Command::Volume(100)]);
        assert_eq!(app.volume(), 100);
    }

    #[test]
    fn volume_has_no_effect_while_browsing() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);
        app.set_volume(70);

        for action in [Action::VolumeDown, Action::VolumeUp] {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            assert_eq!(app.volume(), 70, "{action:?}");
            assert_eq!(app.zone(), Some(Zone::Grid), "{action:?}");
            assert_eq!(app.card(), Some(0), "{action:?}");
            assert_eq!(app.screen(), Screen::Browse, "{action:?}");
        }
    }

    #[test]
    fn volume_is_kept_through_playbacks() {
        let mut app = playing_card(3, 0);
        let _ = app.handle(Action::VolumeDown);
        let _ = app.handle(Action::Back);
        let _ = app.handle(Action::Confirm);

        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(app.volume(), 95);
        assert_eq!(app.handle(Action::VolumeDown), vec![Command::Volume(90)]);
    }

    #[test]
    fn volume_press_after_the_idle_hide_only_wakes_the_osd() {
        for action in [Action::VolumeDown, Action::VolumeUp] {
            let mut app = idle_hidden(false);
            app.set_volume(70);
            let _ = app.set_subtitle_lift(83);

            assert_eq!(
                app.handle(action),
                vec![Command::SubtitlePosition(83)],
                "{action:?}"
            );
            assert_eq!(app.volume(), 70, "{action:?}");
            assert!(app.osd_visible(), "{action:?}");
        }

        let mut app = idle_hidden(false);
        app.set_volume(70);
        let _ = app.handle(Action::VolumeUp);
        assert_eq!(app.handle(Action::VolumeUp), vec![Command::Volume(75)]);
    }

    #[test]
    fn volume_pill_shows_the_level_for_1_5_s_from_the_last_press() {
        let mut playing = playing_card(3, 0);
        let mut paused = paused_with_info(false);
        for app in [&mut playing, &mut paused] {
            assert_eq!(app.volume_pill(), None);
            tick_at(app, 1_000);
            let _ = app.handle(Action::VolumeDown);
            assert_eq!(app.volume_pill().as_deref(), Some("95 %"));

            tick_at(app, 2_000);
            let _ = app.handle(Action::VolumeDown);
            assert_eq!(app.volume_pill().as_deref(), Some("90 %"));

            tick_at(app, 3_499);
            assert_eq!(app.volume_pill().as_deref(), Some("90 %"));

            tick_at(app, 3_500);
            assert_eq!(app.volume_pill(), None);
        }
        assert!(paused.paused_osd_visible());
    }

    #[test]
    fn volume_pill_shows_at_0_and_at_100_where_the_press_changes_nothing() {
        for (level, action, text) in [
            (0, Action::VolumeDown, "0 %"),
            (100, Action::VolumeUp, "100 %"),
        ] {
            let mut app = playing_card(3, 0);
            app.set_volume(level);

            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            assert_eq!(app.volume_pill().as_deref(), Some(text), "{action:?}");
        }
    }

    #[test]
    fn volume_pill_never_shows_on_the_browse_screen() {
        let mut app = browsing(3);
        let _ = app.handle(Action::Down);
        for action in [Action::VolumeDown, Action::VolumeUp] {
            let _ = app.handle(action);
            assert_eq!(app.volume_pill(), None, "{action:?}");
        }

        let mut app = playing_card(3, 0);
        let _ = app.handle(Action::VolumeDown);
        let _ = app.handle(Action::Back);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.volume_pill(), None);

        let _ = app.handle(Action::Confirm);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(app.volume_pill(), None);
    }

    #[test]
    fn volume_pill_does_not_show_at_a_wake() {
        for action in [Action::VolumeDown, Action::VolumeUp] {
            let mut app = idle_hidden(false);
            app.set_volume(70);

            let _ = app.handle(action);
            assert_eq!(app.volume_pill(), None, "{action:?}");

            let _ = app.handle(action);
            assert!(app.volume_pill().is_some(), "{action:?}");
        }
    }

    #[test]
    fn volume_pill_shows_alone_when_no_osd_shows() {
        for (action, level) in [(Action::VolumeDown, 65), (Action::VolumeUp, 75)] {
            let mut app = playing_card(3, 0);
            app.set_volume(70);

            assert_eq!(
                app.handle(action),
                vec![Command::Volume(level)],
                "{action:?}"
            );
            assert!(app.volume_pill().is_some(), "{action:?}");
            assert!(!app.osd_visible(), "{action:?}");
            assert!(!app.paused_osd_visible(), "{action:?}");
            assert_eq!(app.osd_hints(), &[], "{action:?}");
        }
    }

    #[test]
    fn volume_pill_press_restarts_the_playing_osds_5_s() {
        let mut app = showing_the_playing_osd();
        tick_at(&mut app, 3_000);
        let _ = app.handle(Action::VolumeDown);
        assert_eq!(app.volume_pill().as_deref(), Some("95 %"));
        assert!(app.osd_visible());

        tick_at(&mut app, 4_500);
        assert_eq!(app.volume_pill(), None);
        assert!(app.osd_visible());

        tick_at(&mut app, 7_999);
        assert!(app.osd_visible());

        tick_at(&mut app, 8_000);
        assert!(!app.osd_visible());
    }

    #[test]
    fn action_name_is_the_variant_name() {
        let actions = [
            Action::Up,
            Action::Down,
            Action::Left,
            Action::Right,
            Action::MoveUp,
            Action::MoveDown,
            Action::MoveLeft,
            Action::MoveRight,
            Action::PageUp,
            Action::PageDown,
            Action::Confirm,
            Action::ToggleInfo,
            Action::Snapshot,
            Action::ToggleWatched,
            Action::Back,
            Action::Quit,
            Action::TapTile(1),
            Action::TapSeason(2),
            Action::TapCard(3, 4),
            Action::LongPressCard(5, 6),
            Action::TapSeriesName,
            Action::ScrollTiles(-1),
            Action::ScrollGrid(2),
            Action::TilesDragEnded,
            Action::GridDragEnded,
            Action::TapVideo(Duration::from_millis(5)),
            Action::TapPausedGlyph(Duration::from_millis(6)),
            Action::TapSkipHint(Duration::from_millis(7)),
            Action::TapBottomPanel,
            Action::TapCancelQuit,
            Action::TapQuit,
            Action::VolumeDown,
            Action::VolumeUp,
        ];

        for action in actions {
            let debug = format!("{action:?}");
            let variant = debug.split('(').next().unwrap();
            assert_eq!(action.name(), variant);
        }
    }
}
