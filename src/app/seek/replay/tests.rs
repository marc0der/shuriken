use std::time::Duration;

use crate::app::{Action, App, Command, IDLE_HIDE};
use crate::shows::ReportLine;
use crate::test_support::{chapters_of, playing_card, report_lines, track};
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

/// Where the last seek under way of the playback lands.
fn landing(app: &App) -> Option<f64> {
    app.playback.as_ref()?.seeks.landing()
}

fn replay_line(action: &str, reason: &str, sub: &str, mark: &str, position: &str) -> Command {
    Command::Report(ReportLine {
        label: "replay",
        fields: vec![
            ("action", action.to_owned()),
            ("reason", reason.to_owned()),
            ("sub", sub.to_owned()),
            ("mark", mark.to_owned()),
            ("position", position.to_owned()),
        ],
        quoted: &[],
    })
}

fn on_line(sub: &str, mark: &str) -> Command {
    replay_line("on", "left", sub, mark, mark)
}

fn off_line(reason: &str, sub: &str, position: &str) -> Command {
    replay_line("off", reason, sub, "300.00", position)
}

/// The switches of track and `replay` lines of a tick at `millis` with playback at `position`.
fn ticked(app: &mut App, millis: u64, position: f64) -> Vec<Command> {
    app.set_position(Some(position));
    app.tick(Duration::from_millis(millis))
        .into_iter()
        .filter(|command| match command {
            Command::Subtitles(_) => true,
            Command::Report(line) => line.label == "replay",
            _ => false,
        })
        .collect()
}

/// `playing_with(sub, subs)` in a replay that a Left at 300 s started, now at 295 s.
fn replaying(sub: Option<Track>, subs: Vec<Track>) -> App {
    let mut app = playing_with(sub, subs);
    let _ = app.handle(Action::Left);
    assert_eq!(mark(&app), Some(300.0));
    app.set_position(Some(295.0));
    app
}

/// The `replay` lines among `commands`.
fn replay_lines(commands: &[Command]) -> Vec<&Command> {
    commands
        .iter()
        .filter(|command| matches!(command, Command::Report(line) if line.label == "replay"))
        .collect()
}

