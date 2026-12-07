//! Keyboard, gamepad and touch events to the shared `Action`.

use std::time::Duration;

use crate::app::Action;

/// Maps the text of a Slint key event to its action, per the keyboard column of `rules/ui.md`.
#[must_use]
pub fn map_key(text: &str) -> Option<Action> {
    match text {
        "\u{F700}" => Some(Action::Up),
        "\u{F701}" => Some(Action::Down),
        "\u{F702}" => Some(Action::Left),
        "\u{F703}" => Some(Action::Right),
        "\u{F72C}" => Some(Action::PageUp),
        "\u{F72D}" => Some(Action::PageDown),
        "\n" | " " => Some(Action::Confirm),
        "\u{1b}" | "\u{8}" => Some(Action::Back),
        "y" => Some(Action::ToggleInfo),
        "x" => Some(Action::Snapshot),
        "q" => Some(Action::Quit),
        _ => None,
    }
}

/// A gamepad button with an action in the gamepad column of `rules/ui.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadButton {
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    South,
    East,
    North,
    West,
    LeftBumper,
    RightBumper,
    Start,
}

/// Maps a gamepad button to its action, per the gamepad column of `rules/ui.md`.
#[must_use]
pub fn map_pad(button: PadButton) -> Action {
    match button {
        PadButton::DPadUp => Action::Up,
        PadButton::DPadDown => Action::Down,
        PadButton::DPadLeft => Action::Left,
        PadButton::DPadRight => Action::Right,
        PadButton::South => Action::Confirm,
        PadButton::East => Action::Back,
        PadButton::North => Action::ToggleInfo,
        PadButton::West => Action::Snapshot,
        PadButton::LeftBumper => Action::PageUp,
        PadButton::RightBumper => Action::PageDown,
        PadButton::Start => Action::Quit,
    }
}

const STICK_DEAD_ZONE: f32 = 0.5;
const STICK_REPEAT_DELAY: Duration = Duration::from_millis(350);
const STICK_REPEAT_INTERVAL: Duration = Duration::from_millis(110);

/// Turns the left stick's Y value into row moves with auto-repeat, per `rules/ui.md`, RULE-102.
#[derive(Debug, Default)]
pub struct StickRepeat {
    held: Option<HeldDirection>,
}

#[derive(Debug, Clone, Copy)]
struct HeldDirection {
    action: Action,
    next_repeat: Duration,
}

impl StickRepeat {
    /// Takes the stick's Y value (up is positive) at `now`, a time since a fixed start, and
    /// returns the row move due at that time.
    #[must_use]
    pub fn update(&mut self, y: f32, now: Duration) -> Option<Action> {
        let Some(action) = stick_direction(y) else {
            self.held = None;
            return None;
        };
        match self.held {
            Some(held) if held.action == action => {
                if now < held.next_repeat {
                    return None;
                }
                let next_repeat = held.next_repeat + STICK_REPEAT_INTERVAL;
                self.held = Some(HeldDirection {
                    action,
                    next_repeat: if next_repeat > now {
                        next_repeat
                    } else {
                        now + STICK_REPEAT_INTERVAL
                    },
                });
            }
            _ => {
                self.held = Some(HeldDirection {
                    action,
                    next_repeat: now + STICK_REPEAT_DELAY,
                });
            }
        }
        Some(action)
    }
}

