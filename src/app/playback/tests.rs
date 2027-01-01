use crate::app::Action;
use crate::test_support::{browsing, playing_card};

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
