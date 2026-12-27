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
    /// The position in seconds just before the Left that started the replay, where it ends.
    mark: f64,
}

impl Replay {
    /// The `replay` line of a start, `action` `on`, or an end, `action` `off`, with `sub` the
    /// subtitle track that plays after it.
    fn line(&self, action: &str, reason: &str, sub: Option<&Track>, position: f64) -> Command {
        Command::Report(ReportLine {
            label: "replay",
            fields: vec![
                ("action", action.to_owned()),
                ("reason", reason.to_owned()),
                ("sub", diag::playing_id(sub)),
                ("mark", format!("{:.2}", self.mark)),
                ("position", format!("{position:.2}")),
            ],
        })
    }
}

impl PlayedTracks {
    /// Starts a replay with its mark at `position`, unless one is on, full subtitles show or the
    /// file has no English full subtitles.
    fn start_replay(&mut self, position: f64) -> Vec<Command> {
        if self.replay.is_some() || self.playing.shows_full_subtitles() {
            return Vec::new();
        }
        let Some(track) = self.playing.replay_track().cloned() else {
            return Vec::new();
        };
        let switch = Command::Subtitles(Some(track.id));
        self.playing.sub = Some(track);
        let replay = Replay { mark: position };
        let line = replay.line("on", "left", self.playing.sub.as_ref(), position);
        self.replay = Some(replay);
        vec![switch, line]
    }
}

