//! Touch on the home screen: a press becomes a tap, a long press or a drag
//! (`specs/026-home-screen.md, FR-11`).

use std::time::Duration;

use super::{DRAG_THRESHOLD_PITCHES, LONG_PRESS, scrolled_items};
use crate::app::Action;

/// The row of the home screen under a press, and the tile in it, if any.
#[derive(Debug, Clone, Copy)]
pub struct Touched {
    /// The row among `HomeView::rows`.
    pub row: usize,
    /// The tile among that row's shown tiles, or `None` between two tiles or past the last one.
    pub tile: Option<usize>,
    pub film: bool,
}

impl Touched {
    /// The row and tile that a press names by the `row` and `tile` of `home-press` in
    /// `ui/home.slint`, or `None` for the -1 that it gives over no row.
    ///
    /// A `tile` of -1 names a press on a row but on none of its tiles.
    #[must_use]
    pub fn from_window(row: i32, tile: i32, film: bool) -> Option<Self> {
        Some(Self {
            row: usize::try_from(row).ok()?,
            tile: usize::try_from(tile).ok(),
            film,
        })
    }
}

/// Where a press on the home screen starts, and the length of a line pitch, which together let a
/// move up or down be compared with a move sideways.
#[derive(Debug, Clone, Copy)]
pub struct PressPoint {
    /// From the window's left edge, in tile pitches: a tile's width with the gap after it.
    pub x: f32,
    /// From the window's top edge, in line pitches: a tile's height with the gap below it.
    pub y: f32,
    /// A line pitch in tile pitches.
    pub line_pitch: f32,
}

/// Turns a press on the home screen into a tap, a long press on a film's tile, or a drag of a row
/// or of the page.
///
/// The window works out which row and tile are under the press.
#[derive(Debug, Default)]
pub(crate) struct HomeGesture {
    press: Option<Press>,
}

#[derive(Debug, Clone, Copy)]
struct Press {
    target: Option<Touched>,
    start: (f32, f32),
    /// A line pitch in tile pitches, which turns a distance up or down into tile pitches.
    line_pitch: f32,
    at: Duration,
    phase: Phase,
}

#[derive(Debug, Clone, Copy)]
enum Phase {
    Held,
    LongPressed,
    Dragging(Drag),
}

/// What a drag scrolls, and where the pointer was along it at the last scroll.
#[derive(Debug, Clone, Copy)]
enum Drag {
    /// A drag that started sideways on a row.
    Row { row: usize, scrolled_from: f32 },
    /// A drag that started up or down.
    Page { scrolled_from: f32 },
    /// A drag that started sideways on no row, so that it has none to scroll.
    Aimless,
}

impl Press {
    /// Returns the drag that moving the pointer to `x` and `y` starts, once it is past
    /// `DRAG_THRESHOLD_PITCHES` tile pitches from the press along either axis.
    ///
    /// Moving farther sideways than up or down, both measured in tile pitches, makes a drag of the
    /// row, and anything else a drag of the page (`specs/026-home-screen.md, FR-11`).
    fn drag_started_by(&self, x: f32, y: f32) -> Option<Drag> {
        let sideways = (x - self.start.0).abs();
        let up_or_down = (y - self.start.1).abs() * self.line_pitch;
        let past_threshold = sideways.max(up_or_down) > DRAG_THRESHOLD_PITCHES;
        if !past_threshold {
            return None;
        }
        Some(if sideways > up_or_down {
            self.target.map_or(Drag::Aimless, |target| Drag::Row {
                row: target.row,
                scrolled_from: self.start.0,
            })
        } else {
            Drag::Page {
                scrolled_from: self.start.1,
            }
        })
    }
}

impl Drag {
    fn moved(&mut self, x: f32, y: f32) -> Option<Action> {
        match self {
            Self::Row { row, scrolled_from } => {
                scrolled_items(scrolled_from, x).map(|by| Action::ScrollRow(*row, by))
            }
            Self::Page { scrolled_from } => {
                scrolled_items(scrolled_from, y).map(Action::ScrollPage)
            }
            Self::Aimless => None,
        }
    }

