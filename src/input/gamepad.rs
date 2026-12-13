//! The gilrs adapter: gamepad buttons and the left stick to the shared `Action`.

use std::env;
use std::time::Duration;

use gilrs::{Axis, Button, Event, EventType, Gamepad, GamepadId, Gilrs};

use crate::app::Action;
use crate::diag::Report;
use crate::input::{PadButton, StickRepeat, ignored_pad, map_pad};

const NO_GAMEPAD: &str = "none";
const UNKNOWN_NAME: &str = "unknown";
const IGNORE_DEVICES_VAR: &str = "SDL_GAMECONTROLLER_IGNORE_DEVICES";

/// The connected gamepads, read with gilrs on the UI thread.
#[derive(Debug)]
pub struct Pads {
    gilrs: Option<Gilrs>,
    roster: Roster<GamepadId>,
    ignore_list: String,
    stick: StickRepeat,
    report: Report,
}

impl Pads {
    /// Opens gilrs and reports the gamepads already connected. On a platform gilrs does not
    /// support, it keeps gilrs's dummy context; after any other error it reads no gamepads, so
    /// touch and keyboard still work. Both errors go to the report. Pads listed in
    /// `SDL_GAMECONTROLLER_IGNORE_DEVICES` are reported but give no input.
    #[must_use]
    pub fn new(report: Report) -> Self {
        let ignore_list = env::var(IGNORE_DEVICES_VAR).unwrap_or_default();
        let gilrs = match Gilrs::new() {
            Ok(gilrs) => Some(gilrs),
            Err(error) => {
                report.error(&format!("gamepad: {error}"));
                match error {
                    gilrs::Error::NotImplemented(gilrs) => Some(gilrs),
                    _ => None,
                }
            }
        };
        let mut roster = Roster::default();
        let present: Vec<_> = gilrs
            .iter()
            .flat_map(Gilrs::gamepads)
            .map(|(id, gamepad)| {
                let ignored = is_listed(gamepad, &ignore_list);
                (id, gamepad.name().to_owned(), ignored)
            })
            .collect();
        report.line("gamepads", &[("count", present.len().to_string())]);
        for (id, name, ignored) in present {
            report.line("gamepad", &roster.present(id, name, ignored));
        }
        Self {
            gilrs,
            roster,
            ignore_list,
            stick: StickRepeat::default(),
            report,
        }
    }

    /// Takes every pending gamepad event at `now`, a time since a fixed start, and returns the
    /// actions they give, followed by a left-stick move of the last active gamepad when one is due.
    /// Input events of an ignored pad give no action and leave the active gamepad unchanged.
    #[must_use]
    pub fn poll(&mut self, now: Duration) -> Vec<Action> {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        while let Some(Event { id, event, .. }) = gilrs.next_event() {
            match event {
                EventType::Connected => {
                    let (name, ignored) = gilrs.connected_gamepad(id).map_or_else(
                        || (UNKNOWN_NAME.to_owned(), false),
                        |gamepad| {
                            let ignored = is_listed(gamepad, &self.ignore_list);
                            (gamepad.name().to_owned(), ignored)
                        },
                    );
                    self.report
                        .line("gamepad", &self.roster.connected(id, name, ignored));
                }
                EventType::Disconnected => {
                    self.report.line("gamepad", &self.roster.removed(id));
                }
                _ if self.roster.is_ignored(id) => {}
                EventType::ButtonPressed(button, _) => {
                    self.roster.used(id);
                    actions.extend(pad_button(button).map(map_pad));
                }
                EventType::ButtonRepeated(..)
                | EventType::ButtonReleased(..)
                | EventType::ButtonChanged(..)
                | EventType::AxisChanged(..) => self.roster.used(id),
                _ => {}
            }
        }
        let (stick_x, stick_y) = self
            .roster
            .active()
            .and_then(|id| gilrs.connected_gamepad(id))
            .map_or((0.0, 0.0), |gamepad| {
                (
                    gamepad.value(Axis::LeftStickX),
                    gamepad.value(Axis::LeftStickY),
                )
            });
        actions.extend(self.stick.update(stick_x, stick_y, now));
        actions
    }

    /// The name of the last connected or used gamepad, `unknown` when it has no recorded name,
    /// or `none` when there is no such gamepad.
    #[must_use]
    pub fn active_name(&self) -> &str {
        self.roster.active_pad_name()
    }
}

