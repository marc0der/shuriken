//! The home screen's focus: its rows of tiles, the tile each row returns to, and how each row
//! scrolled.

use super::{Zone, scrolled_by, scrolled_to};
use crate::app::{Action, App};

#[cfg(test)]
mod tests;

/// Which row of the home screen a `Row` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowId {
    Continue,
    /// The row of the shelf at this index of `Shows::shelves`.
    Shelf(usize),
}

/// One row of tiles: the series it holds, the tile its focus returns to and the tile it shows
/// first.
#[derive(Debug)]
pub struct Row {
    pub id: RowId,
    /// Indexes into `Shows::series`, in the order the tiles lie.
    pub items: Vec<usize>,
    /// The position in `items` of the tile last focused in the row.
    pub current: usize,
    /// The position in `items` of the tile shown first.
    pub first: usize,
}

/// The rows of the home screen and the one that has the focus.
#[derive(Debug, Default)]
pub struct Home {
    rows: Vec<Row>,
    focused: usize,
}

impl Home {
    /// One row of the `count` series in order, with the focus on its first tile.
    pub(super) fn of_series(count: usize) -> Self {
        let row = Row {
            id: RowId::Shelf(0),
            items: (0..count).collect(),
            current: 0,
            first: 0,
        };
        Self {
            rows: vec![row],
            focused: 0,
        }
    }

    /// The index into `Shows::series` of the focused row's current tile, if it has one.
    pub(super) fn series(&self) -> Option<usize> {
        let row = self.focused_row()?;
        row.items.get(row.current).copied()
    }

    /// The position of the tile that the focused row shows first.
    pub(super) fn first_tile(&self) -> usize {
        self.focused_row().map_or(0, |row| row.first)
    }

    /// Makes tile `tile` the current tile of the focused row.
    pub(super) fn focus_tile(&mut self, tile: usize) {
        if let Some(row) = self.focused_row_mut() {
            row.current = tile;
        }
    }

    fn focused_row(&self) -> Option<&Row> {
        self.rows.get(self.focused)
    }

    fn focused_row_mut(&mut self) -> Option<&mut Row> {
        self.rows.get_mut(self.focused)
    }
}

impl App {
    /// Selects the series on tile `tile` of the focused row, with no season selected
    /// (`specs/026-home-screen.md, FR-17`).
    fn change_series(&mut self, tile: usize) {
        self.browse.select_series(tile);
    }

    /// Selects the series with the most recently played episode and scrolls the series row to its
    /// tile (`specs/007-watch-progress.md`, FR-11). The one row holds every series in order, so a
    /// series' tile is its index.
    pub(in crate::app) fn select_most_recently_played_series(&mut self) {
        if let Some(series) = self.most_recently_played_series() {
            self.change_series(series);
            self.scroll_series_row_to_selection();
        }
    }

    /// Moves the current tile one tile or one page, stopping on the first and last tiles.
    pub(super) fn move_in_series_row(&mut self, action: Action) {
        let Some(row) = self.browse.home.focused_row() else {
            return;
        };
        let Some(last) = row.items.len().checked_sub(1) else {
            return;
        };
        let current = row.current;
        let page = self.layout.tiles;
        let target = match action {
            Action::Left => current.saturating_sub(1),
            Action::Right => (current + 1).min(last),
            Action::PageUp => current.saturating_sub(page),
            Action::PageDown => (current + page).min(last),
            _ => current,
        };
        self.change_series(target);
    }

    /// Selects and focuses the series on tile `offset` of the focused row, if it exists.
    pub(super) fn tap_tile(&mut self, offset: usize) {
        let Some(row) = self.browse.home.focused_row() else {
            return;
        };
        let Some(tile) = row
            .first
            .checked_add(offset)
            .filter(|&tile| tile < row.items.len())
        else {
            return;
        };
        self.change_series(tile);
        self.browse.zone = Some(Zone::Series);
    }

    pub(super) fn scroll_tiles(&mut self, by: i32) {
        let visible = self.layout.tiles;
        if let Some(row) = self.browse.home.focused_row_mut() {
            row.first = scrolled_by(row.first, by, visible, row.items.len());
        }
    }

    /// Selects the left of the two middle visible tiles when the focused tile is off screen.
    pub(super) fn end_tiles_drag(&mut self) {
        if self.browse.zone != Some(Zone::Series) {
            return;
        }
        let tiles = self.layout.tiles;
        let Some(row) = self.browse.home.focused_row() else {
            return;
        };
        let first = row.first;
        if (first..first.saturating_add(tiles)).contains(&row.current) {
            return;
        }
        let Some(last) = row.items.len().checked_sub(1) else {
            return;
        };
        self.change_series((first + (tiles - 1) / 2).min(last));
    }

    pub(super) fn scroll_series_row_to_selection(&mut self) {
        let visible = self.layout.tiles;
        if let Some(row) = self.browse.home.focused_row_mut() {
            row.first = scrolled_to(row.first, row.current, visible, row.items.len());
        }
    }
}