    fn ended(self) -> Option<Action> {
        match self {
            Self::Row { row, .. } => Some(Action::RowDragEnded(row)),
            Self::Page { .. } => Some(Action::PageDragEnded),
            Self::Aimless => None,
        }
    }
}

impl HomeGesture {
    /// Starts a press at `point` and at `at`, a time since a fixed start, on `target`, or on no row.
    pub(super) fn press(&mut self, target: Option<Touched>, point: PressPoint, at: Duration) {
        self.press = Some(Press {
            target,
            start: (point.x, point.y),
            line_pitch: point.line_pitch,
            at,
            phase: Phase::Held,
        });
    }

    /// Returns the long press of the film under a press once it has been held `LONG_PRESS` at
    /// `now`.
    ///
    /// It gives nothing after that, and nothing for a press on a series tile or on no tile, or for
    /// one that started a drag.
    #[must_use]
    pub(super) fn long_press(&mut self, now: Duration) -> Option<Action> {
        let press = self.press.as_mut()?;
        let target = press.target.filter(|target| target.film)?;
        let tile = target.tile?;
        if !matches!(press.phase, Phase::Held) || now.saturating_sub(press.at) < LONG_PRESS {
            return None;
        }
        press.phase = Phase::LongPressed;
        Some(Action::LongPressTile(target.row, tile))
    }

    /// Returns the scroll that moving the pointer to `x` and `y` makes, if any.
    ///
    /// The position is that of `PressPoint`, `x` in tile pitches and `y` in line pitches. A drag
    /// scrolls by each whole pitch the pointer moved back since its last scroll, positive towards
    /// later tiles or lines. A press that long pressed, and a sideways drag that started on no row,
    /// scroll nothing.
    #[must_use]
    pub(super) fn moved(&mut self, x: f32, y: f32) -> Option<Action> {
        let press = self.press.as_mut()?;
        if matches!(press.phase, Phase::Held) {
            press.phase = Phase::Dragging(press.drag_started_by(x, y)?);
        }
        match &mut press.phase {
            Phase::Dragging(drag) => drag.moved(x, y),
            Phase::Held | Phase::LongPressed => None,
        }
    }