/// The names of the connected gamepads, which of them are ignored, and which one was connected
/// or used last. An ignored gamepad never becomes the active one.
#[derive(Debug)]
struct Roster<Id> {
    names: Vec<(Id, String)>,
    ignored: Vec<Id>,
    active: Option<Id>,
}

impl<Id> Default for Roster<Id> {
    fn default() -> Self {
        Self {
            names: Vec::new(),
            ignored: Vec::new(),
            active: None,
        }
    }
}

impl<Id: Copy + PartialEq> Roster<Id> {
    /// Records a gamepad found at startup and returns its `gamepad:` line fields.
    fn present(&mut self, id: Id, name: String, ignored: bool) -> [(&'static str, String); 3] {
        self.add(id, name, ignored, "present")
    }

    /// Records a gamepad connected while running and returns its `gamepad:` line fields.
    fn connected(&mut self, id: Id, name: String, ignored: bool) -> [(&'static str, String); 3] {
        self.add(id, name, ignored, "connected")
    }

    fn add(
        &mut self,
        id: Id,
        name: String,
        ignored: bool,
        event: &str,
    ) -> [(&'static str, String); 3] {
        self.forget(id);
        self.names.push((id, name.clone()));
        if ignored {
            self.ignored.push(id);
        } else {
            self.active = Some(id);
        }
        let ignored = if ignored { "yes" } else { "no" };
        [
            ("event", event.to_owned()),
            ("name", name),
            ("ignored", ignored.to_owned()),
        ]
    }

    /// Forgets a removed gamepad and returns its `gamepad:` line fields.
    fn removed(&mut self, id: Id) -> [(&'static str, String); 2] {
        let name = self
            .names
            .iter()
            .find(|(known, _)| *known == id)
            .map_or_else(|| UNKNOWN_NAME.to_owned(), |(_, name)| name.clone());
        self.forget(id);
        [("event", "removed".to_owned()), ("name", name)]
    }

    fn forget(&mut self, id: Id) {
        self.names.retain(|(known, _)| *known != id);
        self.ignored.retain(|known| *known != id);
        if self.active == Some(id) {
            self.active = None;
        }
    }

    fn used(&mut self, id: Id) {
        self.active = Some(id);
    }

    fn is_ignored(&self, id: Id) -> bool {
        self.ignored.contains(&id)
    }

    fn active(&self) -> Option<Id> {
        self.active
    }

    fn active_pad_name(&self) -> &str {
        let Some(active) = self.active else {
            return NO_GAMEPAD;
        };
        self.names
            .iter()
            .find(|(known, _)| *known == active)
            .map_or(UNKNOWN_NAME, |(_, name)| name)
    }
}

fn is_listed(gamepad: Gamepad<'_>, ignore_list: &str) -> bool {
    match (gamepad.vendor_id(), gamepad.product_id()) {
        (Some(vendor), Some(product)) => ignored_pad(vendor, product, ignore_list),
        _ => false,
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
        Button::Select => Some(PadButton::View),
        Button::LeftTrigger => Some(PadButton::LeftBumper),
        Button::RightTrigger => Some(PadButton::RightBumper),
        Button::Start => Some(PadButton::Start),
        Button::C
        | Button::Z
        | Button::LeftTrigger2
        | Button::RightTrigger2
        | Button::Mode
        | Button::LeftThumb
        | Button::RightThumb
        | Button::Unknown => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(event: &str, name: &str) -> [(&'static str, String); 2] {
        [("event", event.to_owned()), ("name", name.to_owned())]
    }

    fn added_fields(event: &str, name: &str, ignored: &str) -> [(&'static str, String); 3] {
        [
            ("event", event.to_owned()),
            ("name", name.to_owned()),
            ("ignored", ignored.to_owned()),
        ]
    }

    #[test]
    fn a_gamepad_found_at_startup_gives_a_present_line_with_its_name() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.present(0, "Xbox Controller".to_owned(), false),
            added_fields("present", "Xbox Controller", "no")
        );
    }

    #[test]
    fn a_gamepad_connected_while_running_gives_a_connected_line_with_its_name() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.connected(0, "Legion Go".to_owned(), false),
            added_fields("connected", "Legion Go", "no")
        );
    }

    #[test]
    fn an_ignored_gamepad_found_at_startup_gives_a_present_line_marked_ignored() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.present(0, "Legion Go".to_owned(), true),
            added_fields("present", "Legion Go", "yes")
        );
    }

    #[test]
    fn an_ignored_gamepad_connected_while_running_gives_a_connected_line_marked_ignored() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.connected(0, "Legion Go".to_owned(), true),
            added_fields("connected", "Legion Go", "yes")
        );
    }

    #[test]
    fn an_ignored_gamepad_is_recorded_as_ignored() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Legion Go".to_owned(), true);
        let _ = roster.connected(1, "Steam Virtual Gamepad".to_owned(), false);
        assert!(roster.is_ignored(0));
        assert!(!roster.is_ignored(1));
    }

    #[test]
    fn an_ignored_gamepad_never_becomes_the_active_one() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Steam Virtual Gamepad".to_owned(), false);
        let _ = roster.connected(1, "Legion Go".to_owned(), true);
        assert_eq!(roster.active(), Some(0));
        assert_eq!(roster.active_pad_name(), "Steam Virtual Gamepad");
    }

    #[test]
    fn reconnecting_the_active_gamepad_as_ignored_leaves_no_active_gamepad() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Legion Go".to_owned(), false);
        let _ = roster.connected(0, "Legion Go".to_owned(), true);
        assert_eq!(roster.active(), None);
        assert!(roster.is_ignored(0));
    }

    #[test]
    fn a_removed_ignored_gamepad_is_no_longer_ignored() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Legion Go".to_owned(), true);
        assert_eq!(roster.removed(0), fields("removed", "Legion Go"));
        assert!(!roster.is_ignored(0));
    }

    #[test]
    fn a_removed_gamepad_gives_a_removed_line_with_its_recorded_name() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false);
        let _ = roster.connected(1, "Pad B".to_owned(), false);
        assert_eq!(roster.removed(0), fields("removed", "Pad A"));
        assert_eq!(roster.removed(1), fields("removed", "Pad B"));
    }

    #[test]
    fn removing_a_gamepad_never_recorded_names_it_unknown() {
        let mut roster = Roster::<usize>::default();
        assert_eq!(roster.removed(3), fields("removed", "unknown"));
    }

    #[test]
    fn a_reconnected_gamepad_is_removed_under_its_new_name() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Old Name".to_owned(), false);
        let _ = roster.connected(0, "New Name".to_owned(), false);
        assert_eq!(roster.removed(0), fields("removed", "New Name"));
        assert_eq!(roster.removed(0), fields("removed", "unknown"));
    }

    #[test]
    fn the_active_name_is_none_without_a_gamepad() {
        let roster = Roster::<usize>::default();
        assert_eq!(roster.active_pad_name(), "none");
        assert_eq!(roster.active(), None);
    }

    #[test]
    fn the_active_name_is_the_last_connected_gamepad() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false);
        let _ = roster.connected(1, "Pad B".to_owned(), false);
        assert_eq!(roster.active_pad_name(), "Pad B");
        assert_eq!(roster.active(), Some(1));
    }

    #[test]
    fn the_active_name_is_the_last_used_gamepad() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false);
        let _ = roster.connected(1, "Pad B".to_owned(), false);
        roster.used(0);
        assert_eq!(roster.active_pad_name(), "Pad A");
        assert_eq!(roster.active(), Some(0));
    }

    #[test]
    fn removing_the_active_gamepad_leaves_no_active_gamepad() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false);
        let _ = roster.connected(1, "Pad B".to_owned(), false);
        let _ = roster.removed(1);
        assert_eq!(roster.active_pad_name(), "none");
        assert_eq!(roster.active(), None);
    }

    #[test]
    fn removing_another_gamepad_keeps_the_active_one() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false);
        let _ = roster.connected(1, "Pad B".to_owned(), false);
        let _ = roster.removed(0);
        assert_eq!(roster.active_pad_name(), "Pad B");
    }

    #[test]
    fn the_active_name_is_unknown_for_a_used_gamepad_never_recorded() {
        let mut roster = Roster::default();
        roster.used(2);
        assert_eq!(roster.active_pad_name(), "unknown");
    }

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
    fn select_is_the_view_button() {
        assert_eq!(pad_button(Button::Select), Some(PadButton::View));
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
            Button::Mode,
            Button::LeftThumb,
            Button::RightThumb,
            Button::Unknown,
        ] {
            assert_eq!(pad_button(button), None, "{button:?}");
        }
    }
}
