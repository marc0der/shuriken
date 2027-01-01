use std::time::Duration;

use crate::app::{Action, Command};
use crate::test_support::{browsing, chapters_of, playing_card};

#[test]
fn a_started_playback_wants_the_screen_awake() {
    assert!(playing_card(3, 0).wants_screen_awake());
}

#[test]
fn browsing_and_a_pause_do_not_want_the_screen_awake() {
    assert!(!browsing(3).wants_screen_awake());

    let mut app = playing_card(3, 0);
    let _ = app.handle(Action::Confirm);
    let _ = app.handle(Action::Confirm);
    assert!(!app.wants_screen_awake());
}

#[test]
fn a_resume_wants_the_screen_awake_again() {
    let mut app = playing_card(3, 0);
    let _ = app.handle(Action::Confirm);
    let _ = app.handle(Action::Confirm);
    assert!(!app.wants_screen_awake());

    let _ = app.handle(Action::Confirm);
    assert!(app.wants_screen_awake());
}

#[test]
fn leaving_a_playback_lets_the_screen_go() {
    let mut backed = playing_card(3, 0);
    let _ = backed.handle(Action::Back);
    assert!(!backed.wants_screen_awake());

    let mut ended = playing_card(3, 0);
    let _ = ended.playback_ended();
    assert!(!ended.wants_screen_awake());

    let mut failed = playing_card(3, 0);
    let _ = failed.playback_failed("no such file");
    assert!(!failed.wants_screen_awake());
}

#[test]
fn the_next_episode_hint_keeps_the_screen_awake() {
    let mut app = playing_card(3, 0);
    app.set_chapters(chapters_of(&[("Part A", 0.0), ("Ending", 1_300.0)]));
    app.set_duration(Some(1_440.0));
    let _ = app.tick(Duration::from_secs(1));
    app.set_position(Some(1_350.0));
    let _ = app.playback_started();
    assert!(app.wants_screen_awake());

    let commands = app.handle(Action::Confirm);

    assert!(
        commands
            .iter()
            .any(|command| matches!(command, Command::Play(..))),
        "{commands:?}"
    );
    assert!(app.wants_screen_awake());
}
