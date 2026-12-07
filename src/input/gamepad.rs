//! The gilrs adapter: gamepad buttons and the left stick to the shared `Action`.

use std::time::Duration;

use gilrs::{Axis, Button, Event, EventType, GamepadId, Gilrs};

use crate::app::Action;
use crate::input::{PadButton, StickRepeat, map_pad};

/// The connected gamepads, read with gilrs on the UI thread.
#[derive(Debug)]
pub struct Pads {
    gilrs: Option<Gilrs>,
    active: Option<GamepadId>,
    stick: StickRepeat,
}

impl Pads {
    /// Opens gilrs. On a platform gilrs does not support, it keeps gilrs's dummy context; after
    /// any other error it reads no gamepads, so touch and keyboard still work.
    #[must_use]
    pub fn new() -> Self {
        let gilrs = match Gilrs::new() {
            Ok(gilrs) | Err(gilrs::Error::NotImplemented(gilrs)) => Some(gilrs),
            Err(_) => None,
        };
        Self {
            gilrs,
            active: None,
            stick: StickRepeat::default(),
        }
    }

    /// Takes every pending gamepad event at `now`, a time since a fixed start, and returns the
    /// actions they give, followed by a left-stick move of the last active gamepad when one is due.
    #[must_use]
    pub fn poll(&mut self, now: Duration) -> Vec<Action> {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        while let Some(Event { id, event, .. }) = gilrs.next_event() {
            match event {
                EventType::Disconnected => {
                    if self.active == Some(id) {
                        self.active = None;
                    }
                }
                EventType::ButtonPressed(button, _) => {
                    self.active = Some(id);
                    actions.extend(pad_button(button).map(map_pad));
                }
                EventType::Connected
                | EventType::ButtonRepeated(..)
                | EventType::ButtonReleased(..)
                | EventType::ButtonChanged(..)
                | EventType::AxisChanged(..) => self.active = Some(id),
                _ => {}
            }
        }
        let stick_y = self
            .active
            .and_then(|id| gilrs.connected_gamepad(id))
            .map_or(0.0, |gamepad| gamepad.value(Axis::LeftStickY));
        actions.extend(self.stick.update(stick_y, now));
        actions
    }
}

impl Default for Pads {
    fn default() -> Self {
        Self::new()
    }
}

/// gilrs names the shoulder buttons `LeftTrigger` and `RightTrigger`, and the triggers below
/// them `LeftTrigger2` and `RightTrigger2`.
fn pad_button(button: Button) -> Option<PadButton> {
    match button {
        Button::DPadUp => Some(PadButton::DPadUp),
        Button::DPadDown => Some(PadButton::DPadDown),
        Button::DPadLeft => Some(PadButton::DPadLeft),
        Button::DPadRight => Some(PadButton::DPadRight),
        Button::South => Some(PadButton::South),
        Button::East => Some(PadButton::East),
        Button::North => Some(PadButton::North),
        Button::West => Some(PadButton::West),
        Button::LeftTrigger => Some(PadButton::LeftBumper),
        Button::RightTrigger => Some(PadButton::RightBumper),
        Button::Start => Some(PadButton::Start),
        Button::C
        | Button::Z
        | Button::LeftTrigger2
        | Button::RightTrigger2
        | Button::Select
        | Button::Mode
        | Button::LeftThumb
        | Button::RightThumb
        | Button::Unknown => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpad_buttons_map_to_dpad_pad_buttons() {
        assert_eq!(pad_button(Button::DPadUp), Some(PadButton::DPadUp));
        assert_eq!(pad_button(Button::DPadDown), Some(PadButton::DPadDown));
        assert_eq!(pad_button(Button::DPadLeft), Some(PadButton::DPadLeft));
        assert_eq!(pad_button(Button::DPadRight), Some(PadButton::DPadRight));
    }

    #[test]
    fn face_buttons_map_by_position() {
        assert_eq!(pad_button(Button::South), Some(PadButton::South));
        assert_eq!(pad_button(Button::East), Some(PadButton::East));
        assert_eq!(pad_button(Button::North), Some(PadButton::North));
        assert_eq!(pad_button(Button::West), Some(PadButton::West));
    }

    #[test]
    fn left_trigger_is_the_left_bumper() {
        assert_eq!(pad_button(Button::LeftTrigger), Some(PadButton::LeftBumper));
    }

    #[test]
    fn right_trigger_is_the_right_bumper() {
        assert_eq!(
            pad_button(Button::RightTrigger),
            Some(PadButton::RightBumper)
        );
    }

    #[test]
    fn start_maps_to_start() {
        assert_eq!(pad_button(Button::Start), Some(PadButton::Start));
    }

    #[test]
    fn buttons_outside_the_control_mapping_map_to_nothing() {
        for button in [
            Button::C,
            Button::Z,
            Button::LeftTrigger2,
            Button::RightTrigger2,
            Button::Select,
            Button::Mode,
            Button::LeftThumb,
            Button::RightThumb,
            Button::Unknown,
        ] {
            assert_eq!(pad_button(button), None, "{button:?}");
        }
    }
}
