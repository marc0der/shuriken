//! Keyboard, gamepad and touch events to the shared `Action`.

use std::time::Duration;

use self::home::{HomeGesture, PressPoint, Touched};
use crate::app::{Action, Screen};

pub mod gamepad;
pub mod home;

/// The kind of device an action came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Keyboard,
    Gamepad,
    Touch,
}

impl Source {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Keyboard => "keyboard",
            Self::Gamepad => "gamepad",
            Self::Touch => "touch",
        }
    }
}

/// The Slint key text of F12, which asks for a test redraw (`specs/005-browse-screen.md`, FR-16).
/// It is no action, so `map_key` leaves it out.
pub const TEST_REDRAW_KEY: &str = "\u{F70F}";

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
        "w" => Some(Action::ToggleWatched),
        "q" => Some(Action::Quit),
        "-" => Some(Action::VolumeDown),
        "=" => Some(Action::VolumeUp),
        _ => None,
    }
}

/// Maps a Slint key event on `screen` to its action, as `map_key` does.
///
/// During playback, a `repeat` of a held arrow key acts on nothing
/// (`specs/027-chapter-seeks.md`, FR-4).
#[must_use]
pub fn map_key_press(text: &str, repeat: bool, screen: Screen) -> Option<Action> {
    let action = map_key(text)?;
    let arrow = matches!(
        action,
        Action::Up | Action::Down | Action::Left | Action::Right
    );
    if repeat && arrow && screen == Screen::Playing {
        return None;
    }
    Some(action)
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
    View,
    LeftBumper,
    RightBumper,
}

/// Maps a gamepad button pressed on `screen` to its action, per the gamepad column of
/// `rules/ui.md`. The bumpers page on the browse screen and change the volume during playback
/// (`specs/012-natural-controls.md`, FR-16).
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[must_use]
pub fn map_pad(button: PadButton, screen: Screen) -> Action {
    match (button, screen) {
        (PadButton::DPadUp, _) => Action::Up,
        (PadButton::DPadDown, _) => Action::Down,
        (PadButton::DPadLeft, _) => Action::Left,
        (PadButton::DPadRight, _) => Action::Right,
        (PadButton::South, _) => Action::Confirm,
        (PadButton::East, _) => Action::Back,
        (PadButton::North, _) => Action::ToggleInfo,
        (PadButton::West, _) => Action::ToggleWatched,
        (PadButton::View, _) => Action::Snapshot,
        (PadButton::LeftBumper, Screen::Browse) => Action::PageUp,
        (PadButton::RightBumper, Screen::Browse) => Action::PageDown,
        (PadButton::LeftBumper, Screen::Playing) => Action::VolumeDown,
        (PadButton::RightBumper, Screen::Playing) => Action::VolumeUp,
    }
}

/// Whether a gamepad's vendor and product ids appear in `ignore_list`, the comma-separated
/// `0xVVVV/0xPPPP` entries of `SDL_GAMECONTROLLER_IGNORE_DEVICES`.
#[must_use]
pub fn ignored_pad(vendor: u16, product: u16, ignore_list: &str) -> bool {
    ignore_list
        .split(',')
        .filter_map(parse_pad_ids)
        .any(|ids| ids == (vendor, product))
}

fn parse_pad_ids(entry: &str) -> Option<(u16, u16)> {
    let (vendor, product) = entry.split_once('/')?;
    Some((parse_hex_id(vendor)?, parse_hex_id(product)?))
}

fn parse_hex_id(text: &str) -> Option<u16> {
    let text = text.trim();
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))?;
    u16::from_str_radix(digits, 16).ok()
}

const STICK_DEAD_ZONE: f32 = 0.5;
const STICK_REPEAT_DELAY: Duration = Duration::from_millis(350);
const STICK_REPEAT_INTERVAL: Duration = Duration::from_millis(110);

