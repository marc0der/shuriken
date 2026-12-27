//! The gilrs adapter: gamepad buttons and the left stick to the shared `Action`.

use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use gilrs::{Axis, Button, Event, EventType, Gamepad, GamepadId, Gilrs};

use crate::app::{Action, Screen};
use crate::diag::Report;
use crate::input::{PadButton, StickRepeat, ignored_pad, map_pad};

const NO_GAMEPAD: &str = "none";
const UNKNOWN_NAME: &str = "unknown";
const IGNORE_DEVICES_VAR: &str = "SDL_GAMECONTROLLER_IGNORE_DEVICES";
const DISABLE_UDEV_VAR: &str = "GILRS_DISABLE_UDEV";

/// Whether a device is a gamepad: gilrs maps one of its buttons to `South`. Touchscreens and
/// touchpads that gilrs offers as a button and two axes have none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeviceKind {
    Gamepad,
    Other,
}

impl DeviceKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Gamepad => "gamepad",
            Self::Other => "other",
        }
    }
}

fn device_kind<C>(button_code: impl Fn(Button) -> Option<C>) -> DeviceKind {
    if button_code(Button::South).is_some() {
        DeviceKind::Gamepad
    } else {
        DeviceKind::Other
    }
}

/// How gilrs learns which input devices exist, as it decides by its own test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Discovery {
    Udev,
    DevInput,
}

impl Discovery {
    fn as_str(self) -> &'static str {
        match self {
            Self::Udev => "udev",
            Self::DevInput => "dev-input",
        }
    }

    /// gilrs watches `/dev/input` inside a Flatpak and when `GILRS_DISABLE_UDEV` holds any valid
    /// Unicode value, an empty one included. It reads a value that is not Unicode as not set.
    fn from_env(flatpak_info: bool, lookup: impl Fn(&str) -> Option<OsString>) -> Self {
        let disabled = lookup(DISABLE_UDEV_VAR).is_some_and(|value| value.to_str().is_some());
        if flatpak_info || disabled {
            Self::DevInput
        } else {
            Self::Udev
        }
    }

    fn detect() -> Self {
        Self::from_env(Path::new("/.flatpak-info").exists(), |name| {
            env::var_os(name)
        })
    }
}