fn stick_direction(y: f32) -> Option<Action> {
    if y >= STICK_DEAD_ZONE {
        Some(Action::MoveUp)
    } else if y <= -STICK_DEAD_ZONE {
        Some(Action::MoveDown)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn moves_between(stick: &mut StickRepeat, y: f32, from: u64, to: u64) -> Vec<u64> {
        (from..=to)
            .filter(|&millis| stick.update(y, at(millis)).is_some())
            .collect()
    }

    #[test]
    fn stick_up_moves_up_at_once() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(1.0, at(1000)), Some(Action::MoveUp));
    }

    #[test]
    fn stick_down_moves_down_at_once() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(-1.0, at(1000)), Some(Action::MoveDown));
    }

    #[test]
    fn stick_at_half_travel_leaves_the_dead_zone() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(0.5, at(0)), Some(Action::MoveUp));
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(-0.5, at(0)), Some(Action::MoveDown));
    }

    #[test]
    fn stick_inside_dead_zone_does_not_move() {
        let mut stick = StickRepeat::default();
        assert_eq!(moves_between(&mut stick, 0.49, 0, 1000), Vec::<u64>::new());
        assert_eq!(moves_between(&mut stick, -0.49, 0, 1000), Vec::<u64>::new());
    }

    #[test]
    fn stick_repeats_after_350_ms_then_every_110_ms() {
        let mut stick = StickRepeat::default();
        assert_eq!(
            moves_between(&mut stick, 1.0, 1000, 1700),
            vec![1000, 1350, 1460, 1570, 1680]
        );
    }

    #[test]
    fn stick_repeat_keeps_the_held_direction() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(-1.0, at(0)), Some(Action::MoveDown));
        assert_eq!(stick.update(-1.0, at(350)), Some(Action::MoveDown));
        assert_eq!(stick.update(-1.0, at(460)), Some(Action::MoveDown));
    }

    #[test]
    fn stick_released_into_dead_zone_restarts_the_delay() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(1.0, at(0)), Some(Action::MoveUp));
        assert_eq!(stick.update(0.0, at(100)), None);
        assert_eq!(moves_between(&mut stick, 1.0, 200, 600), vec![200, 550]);
    }

    #[test]
    fn stick_direction_change_moves_at_once_and_restarts_the_delay() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(1.0, at(0)), Some(Action::MoveUp));
        assert_eq!(stick.update(-1.0, at(100)), Some(Action::MoveDown));
        assert_eq!(moves_between(&mut stick, -1.0, 101, 500), vec![450]);
    }

    #[test]
    fn stick_repeat_skips_repeats_missed_during_a_stall() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(1.0, at(0)), Some(Action::MoveUp));
        assert_eq!(moves_between(&mut stick, 1.0, 1000, 1200), vec![1000, 1110]);
    }

    #[test]
    fn up_arrow_maps_to_up() {
        assert_eq!(map_key("\u{F700}"), Some(Action::Up));
    }

    #[test]
    fn down_arrow_maps_to_down() {
        assert_eq!(map_key("\u{F701}"), Some(Action::Down));
    }

    #[test]
    fn left_arrow_maps_to_left() {
        assert_eq!(map_key("\u{F702}"), Some(Action::Left));
    }

    #[test]
    fn right_arrow_maps_to_right() {
        assert_eq!(map_key("\u{F703}"), Some(Action::Right));
    }

    #[test]
    fn page_up_maps_to_page_up() {
        assert_eq!(map_key("\u{F72C}"), Some(Action::PageUp));
    }

    #[test]
    fn page_down_maps_to_page_down() {
        assert_eq!(map_key("\u{F72D}"), Some(Action::PageDown));
    }

    #[test]
    fn enter_maps_to_confirm() {
        assert_eq!(map_key("\n"), Some(Action::Confirm));
    }

    #[test]
    fn space_maps_to_confirm() {
        assert_eq!(map_key(" "), Some(Action::Confirm));
    }

    #[test]
    fn escape_maps_to_back() {
        assert_eq!(map_key("\u{1b}"), Some(Action::Back));
    }

    #[test]
    fn backspace_maps_to_back() {
        assert_eq!(map_key("\u{8}"), Some(Action::Back));
    }

    #[test]
    fn y_maps_to_toggle_info() {
        assert_eq!(map_key("y"), Some(Action::ToggleInfo));
    }

    #[test]
    fn x_maps_to_snapshot() {
        assert_eq!(map_key("x"), Some(Action::Snapshot));
    }

    #[test]
    fn q_maps_to_quit() {
        assert_eq!(map_key("q"), Some(Action::Quit));
    }

    #[test]
    fn unmapped_key_maps_to_no_action() {
        assert_eq!(map_key("a"), None);
        assert_eq!(map_key(""), None);
    }

    #[test]
    fn dpad_up_maps_to_up() {
        assert_eq!(map_pad(PadButton::DPadUp), Action::Up);
    }

    #[test]
    fn dpad_down_maps_to_down() {
        assert_eq!(map_pad(PadButton::DPadDown), Action::Down);
    }

    #[test]
    fn dpad_left_maps_to_left() {
        assert_eq!(map_pad(PadButton::DPadLeft), Action::Left);
    }

    #[test]
    fn dpad_right_maps_to_right() {
        assert_eq!(map_pad(PadButton::DPadRight), Action::Right);
    }

    #[test]
    fn south_maps_to_confirm() {
        assert_eq!(map_pad(PadButton::South), Action::Confirm);
    }

    #[test]
    fn east_maps_to_back() {
        assert_eq!(map_pad(PadButton::East), Action::Back);
    }

    #[test]
    fn north_maps_to_toggle_info() {
        assert_eq!(map_pad(PadButton::North), Action::ToggleInfo);
    }

    #[test]
    fn west_maps_to_snapshot() {
        assert_eq!(map_pad(PadButton::West), Action::Snapshot);
    }

    #[test]
    fn left_bumper_maps_to_page_up() {
        assert_eq!(map_pad(PadButton::LeftBumper), Action::PageUp);
    }

    #[test]
    fn right_bumper_maps_to_page_down() {
        assert_eq!(map_pad(PadButton::RightBumper), Action::PageDown);
    }

    #[test]
    fn start_maps_to_quit() {
        assert_eq!(map_pad(PadButton::Start), Action::Quit);
    }
}
