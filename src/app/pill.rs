//! The volume in the application state, and the pill at the overlay frame's top that a volume
//! press or a seek shows.

use std::time::Duration;

use super::{App, Command, osd};
use crate::{tracks, volume};

/// How long the pill shows after the last press that showed it.
pub(super) const PILL_TIME: Duration = Duration::from_millis(1500);

/// What the pill shows: the volume after a volume press, the step after a seek, or where a
/// chapter move lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PillKind {
    Volume,
    /// The seconds the seek moved, negative for a seek back.
    Step(i32),
    /// The name of the chapter a chapter move lands on, or its time before the first chapter.
    Name(String),
}

/// The seek pill of `specs/027-chapter-seeks.md`, FR-13, while it shows after a seek.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeekPill {
    /// The step and the position, such as `−10 s · 12:34`, or a chapter's name, such as
    /// `Part B`.
    pub text: String,
    /// For a step, the step, then the widest position of the file's time format with each digit
    /// a 4, Inter's widest figure, such as `−10 s · 44:44`: the width the pill keeps while the
    /// position changes (`specs/027-chapter-seeks.md`, FR-21). Empty for a name, which never
    /// changes.
    pub room: String,
    /// Whether the subtitles icon comes before `text`: for a step while a replay is on.
    pub subtitles: bool,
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

    /// The seek pill while it shows: the seek's step and the counted position, where the last
    /// seek under way lands or else the latest from mpv, as the scrubber gives it, or the name
    /// that a chapter move lands on.
    #[must_use]
    pub fn seek_pill(&self) -> Option<SeekPill> {
        match &self.playback.as_ref()?.pill.as_ref()?.kind {
            PillKind::Volume => None,
            PillKind::Step(seconds) => Some(self.step_pill(*seconds)),
            PillKind::Name(name) => Some(SeekPill {
                text: name.clone(),
                room: String::new(),
                subtitles: false,
            }),
        }
    }

    fn step_pill(&self, seconds: i32) -> SeekPill {
        let sign = if seconds < 0 {
            osd::REMAINING_SIGN
        } else {
            '+'
        };
        let step = format!(
            "{sign}{} s{}",
            seconds.unsigned_abs(),
            tracks::PART_SEPARATOR
        );
        let duration = self
            .playback
            .as_ref()
            .and_then(|playback| playback.duration);
        let position = osd::scrubber(self.counted_position(), duration).position;
        let room = format!("{step}{}", widest_position(&position));
        SeekPill {
            text: format!("{step}{position}"),
            room,
            subtitles: self.replay_is_on(),
        }
    }

    /// Whether a position shows: in the bottom panel's scrubber, or in a step pill.
    #[must_use]
    pub fn shows_position(&self) -> bool {
        self.osd_visible()
            || self
                .playback
                .as_ref()
                .and_then(|playback| playback.pill.as_ref())
                .is_some_and(|pill| matches!(pill.kind, PillKind::Step(_)))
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

/// The widest position of the time format of `position` (`specs/006-playback-overlays.md`,
/// FR-7), each digit a 4: `44:44` for `m:ss`, and for `h:mm:ss` as many hour digits as
/// `position` holds, such as `4:44:44`.
fn widest_position(position: &str) -> String {
    match position.rsplitn(3, ':').nth(2) {
        Some(hours) => format!("{}:44:44", "4".repeat(hours.chars().count())),
        None => "44:44".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crate::app::{Action, App};
    use crate::test_support::{chapters_of, playing_card, track};
    use crate::tracks::{Rule, TrackKind, TracksPlaying};

    /// A playing file of `duration` seconds after `action` seeks and mpv reports `position`.
    fn sought(action: Action, duration: f64, position: Option<f64>) -> App {
        let mut app = playing_card(3, 0);
        app.set_duration(Some(duration));
        app.set_position(Some(764.0));
        let _ = app.handle(action);
        app.set_position(position);
        app
    }

    fn seek_pill_text(app: &App) -> Option<String> {
        app.seek_pill().map(|pill| pill.text)
    }

    fn shows_subtitles_icon(app: &App) -> bool {
        app.seek_pill().expect("a seek pill").subtitles
    }

    /// A file of 24 minutes with chapters, at 300 s with no subtitles showing and an English
    /// track that a Left turns on for a replay.
    fn playing_with_english_subtitles() -> App {
        let mut app = playing_card(3, 0);
        app.set_duration(Some(1440.0));
        app.set_chapters(chapters_of(&[("Part A", 0.0), ("Part B", 600.0)]));
        app.set_position(Some(300.0));
        app.set_tracks(TracksPlaying {
            rule: Rule::Defaults,
            audio: Some(track(1, TrackKind::Audio, Some("jpn"))),
            sub: None,
            subs: vec![track(3, TrackKind::Sub, Some("eng"))],
        });
        app
    }

    #[test]
    fn a_seek_back_gives_the_seek_pill_its_minus_step_and_position() {
        let app = sought(Action::Left, 1440.0, Some(754.0));

        assert_eq!(
            seek_pill_text(&app).as_deref(),
            Some("\u{2212}10 s · 12:34")
        );
    }

    #[test]
    fn a_seek_forward_gives_the_seek_pill_its_plus_step_and_position() {
        let app = sought(Action::Up, 1440.0, Some(814.0));

        assert_eq!(seek_pill_text(&app).as_deref(), Some("+60 s · 13:34"));
    }

    #[test]
    fn the_seek_pill_reads_0_00_while_the_position_is_unknown() {
        let mut app = playing_card(3, 0);
        app.set_duration(Some(1440.0));

        let _ = app.handle(Action::Right);

        assert_eq!(seek_pill_text(&app).as_deref(), Some("+10 s · 0:00"));
    }

    #[test]
    fn the_seek_pill_gives_hours_in_a_file_of_an_hour() {
        let app = sought(Action::Down, 3600.0, Some(704.0));

        assert_eq!(
            seek_pill_text(&app).as_deref(),
            Some("\u{2212}60 s · 0:11:44")
        );
    }

    #[test]
    fn the_seek_pill_follows_the_latest_position() {
        let mut app = sought(Action::Left, 1440.0, Some(754.0));
        assert_eq!(
            seek_pill_text(&app).as_deref(),
            Some("\u{2212}10 s · 12:34")
        );

        app.set_position(Some(755.0));
        assert_eq!(
            seek_pill_text(&app).as_deref(),
            Some("\u{2212}10 s · 12:35")
        );
    }

    #[test]
    fn the_step_pill_reads_the_landing_until_mpv_reports_it() {
        let mut app = playing_card(3, 0);
        app.set_duration(Some(1440.0));
        app.set_chapters(chapters_of(&[
            ("Prologue", 0.0),
            ("Part A", 90.0),
            ("Part B", 780.0),
        ]));
        assert!(app.has_chapters());
        app.set_position(Some(700.0));
        let _ = app.handle(Action::Down);

        let _ = app.handle(Action::Left);
        assert_eq!(
            seek_pill_text(&app).as_deref(),
            Some("\u{2212}10 s · 1:20"),
            "before any report"
        );

        app.set_position(Some(82.0));
        assert_eq!(
            seek_pill_text(&app).as_deref(),
            Some("\u{2212}10 s · 1:22"),
            "after a report of 82 s"
        );
    }

    #[test]
    fn the_seek_pill_goes_after_its_time() {
        let mut app = playing_card(3, 0);
        let _ = app.tick(Duration::from_secs(1));
        let _ = app.handle(Action::Left);

        let _ = app.tick(Duration::from_millis(2_499));
        assert!(app.seek_pill().is_some());
        let _ = app.tick(Duration::from_millis(2_500));
        assert_eq!(app.seek_pill(), None);
    }

    #[test]
    fn a_volume_press_hides_the_seek_pill() {
        let mut app = sought(Action::Right, 1440.0, Some(774.0));
        assert!(app.seek_pill().is_some());

        let _ = app.handle(Action::VolumeUp);
        assert_eq!(app.seek_pill(), None);
        assert!(app.volume_pill().is_some());
    }

    #[test]
    fn the_room_of_the_seek_pill_holds_its_step_and_the_widest_position_of_its_format() {
        let mut near_the_start = playing_card(3, 0);
        near_the_start.set_duration(Some(1440.0));
        near_the_start.set_position(Some(15.0));
        let _ = near_the_start.handle(Action::Left);
        let mut duration_unknown = playing_card(3, 0);
        duration_unknown.set_position(Some(3_590.0));
        let _ = duration_unknown.handle(Action::Right);
        let mut past_ten_hours = playing_card(3, 0);
        past_ten_hours.set_duration(Some(40_000.0));
        past_ten_hours.set_position(Some(36_000.0));
        let _ = past_ten_hours.handle(Action::Right);
        let rooms = [
            (
                sought(Action::Left, 1440.0, Some(754.0)),
                "\u{2212}10 s · 44:44",
            ),
            (near_the_start, "\u{2212}10 s · 44:44"),
            (
                sought(Action::Down, 3600.0, Some(754.0)),
                "\u{2212}60 s · 4:44:44",
            ),
            (duration_unknown, "+10 s · 4:44:44"),
            (past_ten_hours, "+10 s · 44:44:44"),
        ];

        for (app, room) in rooms {
            let pill = app.seek_pill().expect("a seek pill");
            assert_eq!(pill.room, room, "the room of {}", pill.text);
        }
    }

    #[test]
    fn a_position_shows_while_a_step_pill_shows_and_not_after_it() {
        let mut app = playing_card(3, 0);
        let _ = app.tick(Duration::from_secs(1));
        assert!(!app.shows_position(), "playing with no OSD and no pill");

        let _ = app.handle(Action::Right);
        assert!(!app.osd_visible());
        assert!(app.shows_position(), "a step pill");

        let _ = app.tick(Duration::from_millis(2_500));
        assert!(!app.shows_position(), "after the step pill's time");
    }

    #[test]
    fn a_volume_pill_shows_no_position() {
        let mut app = playing_card(3, 0);
        let _ = app.handle(Action::VolumeUp);

        assert!(app.volume_pill().is_some());
        assert!(!app.shows_position());
    }

    #[test]
    fn a_position_shows_with_the_playing_and_the_paused_osd() {
        let mut app = playing_card(3, 0);
        let _ = app.handle(Action::Confirm);
        assert!(app.osd_visible() && !app.paused_osd_visible());
        assert!(app.shows_position(), "the playing OSD");

        let _ = app.handle(Action::Confirm);
        assert!(app.paused_osd_visible());
        assert!(app.shows_position(), "the paused OSD");
    }

    #[test]
    fn a_left_that_starts_a_replay_puts_the_subtitles_icon_in_its_step_pill() {
        let mut app = playing_with_english_subtitles();

        let _ = app.handle(Action::Left);

        assert!(app.replay_is_on());
        assert!(shows_subtitles_icon(&app));
    }

    #[test]
    fn a_step_pill_without_a_replay_holds_no_subtitles_icon() {
        for action in [Action::Left, Action::Right] {
            let mut app = playing_card(3, 0);
            app.set_position(Some(300.0));

            let _ = app.handle(action);

            assert!(!app.replay_is_on(), "{action:?}");
            assert!(!shows_subtitles_icon(&app), "{action:?}");
        }
    }

    #[test]
    fn a_right_short_of_the_mark_drops_the_subtitles_icon_from_its_step_pill() {
        let mut app = playing_with_english_subtitles();
        let _ = app.handle(Action::Left);
        let _ = app.handle(Action::Left);

        let _ = app.handle(Action::Right);

        assert!(!app.replay_is_on(), "a Right to 290 s, short of the mark");
        assert_eq!(seek_pill_text(&app).as_deref(), Some("+10 s · 4:50"));
        assert!(!shows_subtitles_icon(&app));
    }

    #[test]
    fn the_end_of_a_replay_takes_the_subtitles_icon_from_the_step_pill() {
        let mut app = playing_with_english_subtitles();
        let _ = app.handle(Action::Left);
        assert!(shows_subtitles_icon(&app));

        let _ = app.handle(Action::Right);

        assert!(!app.replay_is_on(), "a Right to 300 s, the mark");
        assert!(!shows_subtitles_icon(&app));
    }

    #[test]
    fn the_step_pill_drops_the_subtitles_icon_when_the_replay_ends_at_its_mark() {
        let mut app = playing_with_english_subtitles();
        let _ = app.handle(Action::Left);
        app.set_position(Some(290.0));
        let _ = app.tick(Duration::from_millis(500));
        assert!(shows_subtitles_icon(&app));

        app.set_position(Some(300.0));
        let _ = app.tick(Duration::from_millis(1_000));

        assert!(!app.replay_is_on());
        assert!(!shows_subtitles_icon(&app));
    }

    #[test]
    fn a_name_pill_holds_no_subtitles_icon() {
        let mut app = playing_with_english_subtitles();
        let _ = app.handle(Action::Left);

        let _ = app.handle(Action::Up);

        assert_eq!(seek_pill_text(&app).as_deref(), Some("Part B"));
        assert!(!shows_subtitles_icon(&app));
    }

    #[test]
    fn no_seek_pill_shows_before_a_seek_or_after_a_volume_press_alone() {
        let mut app = playing_card(3, 0);
        assert_eq!(app.seek_pill(), None);

        let _ = app.handle(Action::VolumeDown);
        assert_eq!(app.seek_pill(), None);
    }
}