/// Turns the left stick's X and Y values into moves with auto-repeat, per `rules/ui.md`, RULE-102.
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
    /// Takes the stick's X and Y values (right and up are positive) at `now`, a time since a
    /// fixed start, and returns the move due at that time along the axis pushed farther.
    #[must_use]
    pub fn update(&mut self, x: f32, y: f32, now: Duration) -> Option<Action> {
        let Some(action) = stick_direction(x, y) else {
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

fn stick_direction(x: f32, y: f32) -> Option<Action> {
    let (value, positive, negative) = if y.abs() >= x.abs() {
        (y, Action::MoveUp, Action::MoveDown)
    } else {
        (x, Action::MoveRight, Action::MoveLeft)
    };
    if value >= STICK_DEAD_ZONE {
        Some(positive)
    } else if value <= -STICK_DEAD_ZONE {
        Some(negative)
    } else {
        None
    }
}

const DRAG_THRESHOLD_PITCHES: f32 = 0.25;

/// How long a touch on a card or a film tile is held, without a drag, before it toggles it
/// (`specs/007-watch-progress.md`, FR-16).
const LONG_PRESS: Duration = Duration::from_millis(500);

/// The part of the browse screen a touch reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchStrip {
    /// The home screen's rows, which scroll sideways, and its page, which scrolls up and down.
    Home,
    /// The episode grid, which scrolls up and down.
    Grid,
}

/// Turns pointer positions on the episode grid into taps, drags and long presses. Positions are
/// in card pitches from the grid's first visible row and column: `along` the grid's scroll
/// direction, and `across` it.
#[derive(Debug, Default)]
struct DragGesture {
    press: Option<Press>,
}

#[derive(Debug, Clone, Copy)]
struct Press {
    along: f32,
    across: f32,
    dragging: bool,
    scrolled_from: f32,
    at: Duration,
    long_pressed: bool,
}

impl DragGesture {
    /// Starts a press at `at`, a time since a fixed start.
    fn press(&mut self, along: f32, across: f32, at: Duration) {
        self.press = Some(Press {
            along,
            across,
            dragging: false,
            scrolled_from: along,
            at,
            long_pressed: false,
        });
    }

    /// Returns the long press of the card under a press once it has been held `LONG_PRESS` at
    /// `now` without a drag, and nothing after that. The press then scrolls and taps nothing.
    #[must_use]
    fn long_press(&mut self, now: Duration) -> Option<Action> {
        let press = self.press.as_mut()?;
        if press.dragging || press.long_pressed || now.saturating_sub(press.at) < LONG_PRESS {
            return None;
        }
        press.long_pressed = true;
        Some(Action::LongPressCard(
            item_at(press.along),
            item_at(press.across),
        ))
    }

    /// Returns a scroll by the whole rows the pointer moved back along the grid since the last
    /// scroll, positive towards later rows. A press that moves across the grid before it drags
    /// is cancelled, so its release taps nothing. A press that has long pressed scrolls nothing.
    #[must_use]
    fn moved(&mut self, along: f32, across: f32) -> Option<Action> {
        let press = self.press.as_mut()?;
        if press.long_pressed {
            return None;
        }
        if !press.dragging && (along - press.along).abs() > DRAG_THRESHOLD_PITCHES {
            press.dragging = true;
        }
        if !press.dragging {
            if (across - press.across).abs() > DRAG_THRESHOLD_PITCHES {
                self.press = None;
            }
            return None;
        }
        scrolled_items(&mut press.scrolled_from, along).map(Action::ScrollGrid)
    }

    #[must_use]
    fn release(&mut self) -> Option<Action> {
        let press = self.press.take()?;
        if press.long_pressed {
            return None;
        }
        Some(if press.dragging {
            Action::GridDragEnded
        } else {
            Action::TapCard(item_at(press.along), item_at(press.across))
        })
    }
}

/// The home screen's touch gesture and the episode grid's, each reached through its `TouchStrip`.
#[derive(Debug, Default)]
pub struct Gestures {
    home: HomeGesture,
    grid: DragGesture,
}

impl Gestures {
    /// Starts a press on the home screen at `point` and at `at`, a time since a fixed start, on
    /// `target` or on no row.
    pub fn press_home(&mut self, target: Option<Touched>, point: PressPoint, at: Duration) {
        self.home.press(target, point, at);
    }

    /// Starts a press on the grid at `at`, a time since a fixed start. `row` and `column` are the
    /// pointer's position in card pitches from the grid's first visible row and column.
    pub fn press_grid(&mut self, row: f32, column: f32, at: Duration) {
        self.grid.press(row, column, at);
    }

    /// Returns the scroll that a move on `strip` makes, if any. `along` and `across` are the
    /// pointer's position: `x` and `y` of `PressPoint` on the home screen, `row` and `column` on
    /// the grid.
    #[must_use]
    pub fn moved(&mut self, strip: TouchStrip, along: f32, across: f32) -> Option<Action> {
        match strip {
            TouchStrip::Home => self.home.moved(along, across),
            TouchStrip::Grid => self.grid.moved(along, across),
        }
    }

    /// Returns the tap or the drag end that releasing `strip` makes, if any.
    #[must_use]
    pub fn release(&mut self, strip: TouchStrip) -> Option<Action> {
        match strip {
            TouchStrip::Home => self.home.release(),
            TouchStrip::Grid => self.grid.release(),
        }
    }

    /// Returns the long press of a held home tile or card once it has been held long enough at
    /// `now`.
    #[must_use]
    pub fn long_press(&mut self, now: Duration) -> Option<Action> {
        self.home
            .long_press(now)
            .or_else(|| self.grid.long_press(now))
    }
}

/// The item under a position in item pitches, taking a position before the first as the first.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounds down; NaN and positions before the first give 0, saturates at usize::MAX"
)]
fn item_at(position: f32) -> usize {
    position.max(0.0).floor() as usize
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "rounds toward zero; NaN gives 0, saturates at i32::MIN and i32::MAX"
)]
fn whole_items(items: f32) -> i32 {
    items as i32
}