fn switches(commands: &[Command]) -> Vec<&Command> {
    commands
        .iter()
        .filter(|command| matches!(command, Command::Subtitles(_)))
        .collect()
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
fn a_second_left_seeks_and_keeps_the_mark_of_the_replay() {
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
fn up_and_down_without_chapters_end_a_replay_before_their_60_s_seek() {
    for (action, step) in [(Action::Up, 60), (Action::Down, -60)] {
        let mut app = replaying(None, vec![sub(3, "eng")]);

        assert_eq!(
            app.handle(action),
            [
                Command::Subtitles(None),
                off_line("chapter", "no", "295.00"),
                Command::Seek(step),
            ],
            "{action:?}"
        );
        assert_eq!(playing_sub(&app), None, "{action:?}");
        assert_eq!(app.chips().subtitles, None, "{action:?}");
        assert_eq!(mark(&app), None, "{action:?}");
    }
}

#[test]
fn up_and_down_with_chapters_end_a_replay_before_their_chapter_move() {
    let chapters = chapters_of(&[("Part A", 0.0), ("Part B", 600.0), ("Part C", 1200.0)]);
    for (action, target) in [(Action::Up, 600), (Action::Down, 0)] {
        let mut app = replaying(None, vec![sub(3, "eng")]);
        app.set_chapters(chapters.clone());
        assert!(app.has_chapters());

        let commands = app.handle(action);

        assert_eq!(
            commands[..3],
            [
                Command::Subtitles(None),
                off_line("chapter", "no", "295.00"),
                Command::SeekTo(Duration::from_secs(target)),
            ],
            "{action:?}"
        );
        assert_eq!(mark(&app), None, "{action:?}");
    }
}

#[test]
fn an_up_in_the_last_chapter_that_does_not_seek_still_ends_the_replay() {
    let chapters = chapters_of(&[("Part A", 0.0), ("Part B", 100.0), ("Part C", 200.0)]);
    let mut app = replaying(None, vec![sub(3, "eng")]);
    app.set_chapters(chapters);
    app.set_duration(Some(1000.0));
    assert!(app.has_chapters());

    let commands = app.handle(Action::Up);

    assert_eq!(
        commands[..2],
        [
            Command::Subtitles(None),
            off_line("chapter", "no", "295.00")
        ]
    );
    assert!(
        !commands
            .iter()
            .any(|command| matches!(command, Command::SeekTo(_) | Command::Seek(_))),
        "{commands:?}"
    );
    assert_eq!(mark(&app), None);
}

#[test]
fn the_forced_track_that_showed_comes_back_when_the_replay_ends() {
    let showing = forced(sub(2, "eng"));
    let mut app = replaying(Some(showing.clone()), vec![showing, sub(3, "eng")]);
    assert_eq!(playing_sub(&app), Some(3));

    let commands = app.handle(Action::Down);

    assert_eq!(
        commands[..2],
        [
            Command::Subtitles(Some(2)),
            off_line("chapter", "2", "295.00")
        ]
    );
    assert_eq!(playing_sub(&app), Some(2));
}

#[test]
fn each_stop_of_the_file_ends_the_replay_with_its_off_line_alone() {
    type Stop = fn(&mut App) -> Vec<Command>;
    let stops: [(&str, Stop); 5] = [
        ("back", |app| app.handle(Action::Back)),
        ("quit", |app| app.handle(Action::Quit)),
        ("end", App::playback_ended),
        ("failure", |app| app.playback_failed("decoder lost")),
        ("session end", App::end_session),
    ];

    for (name, stop) in stops {
        let showing = forced(sub(2, "eng"));
        let mut app = replaying(Some(showing.clone()), vec![showing, sub(3, "eng")]);
        let _ = app.playback_started();

        let commands = stop(&mut app);

        assert_eq!(
            replay_lines(&commands),
            [&off_line("stop", "2", "295.00")],
            "{name}"
        );
        assert_eq!(switches(&commands), Vec::<&Command>::new(), "{name}");
        let at = |wanted: &Command| {
            commands
                .iter()
                .position(|command| command == wanted)
                .unwrap_or_else(|| panic!("{name}: {wanted:?} in {commands:?}"))
        };
        assert!(
            at(&off_line("stop", "2", "295.00")) < at(&Command::SaveProgress),
            "{name}: {commands:?}"
        );
    }
}

#[test]
fn a_stop_recorded_by_quit_leaves_no_replay_for_the_end_of_the_session() {
    let mut app = replaying(None, vec![sub(3, "eng")]);
    let _ = app.playback_started();
    let _ = app.handle(Action::Quit);

    assert_eq!(replay_lines(&app.end_session()), Vec::<&Command>::new());
}

#[test]
fn a_stop_before_the_first_frame_still_ends_the_replay() {
    let mut app = replaying(None, vec![sub(3, "eng")]);

    let commands = app.handle(Action::Back);

    assert_eq!(replay_lines(&commands), [&off_line("stop", "no", "295.00")]);
    assert!(!commands.contains(&Command::SaveProgress), "{commands:?}");
}

#[test]
fn the_restart_of_a_file_resumed_past_its_end_ends_the_replay_first() {
    let mut app = replaying(None, vec![sub(3, "eng")]);
    if let Some(playback) = &mut app.playback {
        playback.resumed_from = Some(2_000);
    }

    let commands = app.playback_ended();

    assert_eq!(
        commands[..2],
        [off_line("stop", "no", "295.00"), Command::SaveProgress]
    );
    assert!(
        matches!(commands.get(2), Some(Command::Play(_, None))),
        "{commands:?}"
    );
    assert_eq!(mark(&app), None);
}

#[test]
fn a_left_after_the_end_of_a_replay_starts_a_new_one() {
    let mut app = replaying(None, vec![sub(3, "eng")]);
    let _ = app.handle(Action::Up);
    app.set_position(Some(400.0));
    let _ = app.tick(Duration::from_secs(2));
    assert_eq!(landing(&app), None);

    assert_eq!(
        app.handle(Action::Left),
        [
            Command::Subtitles(Some(3)),
            on_line("3", "400.00"),
            Command::Seek(-10),
        ]
    );
    assert_eq!(mark(&app), Some(400.0));
}

/// `playing_with(None, [an English full track])` with chapters at 0, 90 and 780 s.
fn playing_chapters() -> App {
    let mut app = playing_with(None, vec![sub(3, "eng")]);
    app.set_chapters(chapters_of(&[
        ("Prologue", 0.0),
        ("Part A", 90.0),
        ("Part B", 780.0),
    ]));
    assert!(app.has_chapters());
    app
}

#[test]
fn a_left_marks_where_the_seek_under_way_lands() {
    let mut down = playing_chapters();
    down.set_position(Some(700.0));
    let _ = down.handle(Action::Down);
    assert_eq!(landing(&down), Some(90.0));

    let commands = down.handle(Action::Left);

    assert_eq!(
        report_lines("replay", commands.iter().cloned()),
        ["replay: action=on reason=left sub=3 mark=90.00 position=700.00"]
    );
    assert_eq!(commands.last(), Some(&Command::Seek(-10)));
    assert_eq!(mark(&down), Some(90.0));
    assert_eq!(landing(&down), Some(80.0));
    assert_eq!(ticked(&mut down, 100, 90.0), []);
    assert_eq!(mark(&down), Some(90.0));
    assert_eq!(playing_sub(&down), Some(3));

    let mut right = playing_with(None, vec![sub(3, "eng")]);
    let _ = right.handle(Action::Right);
    let _ = right.handle(Action::Left);
    assert_eq!(mark(&right), Some(310.0));
    assert_eq!(landing(&right), Some(300.0));
}

#[test]
fn a_left_marks_the_reported_position_once_the_seek_landed() {
    let mut reported = playing_chapters();
    reported.set_position(Some(30.0));
    let _ = reported.handle(Action::Up);
    assert_eq!(landing(&reported), Some(90.0));
    reported.set_position(Some(90.0));
    reported.set_position(Some(91.4));
    assert_eq!(landing(&reported), None);
    let _ = reported.handle(Action::Left);
    assert_eq!(mark(&reported), Some(91.4));

    let mut expired = playing_with(None, vec![sub(3, "eng")]);
    let _ = expired.handle(Action::Right);
    assert_eq!(ticked(&mut expired, 1_999, 300.0), []);
    assert_eq!(landing(&expired), Some(310.0));
    assert_eq!(ticked(&mut expired, 2_000, 300.0), []);
    assert_eq!(landing(&expired), None);
    let _ = expired.handle(Action::Left);
    assert_eq!(mark(&expired), Some(300.0));
}

#[test]
fn an_up_without_a_replay_switches_no_track() {
    let mut app = playing_with(None, vec![sub(3, "eng")]);

    assert_eq!(app.handle(Action::Up), [Command::Seek(60)]);
    assert_eq!(playing_sub(&app), None);
}

#[test]
fn the_on_line_reads_every_key_in_the_report() {
    let mut app = playing_with(None, vec![sub(3, "eng")]);
    app.set_position(Some(4.256));

    let replay_lines = report_lines("replay", app.handle(Action::Left));

    assert_eq!(
        replay_lines,
        ["replay: action=on reason=left sub=3 mark=4.26 position=4.26"]
    );
}

#[test]
fn the_off_line_reads_every_key_in_the_report_and_an_unknown_position() {
    let mut chapter = replaying(None, vec![sub(3, "eng")]);
    let mut stop = replaying(None, vec![sub(3, "eng")]);
    stop.set_position(None);
    let commands = [chapter.handle(Action::Down), stop.handle(Action::Back)];

    let replay_lines = report_lines("replay", commands.into_iter().flatten());

    assert_eq!(
        replay_lines,
        [
            "replay: action=off reason=chapter sub=no mark=300.00 position=295.00",
            "replay: action=off reason=stop sub=no mark=300.00 position=unknown",
        ]
    );
}

#[test]
fn playing_to_the_mark_ends_the_replay_and_brings_back_the_track() {
    let showing = forced(sub(2, "eng"));
    let mut app = replaying(Some(showing.clone()), vec![showing, sub(3, "eng")]);

    assert_eq!(ticked(&mut app, 100, 290.0), []);
    assert_eq!(landing(&app), None);
    assert_eq!(ticked(&mut app, 4_900, 299.99), []);
    assert_eq!(
        ticked(&mut app, 5_000, 300.0),
        [Command::Subtitles(Some(2)), off_line("mark", "2", "300.00")]
    );
    assert_eq!(playing_sub(&app), Some(2));
    assert_eq!(mark(&app), None);
    assert_eq!(ticked(&mut app, 5_100, 300.1), []);
}

#[test]
fn the_replay_waits_for_its_seek_to_land_before_it_watches_for_the_mark() {
    let mut app = playing_with(None, vec![sub(3, "eng")]);
    let _ = app.handle(Action::Left);
    assert_eq!(landing(&app), Some(290.0));

    for (millis, position) in [(500, 300.0), (1_000, 300.2), (1_900, 300.3)] {
        assert_eq!(ticked(&mut app, millis, position), [], "{millis} ms");
    }
    assert_eq!(mark(&app), Some(300.0));
    assert_eq!(ticked(&mut app, 1_950, 290.0), []);
    assert_eq!(landing(&app), None);
    assert_eq!(ticked(&mut app, 2_500, 299.0), []);
    assert_eq!(
        ticked(&mut app, 3_500, 300.0),
        [Command::Subtitles(None), off_line("mark", "no", "300.00")]
    );
}

#[test]
fn a_tick_gives_pill_gone_after_the_replay_line() {
    let mut app = playing_with(None, vec![sub(3, "eng")]);
    let _ = app.handle(Action::Left);
    assert_eq!(ticked(&mut app, 100, 290.0), []);
    assert!(
        !app.tick(Duration::from_millis(1_499))
            .contains(&Command::PillGone)
    );

    app.set_position(Some(300.0));
    let commands = app.tick(Duration::from_millis(1_500));

    assert!(
        commands.ends_with(&[off_line("mark", "no", "300.00"), Command::PillGone]),
        "{commands:?}"
    );
}

#[test]
fn a_seek_that_never_gets_before_the_mark_counts_as_landed_2_s_after_the_left() {
    let mut app = playing_with(None, vec![sub(3, "eng")]);
    assert_eq!(ticked(&mut app, 10_000, 0.0), []);
    let _ = app.handle(Action::Left);
    assert_eq!(mark(&app), Some(0.0));

    assert_eq!(ticked(&mut app, 11_999, 0.0), []);
    assert_eq!(mark(&app), Some(0.0));
    assert_eq!(
        ticked(&mut app, 12_000, 0.0),
        [
            Command::Subtitles(None),
            replay_line("off", "mark", "no", "0.00", "0.00"),
        ]
    );
}

#[test]
fn a_left_2_s_after_a_left_at_0_00_marks_the_reported_position() {
    let mut app = playing_with(None, vec![sub(3, "eng")]);
    assert_eq!(ticked(&mut app, 10_000, 0.0), []);
    let _ = app.handle(Action::Left);

    let _ = app.tick(Duration::from_millis(12_000));
    assert_eq!(landing(&app), None);

    assert_eq!(
        app.handle(Action::Left),
        [
            Command::Subtitles(Some(3)),
            on_line("3", "0.00"),
            Command::Seek(-10),
        ]
    );
    assert_eq!(mark(&app), Some(0.0));
}

#[test]
fn a_paused_replay_goes_on_and_ends_at_the_mark_after_the_resume() {
    let mut app = replaying(None, vec![sub(3, "eng")]);
    let _ = app.handle(Action::Confirm);
    let _ = app.handle(Action::Confirm);
    assert!(app.paused());

    let idle_hidden = IDLE_HIDE.as_secs() * 1_000;
    assert_eq!(ticked(&mut app, 100, 295.0), []);
    assert_eq!(ticked(&mut app, idle_hidden, 295.0), []);
    assert!(!app.paused_osd_visible());
    assert_eq!(mark(&app), Some(300.0));
    assert_eq!(playing_sub(&app), Some(3));

    let _ = app.handle(Action::Confirm);
    let _ = app.handle(Action::Confirm);
    assert!(!app.paused());
    assert_eq!(
        ticked(&mut app, idle_hidden + 5_000, 300.0),
        [Command::Subtitles(None), off_line("mark", "no", "300.00")]
    );
}

#[test]
fn three_quick_lefts_keep_the_mark_and_wait_for_the_last_seek() {
    let mut app = playing_with(None, vec![sub(3, "eng")]);
    for _ in 0..3 {
        let _ = app.handle(Action::Left);
    }
    assert_eq!(landing(&app), Some(270.0));
    assert_eq!(mark(&app), Some(300.0));

    assert_eq!(ticked(&mut app, 500, 300.0), []);
    assert_eq!(ticked(&mut app, 1_000, 270.0), []);
    assert_eq!(landing(&app), None);
    assert_eq!(ticked(&mut app, 1_500, 285.0), []);
    let _ = app.handle(Action::Left);
    assert_eq!(landing(&app), Some(275.0));
    assert_eq!(ticked(&mut app, 1_600, 285.0), []);
    assert_eq!(landing(&app), Some(275.0));
    assert_eq!(ticked(&mut app, 2_000, 275.0), []);
    assert_eq!(landing(&app), None);
    assert_eq!(
        ticked(&mut app, 27_000, 300.0),
        [Command::Subtitles(None), off_line("mark", "no", "300.00")]
    );
}

#[test]
fn the_landing_of_a_left_stops_at_0_00() {
    let mut app = playing_with(None, vec![sub(3, "eng")]);
    app.set_position(Some(4.0));
    let _ = app.handle(Action::Left);
    assert_eq!(landing(&app), Some(0.0));
    let _ = app.handle(Action::Left);
    assert_eq!(landing(&app), Some(0.0));

    assert_eq!(ticked(&mut app, 500, 0.0), []);
    assert_eq!(landing(&app), Some(0.0));
    assert_eq!(ticked(&mut app, 1_999, 0.0), []);
    assert_eq!(landing(&app), Some(0.0));
    assert_eq!(ticked(&mut app, 2_000, 0.0), []);
    assert_eq!(landing(&app), None);
    assert_eq!(
        ticked(&mut app, 4_500, 4.0),
        [
            Command::Subtitles(None),
            replay_line("off", "mark", "no", "4.00", "4.00"),
        ]
    );
}

#[test]
fn a_tick_while_the_position_is_unknown_keeps_the_replay() {
    let mut app = replaying(None, vec![sub(3, "eng")]);
    app.set_position(None);

    let commands = app.tick(Duration::from_secs(5));

    assert_eq!(replay_lines(&commands), Vec::<&Command>::new());
    assert_eq!(switches(&commands), Vec::<&Command>::new());
    assert_eq!(mark(&app), Some(300.0));
}

#[test]
fn a_right_to_305_ends_the_replay_before_its_seek() {
    let mut app = replaying(None, vec![sub(3, "eng")]);
    assert_eq!(ticked(&mut app, 100, 290.0), []);
    assert_eq!(ticked(&mut app, 5_100, 295.0), []);
    assert_eq!(landing(&app), None);

    assert_eq!(
        app.handle(Action::Right),
        [
            Command::Subtitles(None),
            off_line("seek", "no", "295.00"),
            Command::Seek(10),
        ]
    );
    assert_eq!(playing_sub(&app), None);
    assert_eq!(mark(&app), None);
}

/// Asserts that `commands` switch the subtitles off, then give `off` as their one `replay` line,
/// then `seek`.
fn assert_ends_before_its_seek(commands: &[Command], off: &Command, seek: &Command) {
    let at = |wanted: &Command| {
        commands
            .iter()
            .position(|command| command == wanted)
            .unwrap_or_else(|| panic!("{wanted:?} in {commands:?}"))
    };
    let switch = at(&Command::Subtitles(None));
    assert!(
        switch < at(off) && at(off) < at(seek),
        "the switch, the off line, then the seek: {commands:?}"
    );
    assert_eq!(replay_lines(commands), [off], "{commands:?}");
}

#[test]
fn a_right_ends_the_replay_wherever_it_lands() {
    for (from, right_lands_at) in [(280.0, 290.0), (290.0, 300.0), (300.0, 310.0)] {
        let mut app = playing_with(None, vec![sub(3, "eng")]);
        let _ = app.handle(Action::Left);
        app.set_position(Some(290.0));
        app.set_position(Some(from));

        let commands = app.handle(Action::Right);

        let position = format!("{from:.2}");
        assert_ends_before_its_seek(
            &commands,
            &off_line("seek", "no", &position),
            &Command::Seek(10),
        );
        assert_eq!(landing(&app), Some(right_lands_at), "from {from}");
        assert_eq!(mark(&app), None, "landing at {right_lands_at}");
        assert_eq!(playing_sub(&app), None, "landing at {right_lands_at}");
    }
}

#[test]
fn a_left_and_a_right_before_a_new_position_end_the_replay_at_the_right() {
    let mut app = replaying(None, vec![sub(3, "eng")]);
    assert_eq!(ticked(&mut app, 100, 290.0), []);
    assert_eq!(ticked(&mut app, 5_100, 295.0), []);
    assert_eq!(landing(&app), None);

    assert_eq!(app.handle(Action::Left), [Command::Seek(-10)]);
    assert_eq!(
        app.handle(Action::Right),
        [
            Command::Subtitles(None),
            off_line("seek", "no", "295.00"),
            Command::Seek(10),
        ]
    );

    assert_eq!(mark(&app), None);
    assert_eq!(ticked(&mut app, 10_200, 300.0), []);
}

#[test]
fn a_left_just_before_the_mark_keeps_the_replay_while_mpv_reports_the_mark() {
    let mut app = replaying(None, vec![sub(3, "eng")]);
    assert_eq!(ticked(&mut app, 100, 290.0), []);
    assert_eq!(ticked(&mut app, 10_000, 299.9), []);
    assert_eq!(landing(&app), None);

    assert_eq!(app.handle(Action::Left), [Command::Seek(-10)]);
    assert_eq!(ticked(&mut app, 10_100, 300.0), []);
    assert_eq!(mark(&app), Some(300.0));
    assert_eq!(playing_sub(&app), Some(3));

    assert_eq!(ticked(&mut app, 10_200, 290.0), []);
    assert_eq!(landing(&app), None);
    assert_eq!(
        ticked(&mut app, 20_200, 300.0),
        [Command::Subtitles(None), off_line("mark", "no", "300.00")]
    );
}

#[test]
fn a_right_while_the_lefts_seeks_are_under_way_ends_the_replay() {
    let mut app = playing_with(None, vec![sub(3, "eng")]);
    for _ in 0..3 {
        let _ = app.handle(Action::Left);
    }
    assert_eq!(landing(&app), Some(270.0));

    assert_eq!(
        app.handle(Action::Right),
        [
            Command::Subtitles(None),
            off_line("seek", "no", "300.00"),
            Command::Seek(10),
        ]
    );
    assert_eq!(landing(&app), Some(280.0));
    assert_eq!(mark(&app), None);
}

/// `playing_with(None, [an English full track])` with an opening from 90 s to 170 s, its
/// segments worked out and its first frame shown.
fn playing_an_opening() -> App {
    let mut app = playing_with(None, vec![sub(3, "eng")]);
    app.set_chapters(chapters_of(&[
        ("Prologue", 0.0),
        ("Opening", 90.0),
        ("Part A", 170.0),
    ]));
    let _ = app.tick(Duration::from_secs(1));
    let _ = app.playback_started();
    app
}

#[test]
fn a_skip_past_the_mark_ends_the_replay_before_its_seek() {
    let mut app = playing_an_opening();
    app.set_position(Some(160.0));
    let _ = app.handle(Action::Left);
    assert_eq!(ticked(&mut app, 2_000, 150.0), []);
    assert!(app.skip_hint().is_some());

    let commands = app.handle(Action::Confirm);

    assert_ends_before_its_seek(
        &commands,
        &replay_line("off", "seek", "no", "160.00", "150.00"),
        &Command::SeekTo(Duration::from_secs(170)),
    );
    assert_eq!(switches(&commands), [&Command::Subtitles(None)]);
    assert_eq!(mark(&app), None);
}

#[test]
fn a_skip_short_of_the_mark_ends_the_replay_before_its_seek() {
    let mut app = playing_an_opening();
    app.set_position(Some(175.0));
    let _ = app.handle(Action::Left);
    app.set_position(Some(165.0));
    assert!(app.skip_hint().is_some());

    let commands = app.handle(Action::Confirm);

    assert_ends_before_its_seek(
        &commands,
        &replay_line("off", "seek", "no", "175.00", "165.00"),
        &Command::SeekTo(Duration::from_secs(170)),
    );
    assert_eq!(switches(&commands), [&Command::Subtitles(None)]);
    assert_eq!(mark(&app), None);
    assert_eq!(playing_sub(&app), None);
    assert_eq!(ticked(&mut app, 1_500, 175.0), []);
}
