//! Touch on the home screen: a press on a tile becomes a tap or a long press
//! (`specs/026-home-screen.md, FR-11`).

use std::time::Duration;

use super::LONG_PRESS;
use crate::app::Action;

/// The tile of the home screen under a press.
#[derive(Debug, Clone, Copy)]
pub struct Touched {
    /// The row among `HomeView::rows`.
    pub row: usize,
    /// The tile among that row's shown tiles.
    pub tile: usize,
    pub film: bool,
}

/// Turns a press on the home screen into a tap on the tile under it, or a long press on a film's
/// tile. The window works out which tile that is.
#[derive(Debug, Default)]
pub struct HomeGesture {
    press: Option<Press>,
}

#[derive(Debug, Clone, Copy)]
struct Press {
    target: Option<Touched>,
    #[expect(dead_code, reason = "a drag measures its distance from here")]
    start: (f32, f32),
    at: Duration,
    phase: Phase,
}

#[derive(Debug, Clone, Copy)]
enum Phase {
    Held,
    LongPressed,
}

impl HomeGesture {
    /// Starts a press at `at`, a time since a fixed start, on `target`, or on no tile. `x` and `y`
    /// are the pointer's position in tile pitches from the window's top left corner.
    pub fn press(&mut self, target: Option<Touched>, x: f32, y: f32, at: Duration) {
        self.press = Some(Press {
            target,
            start: (x, y),
            at,
            phase: Phase::Held,
        });
    }

    /// Returns the long press of the film under a press once it has been held `LONG_PRESS` at
    /// `now`, and nothing after that. A press on a series tile or on no tile never long presses.
    #[must_use]
    pub fn long_press(&mut self, now: Duration) -> Option<Action> {
        let press = self.press.as_mut()?;
        let target = press.target.filter(|target| target.film)?;
        if !matches!(press.phase, Phase::Held) || now.saturating_sub(press.at) < LONG_PRESS {
            return None;
        }
        press.phase = Phase::LongPressed;
        Some(Action::LongPressTile(target.row, target.tile))
    }