/// Returns the whole items the pointer moved back from `scrolled_from` to `position`, positive
/// towards later items, and moves `scrolled_from` on by them.
fn scrolled_items(scrolled_from: &mut f32, position: f32) -> Option<i32> {
    let items = (*scrolled_from - position).trunc();
    if items == 0.0 {
        return None;
    }
    *scrolled_from -= items;
    Some(whole_items(items))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_items_pins_every_input() {
        assert_eq!(whole_items(2.9), 2);
        assert_eq!(whole_items(-2.9), -2);
        assert_eq!(whole_items(f32::NAN), 0);
        assert_eq!(whole_items(f32::INFINITY), i32::MAX);
        assert_eq!(whole_items(f32::NEG_INFINITY), i32::MIN);
    }

    #[test]
    fn item_at_pins_every_input() {
        assert_eq!(item_at(f32::NAN), 0);
        assert_eq!(item_at(-2.5), 0);
        assert_eq!(item_at(f32::INFINITY), usize::MAX);
    }

    fn tap_at(along: f32, across: f32) -> Option<Action> {
        let mut gesture = DragGesture::default();
        gesture.press(along, across, at(0));
        gesture.release()
    }

    #[test]
    fn grid_tap_gives_its_row_and_column() {
        assert_eq!(tap_at(2.7, 1.3), Some(Action::TapCard(2, 1)));
    }

    #[test]
    fn tap_before_the_first_item_taps_the_first_item() {
        assert_eq!(tap_at(-0.1, -0.2), Some(Action::TapCard(0, 0)));
    }

    #[test]
    fn move_within_a_quarter_item_keeps_the_tap() {
        let mut gesture = DragGesture::default();
        gesture.press(1.5, 2.5, at(0));
        assert_eq!(gesture.moved(1.75, 2.75), None);
        assert_eq!(gesture.moved(1.25, 2.25), None);
        assert_eq!(gesture.release(), Some(Action::TapCard(1, 2)));
    }

    #[test]
    fn move_across_the_strip_cancels_the_tap() {
        let mut gesture = DragGesture::default();
        gesture.press(1.5, 2.5, at(0));
        assert_eq!(gesture.moved(1.5, 2.8), None);
        assert_eq!(gesture.moved(4.0, 2.8), None);
        assert_eq!(gesture.release(), None);
    }

    #[test]
    fn move_across_the_strip_after_a_drag_keeps_the_drag() {
        let mut gesture = DragGesture::default();
        gesture.press(5.0, 0.5, at(0));
        assert_eq!(gesture.moved(3.9, 0.5), Some(Action::ScrollGrid(1)));
        assert_eq!(gesture.moved(2.9, 3.0), Some(Action::ScrollGrid(1)));
        assert_eq!(gesture.release(), Some(Action::GridDragEnded));
    }

    #[test]
    fn move_past_a_quarter_item_starts_a_drag() {
        let mut gesture = DragGesture::default();
        gesture.press(1.5, 0.5, at(0));
        assert_eq!(gesture.moved(1.8, 0.5), None);
        assert_eq!(gesture.release(), Some(Action::GridDragEnded));
    }

    #[test]
    fn drag_back_scrolls_forward_by_whole_items() {
        let mut gesture = DragGesture::default();
        gesture.press(5.0, 0.5, at(0));
        assert_eq!(gesture.moved(4.5, 0.5), None);
        assert_eq!(gesture.moved(3.9, 0.5), Some(Action::ScrollGrid(1)));
        assert_eq!(gesture.moved(3.5, 0.5), None);
        assert_eq!(gesture.moved(1.0, 0.5), Some(Action::ScrollGrid(3)));
    }

    #[test]
    fn drag_forward_scrolls_back_by_whole_items() {
        let mut gesture = DragGesture::default();
        gesture.press(1.0, 0.5, at(0));
        assert_eq!(gesture.moved(2.5, 0.5), Some(Action::ScrollGrid(-1)));
        assert_eq!(gesture.moved(4.0, 0.5), Some(Action::ScrollGrid(-2)));
    }

    #[test]
    fn drag_back_past_its_last_scroll_scrolls_the_other_way() {
        let mut gesture = DragGesture::default();
        gesture.press(5.0, 0.5, at(0));
        assert_eq!(gesture.moved(3.0, 0.5), Some(Action::ScrollGrid(2)));
        assert_eq!(gesture.moved(4.0, 0.5), Some(Action::ScrollGrid(-1)));
    }

    #[test]
    fn release_after_a_drag_ends_the_drag() {
        let mut gesture = DragGesture::default();
        gesture.press(5.0, 0.5, at(0));
        let _ = gesture.moved(2.0, 0.5);
        assert_eq!(gesture.release(), Some(Action::GridDragEnded));
    }

    #[test]
    fn press_after_a_drag_starts_a_new_tap() {
        let mut gesture = DragGesture::default();
        gesture.press(5.0, 0.5, at(0));
        let _ = gesture.moved(2.0, 0.5);
        gesture.press(3.2, 1.7, at(0));
        assert_eq!(gesture.release(), Some(Action::TapCard(3, 1)));
    }

    #[test]
    fn move_and_release_without_a_press_do_nothing() {
        let mut gesture = DragGesture::default();
        assert_eq!(gesture.moved(3.0, 0.5), None);
        assert_eq!(gesture.release(), None);
    }

    #[test]
    fn release_forgets_the_press() {
        let mut gesture = DragGesture::default();
        gesture.press(1.0, 0.5, at(0));
        let _ = gesture.release();
        assert_eq!(gesture.moved(4.0, 0.5), None);
        assert_eq!(gesture.release(), None);
    }

    fn at(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn grid_pressed(along: f32, across: f32, pressed_at: u64) -> DragGesture {
        let mut gesture = DragGesture::default();
        gesture.press(along, across, at(pressed_at));
        gesture
    }

    #[test]
    fn grid_press_held_500_ms_gives_a_long_press_but_not_at_499() {
        let mut gesture = grid_pressed(1.5, 0.5, 0);

        assert_eq!(gesture.long_press(at(499)), None);
        assert_eq!(
            gesture.long_press(at(500)),
            Some(Action::LongPressCard(1, 0))
        );
    }

    #[test]
    fn long_press_counts_from_the_press() {
        let mut gesture = grid_pressed(1.5, 0.5, 2_000);

        assert_eq!(gesture.long_press(at(2_499)), None);
        assert_eq!(
            gesture.long_press(at(2_500)),
            Some(Action::LongPressCard(1, 0))
        );
    }

    #[test]
    fn long_press_gives_the_card_the_press_started_on() {
        let mut gesture = grid_pressed(2.7, 1.3, 0);
        let _ = gesture.moved(2.8, 1.4);

        assert_eq!(
            gesture.long_press(at(600)),
            Some(Action::LongPressCard(2, 1))
        );
    }

    #[test]
    fn long_press_acts_once_per_press() {
        let mut gesture = grid_pressed(0.5, 0.5, 0);
        assert!(gesture.long_press(at(500)).is_some());

        assert_eq!(gesture.long_press(at(501)), None);
        assert_eq!(gesture.long_press(at(5_000)), None);
    }

    #[test]
    fn a_press_after_a_long_press_can_long_press_and_tap() {
        let mut gesture = grid_pressed(0.5, 0.5, 0);
        let _ = gesture.long_press(at(500));
        let _ = gesture.release();

        gesture.press(3.2, 1.7, at(1_000));
        assert_eq!(gesture.long_press(at(1_499)), None);
        assert_eq!(gesture.release(), Some(Action::TapCard(3, 1)));

        gesture.press(3.2, 1.7, at(2_000));
        assert_eq!(
            gesture.long_press(at(2_500)),
            Some(Action::LongPressCard(3, 1))
        );
    }

    #[test]
    fn a_small_move_before_500_ms_keeps_the_long_press() {
        let mut gesture = grid_pressed(1.5, 0.5, 0);
        assert_eq!(gesture.moved(1.75, 0.75), None);

        assert_eq!(
            gesture.long_press(at(500)),
            Some(Action::LongPressCard(1, 0))
        );
    }

    #[test]
    fn a_drag_before_500_ms_is_no_long_press() {
        let mut gesture = grid_pressed(5.0, 0.5, 0);
        assert_eq!(gesture.moved(3.9, 0.5), Some(Action::ScrollGrid(1)));

        assert_eq!(gesture.long_press(at(499)), None);
        assert_eq!(gesture.long_press(at(500)), None);
        assert_eq!(gesture.long_press(at(5_000)), None);
        assert_eq!(gesture.release(), Some(Action::GridDragEnded));
    }

    #[test]
    fn a_move_across_the_grid_before_500_ms_is_no_long_press() {
        let mut gesture = grid_pressed(1.5, 0.5, 0);
        assert_eq!(gesture.moved(1.5, 0.8), None);

        assert_eq!(gesture.long_press(at(500)), None);
    }

    #[test]
    fn a_long_press_scrolls_and_taps_nothing_after_it() {
        let mut gesture = grid_pressed(5.0, 0.5, 0);
        assert!(gesture.long_press(at(500)).is_some());

        assert_eq!(gesture.moved(3.0, 0.5), None);
        assert_eq!(gesture.moved(1.0, 3.0), None);
        assert_eq!(gesture.release(), None);
    }

    #[test]
    fn a_press_after_a_long_press_still_drags() {
        let mut gesture = grid_pressed(5.0, 0.5, 0);
        let _ = gesture.long_press(at(500));
        let _ = gesture.moved(1.0, 0.5);
        let _ = gesture.release();

        gesture.press(5.0, 0.5, at(1_000));

        assert_eq!(gesture.moved(3.9, 0.5), Some(Action::ScrollGrid(1)));
        assert_eq!(gesture.release(), Some(Action::GridDragEnded));
    }

    #[test]
    fn long_press_without_a_press_or_after_a_release_gives_nothing() {
        let mut gesture = DragGesture::default();
        assert_eq!(gesture.long_press(at(5_000)), None);

        gesture.press(1.0, 0.5, at(0));
        let _ = gesture.release();
        assert_eq!(gesture.long_press(at(5_000)), None);
    }

    fn home_pressed(target: Option<Touched>, x: f32, y: f32, gestures: &mut Gestures) {
        let point = PressPoint {
            x,
            y,
            line_pitch: 1.0,
        };
        gestures.press_home(target, point, at(0));
    }

    fn series_tile() -> Option<Touched> {
        Touched::from_window(1, 2, false)
    }

    fn film_tile() -> Option<Touched> {
        Touched::from_window(3, 4, true)
    }

    #[test]
    fn gestures_press_and_release_reach_the_gesture_of_their_strip() {
        let mut gestures = Gestures::default();

        home_pressed(series_tile(), 2.7, 0.4, &mut gestures);
        assert_eq!(gestures.release(TouchStrip::Grid), None);
        assert_eq!(
            gestures.release(TouchStrip::Home),
            Some(Action::TapHomeTile(1, 2))
        );

        gestures.press_grid(2.7, 1.3, at(0));
        assert_eq!(gestures.release(TouchStrip::Home), None);
        assert_eq!(
            gestures.release(TouchStrip::Grid),
            Some(Action::TapCard(2, 1))
        );
    }

    #[test]
    fn gestures_moved_reaches_the_gesture_of_its_strip() {
        let mut gestures = Gestures::default();
        home_pressed(series_tile(), 3.0, 8.0, &mut gestures);
        assert_eq!(gestures.moved(TouchStrip::Grid, 1.0, 8.0), None);
        assert_eq!(
            gestures.moved(TouchStrip::Home, 1.0, 8.0),
            Some(Action::ScrollRow(1, 2))
        );
        assert_eq!(
            gestures.release(TouchStrip::Home),
            Some(Action::RowDragEnded(1))
        );

        gestures.press_grid(3.0, 0.5, at(0));
        assert_eq!(gestures.moved(TouchStrip::Home, 1.0, 0.5), None);
        assert_eq!(
            gestures.moved(TouchStrip::Grid, 1.0, 0.5),
            Some(Action::ScrollGrid(2))
        );
        assert_eq!(
            gestures.release(TouchStrip::Grid),
            Some(Action::GridDragEnded)
        );
    }

    #[test]
    fn gestures_press_home_hands_the_line_pitch_to_the_home_gesture() {
        let mut gestures = Gestures::default();
        let point = PressPoint {
            x: 5.0,
            y: 5.0,
            line_pitch: 1.5,
        };
        gestures.press_home(series_tile(), point, at(0));

        assert_eq!(gestures.moved(TouchStrip::Home, 5.4, 5.3), None);
        assert_eq!(
            gestures.release(TouchStrip::Home),
            Some(Action::PageDragEnded)
        );
    }

    #[test]
    fn gestures_long_press_reaches_the_home_gesture_and_the_grid_gesture() {
        let mut gestures = Gestures::default();
        home_pressed(series_tile(), 1.2, 0.4, &mut gestures);
        assert_eq!(gestures.long_press(at(5_000)), None);
        let _ = gestures.release(TouchStrip::Home);

        home_pressed(film_tile(), 1.2, 0.4, &mut gestures);
        assert_eq!(
            gestures.long_press(at(500)),
            Some(Action::LongPressTile(3, 4))
        );
        assert_eq!(gestures.release(TouchStrip::Home), None);

        gestures.press_grid(2.7, 1.3, at(0));
        assert_eq!(
            gestures.long_press(at(500)),
            Some(Action::LongPressCard(2, 1))
        );
        assert_eq!(gestures.release(TouchStrip::Grid), None);
    }

    fn moves_between(stick: &mut StickRepeat, x: f32, y: f32, from: u64, to: u64) -> Vec<u64> {
        (from..=to)
            .filter(|&millis| stick.update(x, y, at(millis)).is_some())
            .collect()
    }

    /// Each stick move with an (x, y) that gives it.
    const STICK_MOVES: [(Action, f32, f32); 4] = [
        (Action::MoveUp, 0.0, 1.0),
        (Action::MoveDown, 0.0, -1.0),
        (Action::MoveLeft, -1.0, 0.0),
        (Action::MoveRight, 1.0, 0.0),
    ];

    #[test]
    fn stick_up_moves_up_at_once() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(0.0, 1.0, at(1000)), Some(Action::MoveUp));
    }

    #[test]
    fn stick_down_moves_down_at_once() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(0.0, -1.0, at(1000)), Some(Action::MoveDown));
    }

    #[test]
    fn stick_left_moves_left_at_once() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(-1.0, 0.0, at(1000)), Some(Action::MoveLeft));
    }

    #[test]
    fn stick_right_moves_right_at_once() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(1.0, 0.0, at(1000)), Some(Action::MoveRight));
    }

    #[test]
    fn stick_diagonal_moves_along_the_farther_axis() {
        let cases = [
            (0.9, 0.6, Action::MoveRight),
            (-0.9, -0.6, Action::MoveLeft),
            (0.6, 0.9, Action::MoveUp),
            (-0.6, -0.9, Action::MoveDown),
            (0.7, -0.4, Action::MoveRight),
            (-0.4, 0.7, Action::MoveUp),
        ];
        for (x, y, action) in cases {
            let mut stick = StickRepeat::default();
            assert_eq!(stick.update(x, y, at(0)), Some(action), "({x}, {y})");
        }
    }

    #[test]
    fn stick_tie_moves_up_or_down() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(0.8, 0.8, at(0)), Some(Action::MoveUp));
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(-0.8, -0.8, at(0)), Some(Action::MoveDown));
    }

    #[test]
    fn stick_farther_axis_inside_dead_zone_does_not_move() {
        let mut stick = StickRepeat::default();
        assert_eq!(
            moves_between(&mut stick, 0.3, 0.45, 0, 1000),
            Vec::<u64>::new()
        );
    }

    #[test]
    fn stick_at_half_travel_leaves_the_dead_zone() {
        for (action, x, y) in STICK_MOVES {
            let mut stick = StickRepeat::default();
            assert_eq!(stick.update(x * 0.5, y * 0.5, at(0)), Some(action));
        }
    }

    #[test]
    fn stick_inside_dead_zone_does_not_move() {
        let mut stick = StickRepeat::default();
        for (_, x, y) in STICK_MOVES {
            assert_eq!(
                moves_between(&mut stick, x * 0.49, y * 0.49, 0, 1000),
                Vec::<u64>::new()
            );
        }
    }

    #[test]
    fn stick_repeats_after_350_ms_then_every_110_ms() {
        for (_, x, y) in STICK_MOVES {
            let mut stick = StickRepeat::default();
            assert_eq!(
                moves_between(&mut stick, x, y, 1000, 1700),
                vec![1000, 1350, 1460, 1570, 1680]
            );
        }
    }

    #[test]
    fn stick_repeat_keeps_the_held_direction() {
        for (action, x, y) in STICK_MOVES {
            let mut stick = StickRepeat::default();
            assert_eq!(stick.update(x, y, at(0)), Some(action));
            assert_eq!(stick.update(x, y, at(350)), Some(action));
            assert_eq!(stick.update(x, y, at(460)), Some(action));
        }
    }

    #[test]
    fn stick_released_into_dead_zone_restarts_the_delay() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(0.0, 1.0, at(0)), Some(Action::MoveUp));
        assert_eq!(stick.update(0.0, 0.0, at(100)), None);
        assert_eq!(
            moves_between(&mut stick, 0.0, 1.0, 200, 600),
            vec![200, 550]
        );
    }

    #[test]
    fn stick_direction_change_moves_at_once_and_restarts_the_delay() {
        for (first, first_x, first_y) in STICK_MOVES {
            for (second, x, y) in STICK_MOVES.into_iter().filter(|&(a, ..)| a != first) {
                let mut stick = StickRepeat::default();
                assert_eq!(stick.update(first_x, first_y, at(0)), Some(first));
                assert_eq!(
                    stick.update(x, y, at(100)),
                    Some(second),
                    "{first:?} to {second:?}"
                );
                assert_eq!(
                    moves_between(&mut stick, x, y, 101, 500),
                    vec![450],
                    "{first:?} to {second:?}"
                );
            }
        }
    }

    #[test]
    fn stick_repeat_skips_repeats_missed_during_a_stall() {
        let mut stick = StickRepeat::default();
        assert_eq!(stick.update(0.0, 1.0, at(0)), Some(Action::MoveUp));
        assert_eq!(
            moves_between(&mut stick, 0.0, 1.0, 1000, 1200),
            vec![1000, 1110]
        );
    }

    #[test]
    fn a_listed_pad_is_ignored() {
        assert!(ignored_pad(0x17ef, 0x6182, "0x17ef/0x6182"));
    }

    #[test]
    fn an_unlisted_pad_is_not_ignored() {
        assert!(!ignored_pad(0x28de, 0x11ff, "0x17ef/0x6182"));
        assert!(!ignored_pad(0x17ef, 0x11ff, "0x17ef/0x6182"));
        assert!(!ignored_pad(0x28de, 0x6182, "0x17ef/0x6182"));
    }

    #[test]
    fn an_empty_list_ignores_no_pad() {
        assert!(!ignored_pad(0x17ef, 0x6182, ""));
    }

    #[test]
    fn every_entry_of_a_list_of_two_is_ignored() {
        let list = "0x045e/0x028e,0x17ef/0x6182,";
        assert!(ignored_pad(0x045e, 0x028e, list));
        assert!(ignored_pad(0x17ef, 0x6182, list));
        assert!(!ignored_pad(0x045e, 0x6182, list));
    }

    #[test]
    fn list_entries_match_ignoring_case() {
        assert!(ignored_pad(0x17ef, 0x618a, "0X17EF/0x618A"));
    }

    #[test]
    fn sources_have_lowercase_names() {
        assert_eq!(Source::Keyboard.as_str(), "keyboard");
        assert_eq!(Source::Gamepad.as_str(), "gamepad");
        assert_eq!(Source::Touch.as_str(), "touch");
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
    fn w_maps_to_toggle_watched() {
        assert_eq!(map_key("w"), Some(Action::ToggleWatched));
    }

    #[test]
    fn q_maps_to_quit() {
        assert_eq!(map_key("q"), Some(Action::Quit));
    }

    #[test]
    fn f12_the_test_redraw_key_maps_to_no_action() {
        assert_eq!(TEST_REDRAW_KEY, "\u{F70F}");
        assert_eq!(map_key(TEST_REDRAW_KEY), None);
    }

    #[test]
    fn unmapped_key_maps_to_no_action() {
        assert_eq!(map_key("a"), None);
        assert_eq!(map_key(""), None);
    }

    #[test]
    fn minus_maps_to_volume_down() {
        assert_eq!(map_key("-"), Some(Action::VolumeDown));
    }

    #[test]
    fn equals_maps_to_volume_up() {
        assert_eq!(map_key("="), Some(Action::VolumeUp));
    }

    const SCREENS: [Screen; 2] = [Screen::Browse, Screen::Playing];

    const ARROW_KEYS: [(&str, Action); 4] = [
        ("\u{F700}", Action::Up),
        ("\u{F701}", Action::Down),
        ("\u{F702}", Action::Left),
        ("\u{F703}", Action::Right),
    ];

    #[test]
    fn map_key_press_ignores_a_repeated_arrow_during_playback() {
        for (text, action) in ARROW_KEYS {
            assert_eq!(
                map_key_press(text, true, Screen::Playing),
                None,
                "{action:?}"
            );
        }
    }

    #[test]
    fn map_key_press_keeps_a_repeated_arrow_on_the_browse_screen() {
        for (text, action) in ARROW_KEYS {
            assert_eq!(map_key_press(text, true, Screen::Browse), Some(action));
        }
    }

    #[test]
    fn map_key_press_acts_on_the_first_press_of_an_arrow() {
        for screen in SCREENS {
            for (text, action) in ARROW_KEYS {
                assert_eq!(
                    map_key_press(text, false, screen),
                    Some(action),
                    "{screen:?}"
                );
            }
        }
    }

    #[test]
    fn map_key_press_keeps_a_repeated_key_that_is_no_arrow() {
        for screen in SCREENS {
            assert_eq!(
                map_key_press("=", true, screen),
                Some(Action::VolumeUp),
                "{screen:?}"
            );
            assert_eq!(
                map_key_press("\u{F72D}", true, screen),
                Some(Action::PageDown),
                "{screen:?}"
            );
        }
    }

    #[test]
    fn map_key_press_maps_an_unmapped_key_to_no_action() {
        assert_eq!(map_key_press("a", false, Screen::Playing), None);
    }

    #[test]
    fn dpad_up_maps_to_up() {
        for screen in SCREENS {
            assert_eq!(map_pad(PadButton::DPadUp, screen), Action::Up, "{screen:?}");
        }
    }

    #[test]
    fn dpad_down_maps_to_down() {
        for screen in SCREENS {
            assert_eq!(
                map_pad(PadButton::DPadDown, screen),
                Action::Down,
                "{screen:?}"
            );
        }
    }

    #[test]
    fn dpad_left_maps_to_left() {
        for screen in SCREENS {
            assert_eq!(
                map_pad(PadButton::DPadLeft, screen),
                Action::Left,
                "{screen:?}"
            );
        }
    }

    #[test]
    fn dpad_right_maps_to_right() {
        for screen in SCREENS {
            assert_eq!(
                map_pad(PadButton::DPadRight, screen),
                Action::Right,
                "{screen:?}"
            );
        }
    }

    #[test]
    fn south_maps_to_confirm() {
        for screen in SCREENS {
            assert_eq!(
                map_pad(PadButton::South, screen),
                Action::Confirm,
                "{screen:?}"
            );
        }
    }

    #[test]
    fn east_maps_to_back() {
        for screen in SCREENS {
            assert_eq!(map_pad(PadButton::East, screen), Action::Back, "{screen:?}");
        }
    }

    #[test]
    fn north_maps_to_toggle_info() {
        for screen in SCREENS {
            assert_eq!(
                map_pad(PadButton::North, screen),
                Action::ToggleInfo,
                "{screen:?}"
            );
        }
    }

    #[test]
    fn west_maps_to_toggle_watched() {
        for screen in SCREENS {
            assert_eq!(
                map_pad(PadButton::West, screen),
                Action::ToggleWatched,
                "{screen:?}"
            );
        }
    }

    #[test]
    fn view_maps_to_snapshot() {
        for screen in SCREENS {
            assert_eq!(
                map_pad(PadButton::View, screen),
                Action::Snapshot,
                "{screen:?}"
            );
        }
    }

    #[test]
    fn left_bumper_maps_to_page_up_on_the_browse_screen() {
        assert_eq!(
            map_pad(PadButton::LeftBumper, Screen::Browse),
            Action::PageUp
        );
    }

    #[test]
    fn right_bumper_maps_to_page_down_on_the_browse_screen() {
        assert_eq!(
            map_pad(PadButton::RightBumper, Screen::Browse),
            Action::PageDown
        );
    }

    #[test]
    fn left_bumper_maps_to_volume_down_during_playback() {
        assert_eq!(
            map_pad(PadButton::LeftBumper, Screen::Playing),
            Action::VolumeDown
        );
    }

    #[test]
    fn right_bumper_maps_to_volume_up_during_playback() {
        assert_eq!(
            map_pad(PadButton::RightBumper, Screen::Playing),
            Action::VolumeUp
        );
    }
}