fn gamepads_fields(count: usize, discovery: Discovery) -> [(&'static str, String); 2] {
    [
        ("count", count.to_string()),
        ("discovery", discovery.as_str().to_owned()),
    ]
}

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
        Self::from_opened(Gilrs::new(), Discovery::detect(), report)
    }

    fn from_opened(
        opened: Result<Gilrs, gilrs::Error>,
        discovery: Discovery,
        report: Report,
    ) -> Self {
        let ignore_list = env::var(IGNORE_DEVICES_VAR).unwrap_or_default();
        let gilrs = match opened {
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
                let (name, ignored, kind) = describe(gamepad, &ignore_list);
                (id, name, ignored, kind)
            })
            .collect();
        report.line("gamepads", &gamepads_fields(present.len(), discovery));
        for (id, name, ignored, kind) in present {
            report.line("gamepad", &roster.present(id, name, ignored, kind));
        }
        Self {
            gilrs,
            roster,
            ignore_list,
            stick: StickRepeat::default(),
            report,
        }
    }

    /// Takes every pending gamepad event at `now`, a time since a fixed start, on `screen`, and
    /// returns the actions they give, followed by a left-stick move of the last active gamepad when one is due.
    /// Input events of an ignored pad or a device of kind `other` give no action and leave the
    /// active gamepad unchanged.
    #[must_use]
    pub fn poll(&mut self, now: Duration, screen: Screen) -> Vec<Action> {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return Vec::new();
        };
        let mut actions = Vec::new();
        while let Some(Event { id, event, .. }) = gilrs.next_event() {
            match event {
                EventType::Connected => {
                    let fields = match gilrs.connected_gamepad(id) {
                        Some(gamepad) => {
                            let (name, ignored, kind) = describe(gamepad, &self.ignore_list);
                            self.roster.connected(id, name, ignored, kind)
                        }
                        None => self.roster.connected_undescribed(id),
                    };
                    self.report.line("gamepad", &fields);
                }
                EventType::Disconnected => {
                    self.report.line("gamepad", &self.roster.removed(id));
                }
                EventType::ButtonPressed(button, _) => {
                    let acting = acting_button(false, button);
                    actions.extend(input_action(&mut self.roster, id, acting, screen));
                }
                EventType::ButtonRepeated(button, _) => {
                    let acting = acting_button(true, button);
                    actions.extend(input_action(&mut self.roster, id, acting, screen));
                }
                EventType::ButtonReleased(..)
                | EventType::ButtonChanged(..)
                | EventType::AxisChanged(..) => {
                    actions.extend(input_action(&mut self.roster, id, None, screen));
                }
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

/// The names of the connected devices, which of them are ignored, and which gamepad was connected
/// or used last. An ignored gamepad and a device of kind `other` never become the active one.
#[derive(Debug)]
struct Roster<Id> {
    names: Vec<(Id, String, DeviceKind)>,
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
    fn present(
        &mut self,
        id: Id,
        name: String,
        ignored: bool,
        kind: DeviceKind,
    ) -> [(&'static str, String); 4] {
        self.add(id, name, ignored, kind, "present")
    }

    /// Records a gamepad connected while running and returns its `gamepad:` line fields.
    fn connected(
        &mut self,
        id: Id,
        name: String,
        ignored: bool,
        kind: DeviceKind,
    ) -> [(&'static str, String); 4] {
        self.add(id, name, ignored, kind, "connected")
    }

    /// Records a device gilrs can no longer describe when its connection is read, as `unknown`
    /// and of kind `other`, and returns its `gamepad:` line fields.
    fn connected_undescribed(&mut self, id: Id) -> [(&'static str, String); 4] {
        self.add(
            id,
            UNKNOWN_NAME.to_owned(),
            false,
            DeviceKind::Other,
            "connected",
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "debt: a struct for the device's name, kind and ignored flag"
    )]
    fn add(
        &mut self,
        id: Id,
        name: String,
        ignored: bool,
        kind: DeviceKind,
        event: &str,
    ) -> [(&'static str, String); 4] {
        self.forget(id);
        self.names.push((id, name.clone(), kind));
        if ignored {
            self.ignored.push(id);
        } else if kind == DeviceKind::Gamepad {
            self.active = Some(id);
        }
        let ignored = if ignored { "yes" } else { "no" };
        [
            ("event", event.to_owned()),
            ("name", name),
            ("ignored", ignored.to_owned()),
            ("kind", kind.as_str().to_owned()),
        ]
    }

    /// Forgets a removed gamepad and returns its `gamepad:` line fields.
    fn removed(&mut self, id: Id) -> [(&'static str, String); 3] {
        let (name, kind) = self
            .names
            .iter()
            .find(|(known, ..)| *known == id)
            .map_or_else(
                || (UNKNOWN_NAME.to_owned(), UNKNOWN_NAME),
                |(_, name, kind)| (name.clone(), kind.as_str()),
            );
        self.forget(id);
        [
            ("event", "removed".to_owned()),
            ("name", name),
            ("kind", kind.to_owned()),
        ]
    }

    fn forget(&mut self, id: Id) {
        self.names.retain(|(known, ..)| *known != id);
        self.ignored.retain(|known| *known != id);
        if self.active == Some(id) {
            self.active = None;
        }
    }

    fn used(&mut self, id: Id) {
        if self.takes_input(id) {
            self.active = Some(id);
        }
    }

    fn takes_input(&self, id: Id) -> bool {
        let is_other = self
            .names
            .iter()
            .any(|(known, _, kind)| *known == id && *kind == DeviceKind::Other);
        !self.is_ignored(id) && !is_other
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
            .find(|(known, ..)| *known == active)
            .map_or(UNKNOWN_NAME, |(_, name, _)| name)
    }
}

/// Takes an input event of device `id` on `screen`, with the button it pressed if any, and returns
/// the action it gives. A device that takes no input gives none and leaves the roster unchanged.
fn input_action<Id: Copy + PartialEq>(
    roster: &mut Roster<Id>,
    id: Id,
    pressed: Option<Button>,
    screen: Screen,
) -> Option<Action> {
    if !roster.takes_input(id) {
        return None;
    }
    roster.used(id);
    pressed
        .and_then(pad_button)
        .map(|button| map_pad(button, screen))
}

/// The button that acts for a press of `button`: none when the press is the repeat of a held
/// button, so each press acts once (`specs/027-chapter-seeks.md`, FR-4).
fn acting_button(repeated: bool, button: Button) -> Option<Button> {
    (!repeated).then_some(button)
}

/// The name of a device, whether `ignore_list` names it, and its kind.
fn describe(device: Gamepad<'_>, ignore_list: &str) -> (String, bool, DeviceKind) {
    let ignored = is_listed(device, ignore_list);
    let kind = device_kind(|button| device.button_code(button));
    (device.name().to_owned(), ignored, kind)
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
        Button::C
        | Button::Z
        | Button::LeftTrigger2
        | Button::RightTrigger2
        | Button::Start
        | Button::Mode
        | Button::LeftThumb
        | Button::RightThumb
        | Button::Unknown => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diag;
    use gilrs::ev::AxisOrBtn;

    fn code_in(mapped: &[AxisOrBtn]) -> impl Fn(Button) -> Option<usize> + '_ {
        |button| {
            mapped
                .iter()
                .position(|entry| *entry == AxisOrBtn::Btn(button))
        }
    }

    fn lookup_of(var: &'static str, value: OsString) -> impl Fn(&str) -> Option<OsString> {
        move |name| (name == var).then(|| value.clone())
    }

    fn nothing_set(_: &str) -> Option<OsString> {
        None
    }

    #[test]
    fn discovery_is_udev_when_nothing_is_set() {
        assert_eq!(Discovery::from_env(false, nothing_set), Discovery::Udev);
    }

    #[test]
    fn discovery_is_dev_input_when_udev_is_disabled_with_a_value() {
        let lookup = lookup_of(DISABLE_UDEV_VAR, "1".into());
        assert_eq!(Discovery::from_env(false, lookup), Discovery::DevInput);
    }

    #[test]
    fn discovery_is_dev_input_when_udev_is_disabled_with_an_empty_value() {
        let lookup = lookup_of(DISABLE_UDEV_VAR, OsString::new());
        assert_eq!(Discovery::from_env(false, lookup), Discovery::DevInput);
    }

    #[cfg(unix)]
    #[test]
    fn discovery_is_udev_when_the_disable_value_is_not_unicode() {
        use std::os::unix::ffi::OsStringExt;
        let lookup = lookup_of(DISABLE_UDEV_VAR, OsString::from_vec(vec![0xff, 0xfe]));
        assert_eq!(Discovery::from_env(false, lookup), Discovery::Udev);
    }

    #[test]
    fn discovery_is_dev_input_inside_a_flatpak() {
        assert_eq!(Discovery::from_env(true, nothing_set), Discovery::DevInput);
    }

    #[test]
    fn discovery_ignores_unrelated_variables() {
        let lookup = lookup_of("GILRS_DISABLE", "1".into());
        assert_eq!(Discovery::from_env(false, lookup), Discovery::Udev);
    }

    #[test]
    fn the_gamepads_line_names_the_udev_discovery() {
        assert_eq!(
            gamepads_fields(2, Discovery::Udev),
            [("count", "2".to_owned()), ("discovery", "udev".to_owned())]
        );
    }

    #[test]
    fn the_gamepads_line_names_the_dev_input_discovery() {
        assert_eq!(
            gamepads_fields(0, Discovery::DevInput),
            [
                ("count", "0".to_owned()),
                ("discovery", "dev-input".to_owned())
            ]
        );
    }

    fn fields(event: &str, name: &str, kind: &str) -> [(&'static str, String); 3] {
        [
            ("event", event.to_owned()),
            ("name", name.to_owned()),
            ("kind", kind.to_owned()),
        ]
    }

    fn added_fields(
        event: &str,
        name: &str,
        ignored: &str,
        kind: &str,
    ) -> [(&'static str, String); 4] {
        [
            ("event", event.to_owned()),
            ("name", name.to_owned()),
            ("ignored", ignored.to_owned()),
            ("kind", kind.to_owned()),
        ]
    }

    #[test]
    fn a_gamepad_found_at_startup_gives_a_present_line_with_its_name() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.present(0, "Xbox Controller".to_owned(), false, DeviceKind::Gamepad),
            added_fields("present", "Xbox Controller", "no", "gamepad")
        );
    }

    #[test]
    fn a_gamepad_connected_while_running_gives_a_connected_line_with_its_name() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.connected(0, "Legion Go".to_owned(), false, DeviceKind::Gamepad),
            added_fields("connected", "Legion Go", "no", "gamepad")
        );
    }

    #[test]
    fn an_ignored_gamepad_found_at_startup_gives_a_present_line_marked_ignored() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.present(0, "Legion Go".to_owned(), true, DeviceKind::Gamepad),
            added_fields("present", "Legion Go", "yes", "gamepad")
        );
    }

    #[test]
    fn an_ignored_gamepad_connected_while_running_gives_a_connected_line_marked_ignored() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.connected(0, "Legion Go".to_owned(), true, DeviceKind::Gamepad),
            added_fields("connected", "Legion Go", "yes", "gamepad")
        );
    }

    #[test]
    fn a_device_with_a_south_button_is_of_kind_gamepad() {
        let mapped = [
            AxisOrBtn::Btn(Button::South),
            AxisOrBtn::Axis(Axis::LeftStickX),
            AxisOrBtn::Axis(Axis::LeftStickY),
        ];
        assert_eq!(device_kind(code_in(&mapped)), DeviceKind::Gamepad);
    }

    #[test]
    fn a_device_with_a_left_stick_and_no_south_button_is_of_kind_other() {
        let mapped = [
            AxisOrBtn::Axis(Axis::LeftStickX),
            AxisOrBtn::Axis(Axis::LeftStickY),
        ];
        assert_eq!(device_kind(code_in(&mapped)), DeviceKind::Other);
    }

    #[test]
    fn a_present_line_names_the_kind_of_each_device() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.present(0, "Pad".to_owned(), false, DeviceKind::Gamepad),
            added_fields("present", "Pad", "no", "gamepad")
        );
        assert_eq!(
            roster.present(1, "Touchscreen".to_owned(), false, DeviceKind::Other),
            added_fields("present", "Touchscreen", "no", "other")
        );
    }

    #[test]
    fn a_connected_line_names_the_kind_of_each_device() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.connected(0, "Pad".to_owned(), false, DeviceKind::Gamepad),
            added_fields("connected", "Pad", "no", "gamepad")
        );
        assert_eq!(
            roster.connected(1, "Touchscreen".to_owned(), false, DeviceKind::Other),
            added_fields("connected", "Touchscreen", "no", "other")
        );
    }

    #[test]
    fn an_ignored_present_line_keeps_the_kind_of_its_device() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.present(0, "Pad".to_owned(), true, DeviceKind::Gamepad),
            added_fields("present", "Pad", "yes", "gamepad")
        );
        assert_eq!(
            roster.present(1, "Touchpad".to_owned(), true, DeviceKind::Other),
            added_fields("present", "Touchpad", "yes", "other")
        );
    }

    #[test]
    fn an_ignored_connected_line_keeps_the_kind_of_its_device() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.connected(0, "Pad".to_owned(), true, DeviceKind::Gamepad),
            added_fields("connected", "Pad", "yes", "gamepad")
        );
        assert_eq!(
            roster.connected(1, "Touchpad".to_owned(), true, DeviceKind::Other),
            added_fields("connected", "Touchpad", "yes", "other")
        );
    }

    #[test]
    fn an_undescribed_connected_device_is_unknown_and_other() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.connected_undescribed(0),
            added_fields("connected", "unknown", "no", "other")
        );
        assert_eq!(roster.removed(0), fields("removed", "unknown", "other"));
    }

    #[test]
    fn an_undescribed_connected_device_never_becomes_active() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected_undescribed(1);
        assert_eq!(roster.active(), Some(0));
        assert_eq!(
            input_action(&mut roster, 1, Some(Button::DPadUp), Screen::Browse),
            None
        );
        assert_eq!(roster.active(), Some(0));
        assert_eq!(roster.active_pad_name(), "Pad");
    }

    #[test]
    fn an_ignored_gamepad_is_recorded_as_ignored() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Legion Go".to_owned(), true, DeviceKind::Gamepad);
        let _ = roster.connected(
            1,
            "Steam Virtual Gamepad".to_owned(),
            false,
            DeviceKind::Gamepad,
        );
        assert!(roster.is_ignored(0));
        assert!(!roster.is_ignored(1));
    }

    #[test]
    fn an_ignored_gamepad_never_becomes_the_active_one() {
        let mut roster = Roster::default();
        let _ = roster.present(
            0,
            "Steam Virtual Gamepad".to_owned(),
            false,
            DeviceKind::Gamepad,
        );
        let _ = roster.connected(1, "Legion Go".to_owned(), true, DeviceKind::Gamepad);
        assert_eq!(roster.active(), Some(0));
        assert_eq!(roster.active_pad_name(), "Steam Virtual Gamepad");
    }

    #[test]
    fn reconnecting_the_active_gamepad_as_ignored_leaves_no_active_gamepad() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Legion Go".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(0, "Legion Go".to_owned(), true, DeviceKind::Gamepad);
        assert_eq!(roster.active(), None);
        assert!(roster.is_ignored(0));
    }

    #[test]
    fn a_removed_ignored_gamepad_is_no_longer_ignored() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Legion Go".to_owned(), true, DeviceKind::Gamepad);
        assert_eq!(roster.removed(0), fields("removed", "Legion Go", "gamepad"));
        assert!(!roster.is_ignored(0));
    }

    #[test]
    fn a_removed_gamepad_gives_a_removed_line_with_its_recorded_name() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Pad B".to_owned(), false, DeviceKind::Gamepad);
        assert_eq!(roster.removed(0), fields("removed", "Pad A", "gamepad"));
        assert_eq!(roster.removed(1), fields("removed", "Pad B", "gamepad"));
    }

    #[test]
    fn removing_a_gamepad_never_recorded_names_it_and_its_kind_unknown() {
        let mut roster = Roster::<usize>::default();
        assert_eq!(roster.removed(3), fields("removed", "unknown", "unknown"));
    }

    #[test]
    fn a_removed_line_names_the_kind_of_a_gamepad() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad".to_owned(), false, DeviceKind::Gamepad);
        assert_eq!(roster.removed(0), fields("removed", "Pad", "gamepad"));
    }

    #[test]
    fn a_removed_line_names_the_kind_of_an_other_device() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Touchscreen".to_owned(), false, DeviceKind::Other);
        assert_eq!(roster.removed(0), fields("removed", "Touchscreen", "other"));
    }

    #[test]
    fn a_removed_line_names_the_kind_of_a_reconnected_device_by_its_new_kind() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Device".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(0, "Device".to_owned(), false, DeviceKind::Other);
        assert_eq!(roster.removed(0), fields("removed", "Device", "other"));
    }

    #[test]
    fn a_reconnected_gamepad_is_removed_under_its_new_name() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Old Name".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(0, "New Name".to_owned(), false, DeviceKind::Gamepad);
        assert_eq!(roster.removed(0), fields("removed", "New Name", "gamepad"));
        assert_eq!(roster.removed(0), fields("removed", "unknown", "unknown"));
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
        let _ = roster.present(0, "Pad A".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Pad B".to_owned(), false, DeviceKind::Gamepad);
        assert_eq!(roster.active_pad_name(), "Pad B");
        assert_eq!(roster.active(), Some(1));
    }

    #[test]
    fn the_active_name_is_the_last_used_gamepad() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Pad B".to_owned(), false, DeviceKind::Gamepad);
        roster.used(0);
        assert_eq!(roster.active_pad_name(), "Pad A");
        assert_eq!(roster.active(), Some(0));
    }

    #[test]
    fn removing_the_active_gamepad_leaves_no_active_gamepad() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Pad B".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.removed(1);
        assert_eq!(roster.active_pad_name(), "none");
        assert_eq!(roster.active(), None);
    }

    #[test]
    fn removing_another_gamepad_keeps_the_active_one() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Pad B".to_owned(), false, DeviceKind::Gamepad);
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
    fn an_other_device_never_becomes_active_through_present_or_connected() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Touchscreen".to_owned(), false, DeviceKind::Other);
        assert_eq!(roster.active(), None);
        let _ = roster.connected(1, "Touchpad".to_owned(), false, DeviceKind::Other);
        assert_eq!(roster.active(), None);
    }

    #[test]
    fn using_an_other_device_leaves_the_active_gamepad_unchanged() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Touchscreen".to_owned(), false, DeviceKind::Other);
        assert_eq!(roster.active(), Some(0));
        roster.used(1);
        assert_eq!(roster.active(), Some(0));
        assert_eq!(roster.active_pad_name(), "Pad");
    }

    #[test]
    fn a_roster_of_only_other_devices_gives_no_active_pad_name() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Touchscreen".to_owned(), false, DeviceKind::Other);
        let _ = roster.connected(1, "Touchpad".to_owned(), false, DeviceKind::Other);
        roster.used(0);
        roster.used(1);
        assert_eq!(roster.active_pad_name(), "none");
        assert_eq!(roster.active(), None);
    }

    #[test]
    fn takes_input_is_false_for_an_other_device_and_an_ignored_one() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.present(1, "Touchscreen".to_owned(), false, DeviceKind::Other);
        let _ = roster.present(2, "Steam Pad".to_owned(), true, DeviceKind::Gamepad);
        assert!(roster.takes_input(0));
        assert!(!roster.takes_input(1));
        assert!(!roster.takes_input(2));
    }

    #[test]
    fn an_other_device_gives_no_action() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Touchscreen".to_owned(), false, DeviceKind::Other);
        assert_eq!(
            input_action(&mut roster, 1, Some(Button::DPadUp), Screen::Browse),
            None
        );
        assert_eq!(roster.active(), Some(0));
    }

    #[test]
    fn an_ignored_gamepad_gives_no_action() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Legion Go".to_owned(), true, DeviceKind::Gamepad);
        assert_eq!(
            input_action(&mut roster, 1, Some(Button::DPadUp), Screen::Browse),
            None
        );
        assert_eq!(roster.active(), Some(0));
    }

    #[test]
    fn a_gamepad_gives_the_action_of_its_button() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Pad B".to_owned(), false, DeviceKind::Gamepad);
        assert_eq!(
            input_action(&mut roster, 0, Some(Button::DPadUp), Screen::Browse),
            Some(Action::Up)
        );
        assert_eq!(roster.active(), Some(0));
    }

    #[test]
    fn a_bumper_press_gives_the_action_of_its_screen() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad".to_owned(), false, DeviceKind::Gamepad);
        let pressed = Some(Button::RightTrigger);
        assert_eq!(
            input_action(&mut roster, 0, pressed, Screen::Browse),
            Some(Action::PageDown)
        );
        assert_eq!(
            input_action(&mut roster, 0, pressed, Screen::Playing),
            Some(Action::VolumeUp)
        );
    }

    #[test]
    fn a_pressed_dpad_button_gives_its_action_during_playback() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad".to_owned(), false, DeviceKind::Gamepad);
        for (button, action) in [
            (Button::DPadUp, Action::Up),
            (Button::DPadDown, Action::Down),
            (Button::DPadLeft, Action::Left),
            (Button::DPadRight, Action::Right),
        ] {
            let acting = acting_button(false, button);
            assert_eq!(
                input_action(&mut roster, 0, acting, Screen::Playing),
                Some(action),
                "{button:?}"
            );
        }
    }

    #[test]
    fn a_repeated_dpad_button_gives_no_action_during_playback() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Pad B".to_owned(), false, DeviceKind::Gamepad);
        for button in [
            Button::DPadUp,
            Button::DPadDown,
            Button::DPadLeft,
            Button::DPadRight,
        ] {
            let acting = acting_button(true, button);
            assert_eq!(
                input_action(&mut roster, 0, acting, Screen::Playing),
                None,
                "{button:?}"
            );
        }
        assert_eq!(roster.active(), Some(0));
    }

    #[test]
    fn an_input_without_a_pressed_button_makes_its_gamepad_active_and_gives_no_action() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad A".to_owned(), false, DeviceKind::Gamepad);
        let _ = roster.connected(1, "Pad B".to_owned(), false, DeviceKind::Gamepad);
        assert_eq!(input_action(&mut roster, 0, None, Screen::Browse), None);
        assert_eq!(roster.active(), Some(0));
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
    fn start_maps_to_nothing() {
        assert_eq!(pad_button(Button::Start), None);
    }

    #[test]
    fn a_start_press_gives_no_action() {
        let mut roster = Roster::default();
        let _ = roster.present(0, "Pad".to_owned(), false, DeviceKind::Gamepad);
        assert_eq!(
            input_action(&mut roster, 0, Some(Button::Start), Screen::Browse),
            None
        );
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

    #[test]
    fn a_new_virtual_pad_is_active_after_the_old_one_is_removed() {
        let mut roster = Roster::default();
        let _ = roster.present(
            0,
            "Steam Virtual Gamepad".to_owned(),
            false,
            DeviceKind::Gamepad,
        );
        assert_eq!(
            roster.removed(0),
            fields("removed", "Steam Virtual Gamepad", "gamepad")
        );
        assert_eq!(
            roster.connected(
                1,
                "Steam Virtual Gamepad".to_owned(),
                false,
                DeviceKind::Gamepad
            ),
            added_fields("connected", "Steam Virtual Gamepad", "no", "gamepad")
        );
        assert_eq!(roster.active(), Some(1));
        assert_eq!(roster.active_pad_name(), "Steam Virtual Gamepad");
    }

    #[test]
    fn a_pad_and_its_virtual_pad_each_give_a_connected_line() {
        let mut roster = Roster::default();
        assert_eq!(
            roster.connected(0, "Pro Controller".to_owned(), false, DeviceKind::Gamepad),
            added_fields("connected", "Pro Controller", "no", "gamepad")
        );
        assert_eq!(
            roster.connected(
                1,
                "Steam Virtual Gamepad".to_owned(),
                false,
                DeviceKind::Gamepad
            ),
            added_fields("connected", "Steam Virtual Gamepad", "no", "gamepad")
        );
    }

    #[test]
    fn a_setup_error_runs_without_gamepads() {
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));
        let setup_error = gilrs::Error::Other(Box::new(std::io::Error::other("no input folder")));

        let mut pads = Pads::from_opened(Err(setup_error), Discovery::DevInput, report.clone());

        let lines = diag::lines_after_flush(&report, report_folder.path());
        assert!(
            lines
                .iter()
                .any(|line| line.ends_with("error: message=\"gamepad: no input folder\"")),
            "{lines:?}"
        );
        assert!(
            lines
                .iter()
                .any(|line| line.ends_with("gamepads: count=0 discovery=dev-input")),
            "{lines:?}"
        );
        assert!(pads.poll(Duration::ZERO, Screen::Browse).is_empty());
        assert_eq!(pads.active_name(), "none");
    }
}