    /// Returns the tap that releasing a press on a tile makes. A press that long pressed, and a
    /// press on no tile, tap nothing.
    #[must_use]
    pub fn release(&mut self) -> Option<Action> {
        let press = self.press.take()?;
        if matches!(press.phase, Phase::LongPressed) {
            return None;
        }
        let target = press.target?;
        Some(Action::TapHomeTile(target.row, target.tile))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn series_tile() -> Touched {
        Touched {
            row: 1,
            tile: 2,
            film: false,
        }
    }

    fn film_tile() -> Touched {
        Touched {
            row: 3,
            tile: 4,
            film: true,
        }
    }

    fn pressed(target: Option<Touched>, pressed_at: u64) -> HomeGesture {
        let mut gesture = HomeGesture::default();
        gesture.press(target, 1.5, 2.5, at(pressed_at));
        gesture
    }

    #[test]
    fn releasing_a_press_on_a_series_tile_taps_its_row_and_tile() {
        let mut gesture = pressed(Some(series_tile()), 0);

        assert_eq!(gesture.release(), Some(Action::TapHomeTile(1, 2)));
    }

    #[test]
    fn releasing_a_press_on_a_film_tile_taps_its_row_and_tile() {
        let mut gesture = pressed(Some(film_tile()), 0);

        assert_eq!(gesture.release(), Some(Action::TapHomeTile(3, 4)));
    }

    #[test]
    fn releasing_a_press_on_no_tile_taps_nothing() {
        let mut gesture = pressed(None, 0);

        assert_eq!(gesture.release(), None);
    }

    #[test]
    fn release_forgets_the_press() {
        let mut gesture = pressed(Some(film_tile()), 0);
        let _ = gesture.release();

        assert_eq!(gesture.release(), None);
        assert_eq!(gesture.long_press(at(5_000)), None);
    }

    #[test]
    fn release_without_a_press_taps_nothing() {
        assert_eq!(HomeGesture::default().release(), None);
    }

    #[test]
    fn a_film_held_500_ms_long_presses_but_not_at_499() {
        let mut gesture = pressed(Some(film_tile()), 0);

        assert_eq!(gesture.long_press(at(499)), None);
        assert_eq!(
            gesture.long_press(at(500)),
            Some(Action::LongPressTile(3, 4))
        );
    }

    #[test]
    fn a_long_press_counts_from_the_press() {
        let mut gesture = pressed(Some(film_tile()), 2_000);

        assert_eq!(gesture.long_press(at(2_499)), None);
        assert_eq!(
            gesture.long_press(at(2_500)),
            Some(Action::LongPressTile(3, 4))
        );
    }

    #[test]
    fn a_long_press_acts_once_per_press() {
        let mut gesture = pressed(Some(film_tile()), 0);
        assert!(gesture.long_press(at(500)).is_some());

        assert_eq!(gesture.long_press(at(501)), None);
        assert_eq!(gesture.long_press(at(5_000)), None);
    }

    #[test]
    fn releasing_a_long_press_taps_nothing() {
        let mut gesture = pressed(Some(film_tile()), 0);
        let _ = gesture.long_press(at(500));

        assert_eq!(gesture.release(), None);
    }

    #[test]
    fn a_press_held_on_a_series_tile_never_long_presses_and_taps_on_release() {
        let mut gesture = pressed(Some(series_tile()), 0);

        assert_eq!(gesture.long_press(at(500)), None);
        assert_eq!(gesture.long_press(at(5_000)), None);
        assert_eq!(gesture.release(), Some(Action::TapHomeTile(1, 2)));
    }

    #[test]
    fn a_press_held_on_no_tile_never_long_presses() {
        let mut gesture = pressed(None, 0);

        assert_eq!(gesture.long_press(at(5_000)), None);
    }

    #[test]
    fn a_long_press_without_a_press_gives_nothing() {
        assert_eq!(HomeGesture::default().long_press(at(5_000)), None);
    }

    #[test]
    fn a_press_after_a_long_press_can_tap_and_long_press() {
        let mut gesture = pressed(Some(film_tile()), 0);
        let _ = gesture.long_press(at(500));
        let _ = gesture.release();

        gesture.press(Some(film_tile()), 1.5, 2.5, at(1_000));
        assert_eq!(gesture.long_press(at(1_499)), None);
        assert_eq!(gesture.release(), Some(Action::TapHomeTile(3, 4)));

        gesture.press(Some(film_tile()), 1.5, 2.5, at(2_000));
        assert_eq!(
            gesture.long_press(at(2_500)),
            Some(Action::LongPressTile(3, 4))
        );
    }

    #[test]
    fn a_new_press_replaces_the_target_of_the_last() {
        let mut gesture = pressed(Some(series_tile()), 0);
        gesture.press(Some(film_tile()), 1.5, 2.5, at(100));

        assert_eq!(gesture.release(), Some(Action::TapHomeTile(3, 4)));
    }

    #[test]
    fn a_new_press_counts_its_long_press_from_itself() {
        let mut gesture = pressed(Some(film_tile()), 0);
        gesture.press(Some(film_tile()), 1.5, 2.5, at(400));

        assert_eq!(gesture.long_press(at(500)), None);
        assert_eq!(gesture.long_press(at(899)), None);
        assert_eq!(
            gesture.long_press(at(900)),
            Some(Action::LongPressTile(3, 4))
        );
    }

    #[test]
    fn a_new_press_over_a_long_press_taps_and_long_presses_again() {
        let mut gesture = pressed(Some(film_tile()), 0);
        let _ = gesture.long_press(at(500));
        gesture.press(Some(film_tile()), 1.5, 2.5, at(600));

        assert_eq!(
            gesture.long_press(at(1_100)),
            Some(Action::LongPressTile(3, 4))
        );

        gesture.press(Some(film_tile()), 1.5, 2.5, at(2_000));
        assert_eq!(gesture.release(), Some(Action::TapHomeTile(3, 4)));
    }
}
