//! Touch on the home screen: a tap or a long press on a tile, a sideways drag of a row, a vertical
//! drag of the page, and the taps that a double tap's second tap must not repeat
//! (`specs/026-home-screen.md, FR-11`, `FR-15`).

use super::Row;
use super::geometry::{TileLine, line_to_focus, stop_after, stops};
use crate::app::browse::grid::card_in_row;
use crate::app::browse::{Zone, scrolled_by};
use crate::app::{Action, App, Command, within_double_tap};

/// A tile of the home screen that a touch reached.
struct Touched {
    /// The row among `HomeView::rows`.
    row: usize,
    /// The tile's position among that row's items.
    position: usize,
    film: bool,
}

impl Row {
    /// Whether the current tile is among the `columns` tiles that the row shows.
    fn shows_current(&self, columns: usize) -> bool {
        let first = self.first_shown(columns);
        (first..first.saturating_add(columns)).contains(&self.current)
    }

    /// The left one of the middle tiles that the row shows with `columns` tiles across, or its
    /// last tile when it holds fewer. `None` for an empty row.
    fn middle_shown(&self, columns: usize) -> Option<usize> {
        let last = self.items.len().checked_sub(1)?;
        Some((self.first_shown(columns) + (columns - 1) / 2).min(last))
    }
}

impl App {
    /// Acts on a tap or a long press on a home tile, on a drag of a row or of the page, and on the
    /// taps that a tap that opened or left a series page makes void. `None` for any other action.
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
            Action::ScrollRow(row, by) => {
                self.scroll_row(row, by);
                Some(Vec::new())
            }
            Action::RowDragEnded(row) => {
                self.end_row_drag(row);
                Some(Vec::new())
            }
            Action::ScrollPage(by) => {
                self.scroll_page(by);
                Some(Vec::new())
            }
            Action::PageDragEnded => {
                self.end_page_drag();
                Some(Vec::new())
            }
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

    /// Scrolls row `row` by `by` whole tiles, stopping on its first tile and on a full last page,
    /// and moves neither the focus nor the page. A row that wraps does not scroll sideways.
    fn scroll_row(&mut self, row: usize, by: i32) {
        if !self.home_shows_tiles() {
            return;
        }
        let visible = self.layout.tiles;
        if let Some(row) = self.browse.home.rows.get_mut(row).filter(|row| !row.wraps) {
            row.first = scrolled_by(row.first, by, visible, row.items.len());
        }
    }

    /// Focuses the left one of the middle tiles that row `row` shows when a drag of it scrolled the
    /// focused tile out of them, and leaves the page where it is.
    fn end_row_drag(&mut self, row: usize) {
        let home = &self.browse.home;
        if !self.home_shows_tiles() || row != home.focused {
            return;
        }
        let columns = self.layout.tiles;
        let Some(focused) = home
            .focused_row()
            .filter(|focused| !focused.shows_current(columns))
        else {
            return;
        };
        if let Some(tile) = focused.middle_shown(columns) {
            self.browse.select_series(tile);
        }
    }

    /// Scrolls the page `by` lines, from the place of one line to the place of the next
    /// (`geometry::stops`), and moves neither the focus nor any row. A control that next moves the
    /// focus scrolls the page back to the focused line.
    fn scroll_page(&mut self, by: i32) {
        if !self.home_shows_tiles() {
            return;
        }
        let home = &mut self.browse.home;
        let places = stops(&home.rows, home.metrics, self.layout.tiles);
        if let Some(scroll) = stop_after(&places, home.scroll, by) {
            home.scroll = scroll;
        }
    }

    /// Focuses a tile of a line that shows when a drag of the page left the focused line cut by the
    /// rows area, and leaves the page where it is.
    fn end_page_drag(&mut self) {
        if !self.home_shows_tiles() {
            return;
        }
        let home = &self.browse.home;
        let moved_to = line_to_focus(
            &home.rows,
            home.focused,
            home.scroll,
            home.metrics,
            self.layout.tiles,
        );
        let Some(line) = moved_to else {
            return;
        };
        let Some(tile) = self.tile_to_focus_on(line) else {
            return;
        };
        self.browse.home.focused = line.row;
        self.browse.select_series(tile);
    }

    /// The tile of `at` that a drag of the page focuses: in the row that wraps, the tile in the
    /// column of the focused tile, or the line's last tile when it is shorter; in any other row,
    /// its current tile while it shows, else the left one of the middle tiles it shows.
    fn tile_to_focus_on(&self, at: TileLine) -> Option<usize> {
        let columns = self.layout.tiles;
        let home = &self.browse.home;
        let row = home.rows.get(at.row)?;
        if row.wraps {
            let focused = home.focused_row()?;
            let shown_column = focused.current.saturating_sub(focused.first_shown(columns));
            let last = row.items.len().checked_sub(1)?;
            Some(card_in_row(
                at.line,
                shown_column.min(columns - 1),
                columns,
                last,
            ))
        } else if row.shows_current(columns) {
            Some(row.current)
        } else {
            row.middle_shown(columns)
        }
    }

    /// Whether the home screen shows its tiles: neither a series page nor an empty library does.
    fn home_shows_tiles(&self) -> bool {
        self.browse.zone == Some(Zone::Series)
    }

    /// The tile at place `tile` among the `tiles` of row `row` of `home()`, while the home screen
    /// shows its tiles.
    fn touched_tile(&self, row: usize, tile: usize) -> Option<Touched> {
        if !self.home_shows_tiles() {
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