    /// Returns the end of the drag that releasing a press ends, or else the tap on its tile.
    ///
    /// A press that long pressed, and a press on no tile, tap nothing.
    #[must_use]
    pub(super) fn release(&mut self) -> Option<Action> {
        let press = self.press.take()?;
        match press.phase {
            Phase::LongPressed => None,
            Phase::Dragging(drag) => drag.ended(),
            Phase::Held => {
                let target = press.target?;
                Some(Action::TapHomeTile(target.row, target.tile?))
            }
        }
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
            tile: Some(2),
            film: false,
        }
    }

    fn film_tile() -> Touched {
        Touched {
            row: 3,
            tile: Some(4),
            film: true,
        }
    }

    fn gap_in_row_1() -> Touched {
        Touched {
            row: 1,
            tile: None,
            film: false,
        }
    }

    /// A press point at `x` and `y` among square pitches, where a line pitch is one tile pitch.
    fn point(x: f32, y: f32) -> PressPoint {
        PressPoint {
            x,
            y,
            line_pitch: 1.0,
        }
    }

    fn pressed(target: Option<Touched>, pressed_at: u64) -> HomeGesture {
        pressed_on(target, 1.5, 2.5, pressed_at)
    }

    fn pressed_on(target: Option<Touched>, x: f32, y: f32, pressed_at: u64) -> HomeGesture {
        let mut gesture = HomeGesture::default();
        gesture.press(target, point(x, y), at(pressed_at));
        gesture
    }

    /// A drag along one axis, started at 5 along it and 8 across it on the series tile of row 1.
    struct Axis {
        press: (f32, f32),
        /// Where the pointer is when it has moved to `position` along the axis.
        pointer: fn(f32) -> (f32, f32),
        scroll: fn(i32) -> Action,
        drag_ended: Action,
    }

    const SIDEWAYS: Axis = Axis {
        press: (5.0, 8.0),
        pointer: |position| (position, 8.0),
        scroll: |by| Action::ScrollRow(1, by),
        drag_ended: Action::RowDragEnded(1),
    };

    const UP_AND_DOWN: Axis = Axis {
        press: (8.0, 5.0),
        pointer: |position| (8.0, position),
        scroll: Action::ScrollPage,
        drag_ended: Action::PageDragEnded,
    };

    impl Axis {
        fn press(&self) -> HomeGesture {
            pressed_on(Some(series_tile()), self.press.0, self.press.1, 0)
        }

        fn moved(&self, gesture: &mut HomeGesture, position: f32) -> Option<Action> {
            let (x, y) = (self.pointer)(position);
            gesture.moved(x, y)
        }
    }

    #[test]
    fn the_window_names_a_tile_by_its_row_tile_and_film() {
        let series = Touched::from_window(2, 5, false).unwrap();
        assert_eq!((series.row, series.tile, series.film), (2, Some(5), false));

        let film = Touched::from_window(0, 0, true).unwrap();
        assert_eq!((film.row, film.tile, film.film), (0, Some(0), true));
    }

    #[test]
    fn the_window_names_a_row_without_a_tile_with_a_tile_of_minus_1() {
        let between_tiles = Touched::from_window(2, -1, false).unwrap();

        assert_eq!((between_tiles.row, between_tiles.tile), (2, None));
    }

    #[test]
    fn the_window_names_no_row_with_a_negative_row() {
        assert!(Touched::from_window(-1, -1, false).is_none());
        assert!(Touched::from_window(-1, 3, true).is_none());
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
    fn releasing_a_press_on_no_row_taps_nothing() {
        let mut gesture = pressed(None, 0);

        assert_eq!(gesture.release(), None);
    }

    #[test]
    fn releasing_a_press_between_tiles_taps_nothing() {
        let mut gesture = pressed(Some(gap_in_row_1()), 0);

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
    fn a_press_held_on_no_row_never_long_presses() {
        let mut gesture = pressed(None, 0);

        assert_eq!(gesture.long_press(at(5_000)), None);
    }

    #[test]
    fn a_press_held_between_tiles_never_long_presses_whatever_the_window_calls_it() {
        for film in [false, true] {
            let between_tiles = Touched::from_window(3, -1, film);
            let mut gesture = pressed(between_tiles, 0);

            assert_eq!(gesture.long_press(at(500)), None);
            assert_eq!(gesture.long_press(at(5_000)), None);
        }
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

        gesture.press(Some(film_tile()), point(1.5, 2.5), at(1_000));
        assert_eq!(gesture.long_press(at(1_499)), None);
        assert_eq!(gesture.release(), Some(Action::TapHomeTile(3, 4)));

        gesture.press(Some(film_tile()), point(1.5, 2.5), at(2_000));
        assert_eq!(
            gesture.long_press(at(2_500)),
            Some(Action::LongPressTile(3, 4))
        );
    }

    #[test]
    fn a_new_press_replaces_the_target_of_the_last() {
        let mut gesture = pressed(Some(series_tile()), 0);
        gesture.press(Some(film_tile()), point(1.5, 2.5), at(100));

        assert_eq!(gesture.release(), Some(Action::TapHomeTile(3, 4)));
    }

    #[test]
    fn a_new_press_counts_its_long_press_from_itself() {
        let mut gesture = pressed(Some(film_tile()), 0);
        gesture.press(Some(film_tile()), point(1.5, 2.5), at(400));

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
        gesture.press(Some(film_tile()), point(1.5, 2.5), at(600));

        assert_eq!(
            gesture.long_press(at(1_100)),
            Some(Action::LongPressTile(3, 4))
        );

        gesture.press(Some(film_tile()), point(1.5, 2.5), at(2_000));
        assert_eq!(gesture.release(), Some(Action::TapHomeTile(3, 4)));
    }

    #[test]
    fn a_drag_that_starts_sideways_scrolls_the_row_it_started_on() {
        let mut gesture = pressed_on(Some(film_tile()), 5.0, 8.0, 0);

        assert_eq!(gesture.moved(3.9, 8.0), Some(Action::ScrollRow(3, 1)));
        assert_eq!(gesture.release(), Some(Action::RowDragEnded(3)));
    }

    #[test]
    fn a_drag_that_starts_up_or_down_scrolls_the_page_whatever_tile_it_started_on() {
        for target in [Some(series_tile()), Some(film_tile()), None] {
            let mut gesture = pressed_on(target, 8.0, 5.0, 0);

            assert_eq!(gesture.moved(8.0, 3.9), Some(Action::ScrollPage(1)));
            assert_eq!(gesture.release(), Some(Action::PageDragEnded));
        }
    }

    #[test]
    fn a_drag_that_starts_equally_far_both_ways_scrolls_the_page() {
        let mut gesture = pressed_on(Some(series_tile()), 5.0, 5.0, 0);

        assert_eq!(gesture.moved(4.5, 4.5), None);
        assert_eq!(gesture.moved(3.0, 4.5), None);
        assert_eq!(gesture.moved(3.0, 3.9), Some(Action::ScrollPage(1)));
    }

    #[test]
    fn a_drag_keeps_the_direction_it_started_in() {
        let mut sideways = pressed_on(Some(series_tile()), 5.0, 5.0, 0);
        assert_eq!(sideways.moved(4.5, 5.0), None);
        assert_eq!(sideways.moved(4.5, 2.0), None);
        assert_eq!(sideways.moved(3.9, 2.0), Some(Action::ScrollRow(1, 1)));

        let mut up_or_down = pressed_on(Some(series_tile()), 5.0, 5.0, 0);
        assert_eq!(up_or_down.moved(5.0, 4.5), None);
        assert_eq!(up_or_down.moved(2.0, 4.5), None);
        assert_eq!(up_or_down.moved(2.0, 3.9), Some(Action::ScrollPage(1)));
    }

    fn pressed_with_line_pitch(line_pitch: f32) -> HomeGesture {
        let mut gesture = HomeGesture::default();
        let point = PressPoint {
            x: 5.0,
            y: 5.0,
            line_pitch,
        };
        gesture.press(Some(series_tile()), point, at(0));
        gesture
    }

    #[test]
    fn a_move_down_counts_in_tile_pitches_against_one_sideways() {
        let mut down = pressed_with_line_pitch(1.5);
        assert_eq!(down.moved(5.4, 5.3), None);
        assert_eq!(down.release(), Some(Action::PageDragEnded));

        let mut sideways = pressed_with_line_pitch(1.5);
        assert_eq!(sideways.moved(5.4, 5.25), None);
        assert_eq!(sideways.release(), Some(Action::RowDragEnded(1)));
    }

    #[test]
    fn a_move_up_or_down_past_a_quarter_tile_pitch_starts_a_drag_of_the_page() {
        let mut past = pressed_with_line_pitch(1.5);
        assert_eq!(past.moved(5.0, 4.8), None);
        assert_eq!(past.release(), Some(Action::PageDragEnded));

        let mut within = pressed_with_line_pitch(1.5);
        assert_eq!(within.moved(5.0, 4.84), None);
        assert_eq!(within.release(), Some(Action::TapHomeTile(1, 2)));
    }

    #[test]
    fn a_drag_of_the_page_scrolls_by_whole_line_pitches_whatever_their_length() {
        let mut gesture = pressed_with_line_pitch(1.5);

        assert_eq!(gesture.moved(5.0, 4.1), None);
        assert_eq!(gesture.moved(5.0, 3.9), Some(Action::ScrollPage(1)));
        assert_eq!(gesture.release(), Some(Action::PageDragEnded));
    }

    #[test]
    fn the_direction_is_measured_from_the_press_and_not_from_the_last_move() {
        let mut gesture = pressed_on(Some(series_tile()), 5.0, 5.0, 0);

        assert_eq!(gesture.moved(4.75, 5.0), None);
        assert_eq!(gesture.moved(4.7, 4.75), None);
        assert_eq!(gesture.release(), Some(Action::RowDragEnded(1)));
    }

    #[test]
    fn a_sideways_drag_on_no_row_scrolls_nothing_and_ends_with_nothing() {
        let mut gesture = pressed_on(None, 5.0, 5.0, 0);

        assert_eq!(gesture.moved(3.9, 5.0), None);
        assert_eq!(gesture.moved(2.0, 1.0), None);
        assert_eq!(gesture.release(), None);
    }

    #[test]
    fn a_sideways_drag_from_between_tiles_scrolls_its_row_and_taps_nothing() {
        let mut gesture = pressed_on(Some(gap_in_row_1()), 5.0, 8.0, 0);

        assert_eq!(gesture.moved(3.9, 8.0), Some(Action::ScrollRow(1, 1)));
        assert_eq!(gesture.moved(1.0, 8.0), Some(Action::ScrollRow(1, 3)));
        assert_eq!(gesture.release(), Some(Action::RowDragEnded(1)));
    }

    #[test]
    fn a_drag_up_or_down_from_between_tiles_scrolls_the_page() {
        let mut gesture = pressed_on(Some(gap_in_row_1()), 8.0, 5.0, 0);

        assert_eq!(gesture.moved(8.0, 3.9), Some(Action::ScrollPage(1)));
        assert_eq!(gesture.release(), Some(Action::PageDragEnded));
    }

    #[test]
    fn a_move_within_a_quarter_pitch_along_both_axes_keeps_the_tap() {
        let mut gesture = pressed(Some(series_tile()), 0);

        assert_eq!(gesture.moved(1.75, 2.75), None);
        assert_eq!(gesture.moved(1.25, 2.25), None);
        assert_eq!(gesture.release(), Some(Action::TapHomeTile(1, 2)));
    }

    #[test]
    fn a_move_past_a_quarter_pitch_sideways_starts_a_drag_of_the_row() {
        let mut gesture = pressed(Some(series_tile()), 0);

        assert_eq!(gesture.moved(1.8, 2.5), None);
        assert_eq!(gesture.release(), Some(Action::RowDragEnded(1)));
    }

    #[test]
    fn a_move_past_a_quarter_pitch_up_or_down_starts_a_drag_of_the_page() {
        let mut gesture = pressed(Some(series_tile()), 0);

        assert_eq!(gesture.moved(1.5, 2.8), None);
        assert_eq!(gesture.release(), Some(Action::PageDragEnded));
    }

    #[test]
    fn a_drag_back_scrolls_forward_by_whole_pitches() {
        for axis in [SIDEWAYS, UP_AND_DOWN] {
            let mut gesture = axis.press();

            assert_eq!(axis.moved(&mut gesture, 4.5), None);
            assert_eq!(axis.moved(&mut gesture, 3.9), Some((axis.scroll)(1)));
            assert_eq!(axis.moved(&mut gesture, 3.5), None);
            assert_eq!(axis.moved(&mut gesture, 1.0), Some((axis.scroll)(3)));
        }
    }

    #[test]
    fn a_drag_forward_scrolls_back_by_whole_pitches() {
        for axis in [SIDEWAYS, UP_AND_DOWN] {
            let mut gesture = axis.press();

            assert_eq!(axis.moved(&mut gesture, 6.5), Some((axis.scroll)(-1)));
            assert_eq!(axis.moved(&mut gesture, 8.0), Some((axis.scroll)(-2)));
        }
    }

    #[test]
    fn a_drag_back_past_its_last_scroll_scrolls_the_other_way() {
        for axis in [SIDEWAYS, UP_AND_DOWN] {
            let mut gesture = axis.press();

            assert_eq!(axis.moved(&mut gesture, 3.0), Some((axis.scroll)(2)));
            assert_eq!(axis.moved(&mut gesture, 4.0), Some((axis.scroll)(-1)));
        }
    }

    #[test]
    fn releasing_a_drag_that_came_back_to_where_it_started_still_ends_the_drag() {
        for axis in [SIDEWAYS, UP_AND_DOWN] {
            let mut gesture = axis.press();
            let _ = axis.moved(&mut gesture, 4.0);
            let _ = axis.moved(&mut gesture, 5.0);

            assert_eq!(gesture.release(), Some(axis.drag_ended));
        }
    }

    #[test]
    fn release_forgets_a_drag() {
        for axis in [SIDEWAYS, UP_AND_DOWN] {
            let mut gesture = axis.press();
            let _ = axis.moved(&mut gesture, 4.0);
            let _ = gesture.release();

            assert_eq!(gesture.release(), None);
            assert_eq!(axis.moved(&mut gesture, 1.0), None);
        }
    }

    #[test]
    fn a_press_after_a_drag_taps_again() {
        for axis in [SIDEWAYS, UP_AND_DOWN] {
            let mut gesture = axis.press();
            let _ = axis.moved(&mut gesture, 4.0);
            let _ = gesture.release();

            gesture.press(Some(film_tile()), point(5.0, 5.0), at(100));
            assert_eq!(gesture.release(), Some(Action::TapHomeTile(3, 4)));
        }
    }

    #[test]
    fn a_new_press_over_a_drag_taps_and_drags_afresh() {
        let mut gesture = pressed_on(Some(series_tile()), 5.0, 5.0, 0);
        let _ = gesture.moved(5.0, 4.0);
        gesture.press(Some(film_tile()), point(5.0, 5.0), at(100));

        assert_eq!(gesture.moved(5.0, 4.8), None);
        assert_eq!(gesture.release(), Some(Action::TapHomeTile(3, 4)));

        gesture.press(Some(film_tile()), point(5.0, 5.0), at(200));
        assert_eq!(gesture.moved(3.9, 5.0), Some(Action::ScrollRow(3, 1)));
    }

    #[test]
    fn a_move_without_a_press_scrolls_nothing() {
        assert_eq!(HomeGesture::default().moved(1.0, 1.0), None);
    }

    #[test]
    fn a_film_that_started_a_drag_never_long_presses() {
        let drags = [
            ((4.5, 5.0), Action::RowDragEnded(3)),
            ((5.0, 4.5), Action::PageDragEnded),
        ];
        for ((x, y), drag_ended) in drags {
            let mut gesture = pressed_on(Some(film_tile()), 5.0, 5.0, 0);
            let _ = gesture.moved(x, y);

            assert_eq!(gesture.long_press(at(500)), None);
            assert_eq!(gesture.long_press(at(5_000)), None);
            assert_eq!(gesture.release(), Some(drag_ended));
        }
    }

    #[test]
    fn a_film_moved_within_a_quarter_pitch_still_long_presses() {
        let mut gesture = pressed(Some(film_tile()), 0);
        assert_eq!(gesture.moved(1.75, 2.75), None);

        assert_eq!(
            gesture.long_press(at(500)),
            Some(Action::LongPressTile(3, 4))
        );
    }

    #[test]
    fn a_long_pressed_film_scrolls_nothing_when_the_pointer_moves() {
        let mut gesture = pressed_on(Some(film_tile()), 5.0, 5.0, 0);
        let _ = gesture.long_press(at(500));

        assert_eq!(gesture.moved(3.0, 5.0), None);
        assert_eq!(gesture.moved(3.0, 1.0), None);
        assert_eq!(gesture.release(), None);
    }
}