impl App {
    /// Starts a replay before a Left's seek when `specs/027-chapter-seeks.md`, FR-10 holds: the
    /// switch to its subtitle track, then its `on` line.
    ///
    /// Gives nothing before mpv reports a position or the file's tracks, and keeps a replay that
    /// is on with its mark.
    pub(super) fn start_replay(&mut self) -> Vec<Command> {
        let Some(playback) = &mut self.playback else {
            return Vec::new();
        };
        match (playback.position, &mut playback.tracks) {
            (Some(position), Some(tracks)) => tracks.start_replay(position),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{Action, App, Command, IDLE_HIDE};
    use crate::diag::{Report, lines_after_flush};
    use crate::shows::ReportLine;
    use crate::test_support::{playing_card, track};
    use crate::tracks::{Rule, Track, TrackKind, TracksPlaying};

    fn sub(id: i64, lang: &str) -> Track {
        track(id, TrackKind::Sub, Some(lang))
    }

    fn forced(track: Track) -> Track {
        Track {
            forced: true,
            ..track
        }
    }

    fn titled(title: &str, track: Track) -> Track {
        Track {
            title: Some(title.to_owned()),
            ..track
        }
    }

    fn external(track: Track) -> Track {
        Track {
            external: true,
            ..track
        }
    }

    /// A file of 24 minutes at 300 s, playing audio tagged `audio` and `sub`, with the subtitle
    /// tracks `subs`.
    fn playing_heard(audio: Option<&str>, sub: Option<Track>, subs: Vec<Track>) -> App {
        let mut app = playing_card(3, 0);
        app.set_duration(Some(1440.0));
        app.set_position(Some(300.0));
        app.set_tracks(TracksPlaying {
            rule: Rule::Defaults,
            audio: Some(track(1, TrackKind::Audio, audio)),
            sub,
            subs,
        });
        app
    }

    /// `playing_heard` with English audio.
    fn playing_with(sub: Option<Track>, subs: Vec<Track>) -> App {
        playing_heard(Some("eng"), sub, subs)
    }

    fn playing_sub(app: &App) -> Option<i64> {
        app.tracks()?.sub.as_ref().map(|track| track.id)
    }

    fn mark(app: &App) -> Option<f64> {
        let replay = app.playback.as_ref()?.tracks.as_ref()?.replay.as_ref()?;
        Some(replay.mark)
    }

    fn on_line(sub: &str, mark: &str) -> Command {
        Command::Report(ReportLine {
            label: "replay",
            fields: vec![
                ("action", "on".to_owned()),
                ("reason", "left".to_owned()),
                ("sub", sub.to_owned()),
                ("mark", mark.to_owned()),
                ("position", mark.to_owned()),
            ],
        })
    }

    #[test]
    fn a_left_without_subtitles_turns_the_english_full_track_on_before_its_seek() {
        let mut app = playing_with(None, vec![sub(3, "eng")]);

        assert_eq!(
            app.handle(Action::Left),
            [
                Command::Subtitles(Some(3)),
                on_line("3", "300.00"),
                Command::Seek(-10),
            ]
        );
        assert_eq!(playing_sub(&app), Some(3));
        assert_eq!(app.chips().subtitles.as_deref(), Some("English"));
        assert_eq!(mark(&app), Some(300.0));
        assert!(!app.osd_visible());
    }

    #[test]
    fn a_left_starts_a_replay_whatever_the_audio_language() {
        for audio in [Some("jpn"), None] {
            let mut app = playing_heard(audio, None, vec![sub(3, "eng")]);

            let commands = app.handle(Action::Left);

            assert_eq!(
                commands.first(),
                Some(&Command::Subtitles(Some(3))),
                "{audio:?}"
            );
        }
    }

    #[test]
    fn a_second_left_during_a_replay_seeks_and_keeps_its_mark() {
        let mut app = playing_with(None, vec![sub(3, "eng")]);
        let _ = app.handle(Action::Left);
        app.set_position(Some(295.0));

        assert_eq!(app.handle(Action::Left), [Command::Seek(-10)]);
        assert_eq!(mark(&app), Some(300.0));
        assert_eq!(playing_sub(&app), Some(3));
    }

    #[test]
    fn a_left_with_only_a_forced_track_showing_starts_a_replay_with_the_full_track() {
        let showing = forced(sub(2, "eng"));
        let mut app = playing_with(Some(showing.clone()), vec![showing, sub(3, "eng")]);

        let commands = app.handle(Action::Left);

        assert_eq!(commands.first(), Some(&Command::Subtitles(Some(3))));
        assert_eq!(playing_sub(&app), Some(3));
        assert_eq!(mark(&app), Some(300.0));
    }

    #[test]
    fn a_left_with_full_subtitles_showing_starts_no_replay() {
        for showing in [sub(2, "eng"), sub(2, "fre")] {
            let mut app = playing_with(Some(showing.clone()), vec![showing, sub(3, "eng")]);

            assert_eq!(app.handle(Action::Left), [Command::Seek(-10)]);
            assert_eq!(playing_sub(&app), Some(2));
            assert_eq!(mark(&app), None);
        }
    }

    #[test]
    fn a_left_starts_no_replay_without_english_full_subtitles() {
        let files = [
            vec![
                forced(sub(2, "eng")),
                titled("Signs & Songs", sub(3, "eng")),
            ],
            vec![sub(2, "fre"), sub(3, "ger")],
            Vec::new(),
        ];

        for subs in files {
            let mut app = playing_with(None, subs.clone());

            assert_eq!(app.handle(Action::Left), [Command::Seek(-10)], "{subs:?}");
            assert_eq!(playing_sub(&app), None, "{subs:?}");
            assert_eq!(mark(&app), None, "{subs:?}");
        }
    }

    #[test]
    fn a_left_starts_no_replay_before_mpv_reports_a_position() {
        let mut app = playing_with(None, vec![sub(3, "eng")]);
        app.set_position(None);

        assert_eq!(app.handle(Action::Left), [Command::Seek(-10)]);
        assert_eq!(playing_sub(&app), None);
    }

    #[test]
    fn a_left_starts_no_replay_before_mpv_reports_the_tracks() {
        let mut app = playing_card(3, 0);
        app.set_position(Some(300.0));

        assert_eq!(app.handle(Action::Left), [Command::Seek(-10)]);
        assert_eq!(app.tracks(), None);
    }

    #[test]
    fn the_replay_shows_the_external_then_plain_english_full_track() {
        let subs = vec![
            sub(2, "eng"),
            external(titled("SDH", sub(3, "eng"))),
            external(sub(4, "eng")),
            external(sub(5, "fre")),
        ];
        let mut app = playing_with(None, subs);

        let commands = app.handle(Action::Left);

        assert_eq!(commands.first(), Some(&Command::Subtitles(Some(4))));
        assert_eq!(playing_sub(&app), Some(4));
    }

    #[test]
    fn a_left_while_paused_starts_a_replay() {
        let mut app = playing_with(None, vec![sub(3, "eng")]);
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        assert!(app.paused());

        let commands = app.handle(Action::Left);

        assert_eq!(commands.first(), Some(&Command::Subtitles(Some(3))));
        assert!(app.paused_osd_visible());
    }

    #[test]
    fn a_left_that_only_wakes_the_paused_osd_starts_no_replay() {
        let mut app = playing_with(None, vec![sub(3, "eng")]);
        let _ = app.handle(Action::Confirm);
        let _ = app.handle(Action::Confirm);
        let _ = app.tick(IDLE_HIDE);
        assert!(app.paused() && !app.paused_osd_visible());

        let waking = app.handle(Action::Left);
        assert!(
            !waking
                .iter()
                .any(|command| matches!(command, Command::Subtitles(_) | Command::Seek(_))),
            "{waking:?}"
        );
        assert_eq!(mark(&app), None);

        let commands = app.handle(Action::Left);
        assert_eq!(commands.first(), Some(&Command::Subtitles(Some(3))));
    }

    #[test]
    fn the_on_line_reads_every_key_in_the_report() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(folder.path()));
        let mut app = playing_with(None, vec![sub(3, "eng")]);
        app.set_position(Some(4.256));
        for command in app.handle(Action::Left) {
            if let Command::Report(line) = command {
                report.line(line.label, &line.fields);
            }
        }

        let lines = lines_after_flush(&report, folder.path());

        let replay_lines: Vec<&str> = lines
            .iter()
            .filter_map(|line| line.split_once("  ").map(|(_, line)| line))
            .filter(|line| line.starts_with("replay:"))
            .collect();
        assert_eq!(
            replay_lines,
            ["replay: action=on reason=left sub=3 mark=4.26 position=4.26"]
        );
    }
}
