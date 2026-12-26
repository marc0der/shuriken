//! Touch on the home screen: a tap or a long press on a tile, and the taps that a double tap's
//! second tap must not repeat (`specs/026-home-screen.md, FR-11`, `FR-15`).

use crate::app::browse::Zone;
use crate::app::{Action, App, Command, within_double_tap};

/// A tile of the home screen that a touch reached.
struct Touched {
    /// The row among `HomeView::rows`.
    row: usize,
    /// The tile's position among that row's items.
    position: usize,
    film: bool,
}

impl App {
    /// Acts on a tap or a long press on a home tile, and on the taps that a tap that opened or left
    /// a series page makes void. `None` for any other action.
    pub(in crate::app::browse) fn handle_home_touch(
        &mut self,
        action: Action,
    ) -> Option<Vec<Command>> {
        let is_tap = matches!(
            action,
            Action::TapHomeTile(..)
                | Action::TapCard(..)
                | Action::TapSeason(_)
                | Action::TapSeriesName
        );
        if is_tap && self.second_tap_of_page_tap() {
            return Some(Vec::new());
        }
        match action {
            Action::TapHomeTile(row, tile) => Some(self.tap_home_tile(row, tile)),
            Action::LongPressTile(row, tile) => Some(self.long_press_home_tile(row, tile)),
            Action::TapSeriesName if self.page_open() => {
                self.back_to_the_tile();
                self.browse.page_tap = Some(self.now);
                Some(Vec::new())
            }
            _ => None,
        }
    }

    /// Whether a tap now falls within the double-tap window of the tap that last opened or left a
    /// series page.
    fn second_tap_of_page_tap(&self) -> bool {
        self.browse
            .page_tap
            .is_some_and(|earlier| within_double_tap(earlier, self.now))
    }

    /// Focuses the tile and acts as A on it, taking note of a tap that opened a series page.
    fn tap_home_tile(&mut self, row: usize, tile: usize) -> Vec<Command> {
        let Some(tapped) = self.touched_tile(row, tile) else {
            return Vec::new();
        };
        self.browse.home.focused = tapped.row;
        self.change_series(tapped.position);
        let page = self.page_key();
        let commands = self.handle_browse(Action::Confirm);
        if self.page_key() != page {
            self.browse.page_tap = Some(self.now);
        }
        commands
    }

    /// Focuses a film tile and toggles whether its film is watched, scrolling neither the page nor
    /// the row, as the tile is under the finger. A series tile does nothing.
    fn long_press_home_tile(&mut self, row: usize, tile: usize) -> Vec<Command> {
        let Some(pressed) = self.touched_tile(row, tile).filter(|pressed| pressed.film) else {
            return Vec::new();
        };
        self.browse.home.focused = pressed.row;
        self.browse.select_series(pressed.position);
        self.toggle_watched()
    }

    /// The tile at place `tile` among the `tiles` of row `row` of `home()`, while the home screen
    /// shows its tiles.
    fn touched_tile(&self, row: usize, tile: usize) -> Option<Touched> {
        if self.browse.zone != Some(Zone::Series) {
            return None;
        }
        let view = self.home();
        let shown = view.rows.get(row)?;
        Some(Touched {
            row,
            position: shown.first + tile,
            film: shown.tiles.get(tile)?.film,
        })
    }
}
