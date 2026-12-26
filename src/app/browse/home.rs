//! The home screen's focus: its rows of tiles, the tile each row returns to, how each row
//! scrolled and how far the page scrolls.

use super::grid::card_in_row;
use super::{Zone, scrolled_by, scrolled_to};
use crate::app::{Action, App, Command};
use crate::shows::{EpisodeAt, Shelf};

mod geometry;
mod touch;
mod view;

pub use geometry::Metrics;
use geometry::{lines_per_page, page_scroll};
pub use view::{HomeView, RowView};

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
    /// The position in `items` of the tile shown first, as long as the row does not wrap.
    pub first: usize,
    /// Whether the tiles fill lines of the width of the screen, as the shelf grid does, instead of
    /// one line that scrolls sideways.
    pub wraps: bool,
}

impl Row {
    /// The index into `Shows::series` of the current tile's series, if the row has that tile.
    fn current_item(&self) -> Option<usize> {
        self.items.get(self.current).copied()
    }

    /// The position in `items` of the first tile that shows, with `line` tiles across: `first`,
    /// or the first tile of the focused line in a row that wraps.
    pub(super) fn first_shown(&self, line: usize) -> usize {
        if self.wraps {
            self.current - self.current % line
        } else {
            self.first
        }
    }

    /// How many lines the row's tiles fill with `columns` tiles across, at least one: a row that
    /// does not wrap is one line, and so is the message of an empty row.
    fn line_count(&self, columns: usize) -> usize {
        if self.wraps {
            self.items.len().div_ceil(columns).max(1)
        } else {
            1
        }
    }

    /// The line of the current tile with `columns` tiles across; the first in a row that does not
    /// wrap.
    fn focused_line(&self, columns: usize) -> usize {
        if self.wraps {
            self.current / columns
        } else {
            0
        }
    }

    /// Scrolls the row, with `columns` tiles across, only as far as shows the current tile in
    /// full with the last page full.
    fn show_current(&mut self, columns: usize) {
        self.first = scrolled_to(self.first, self.current, columns, self.items.len());
    }
}

/// The rows of the home screen, the one that has the focus, the lengths that place them and how
/// far the page scrolls.
#[derive(Debug, Default)]
pub struct Home {
    rows: Vec<Row>,
    focused: usize,
    metrics: Metrics,
    /// How far the page scrolls up, to put the focused line at the top of the rows area.
    scroll: f32,
    /// Whether the rows were shown since the scan that built them: the first showing focuses the
    /// first tile, a later one keeps the focus.
    started: bool,
    /// How many times the home screen came to show, which tells one showing from the next.
    shown: u32,
}

impl Home {
    /// One row for each of `shelves`, in order, with the focus on the first tile of the first row
    /// that has tiles (`specs/026-home-screen.md, FR-6`). The row of a library's only shelf wraps
    /// (`specs/026-home-screen.md, FR-4`).
    pub(super) fn of_shelves(shelves: &[Shelf]) -> Self {
        let rows: Vec<Row> = shelves
            .iter()
            .enumerate()
            .map(|(index, shelf)| Row {
                id: RowId::Shelf(index),
                items: shelf.items.clone().collect(),
                current: 0,
                first: 0,
                wraps: shelves.len() == 1,
            })
            .collect();
        let focused = first_with_tiles(rows.iter().enumerate()).unwrap_or(0);
        Self {
            rows,
            focused,
            metrics: Metrics::default(),
            scroll: 0.0,
            started: false,
            shown: 0,
        }
    }

    /// The rows of a new scan's `shelves`, placed by the lengths already taken, which a scan does
    /// not measure again, with `columns` tiles across.
    pub(super) fn rebuilt(&self, shelves: &[Shelf], columns: usize) -> Self {
        let mut home = Self {
            metrics: self.metrics,
            shown: self.shown,
            ..Self::of_shelves(shelves)
        };
        home.scroll_to_focus(columns);
        home
    }

    /// Puts the Continue watching row of `items` before the shelf rows, or no such row without
    /// `items`, and scrolls the page to the focused line, with `columns` tiles across.
    ///
    /// The first showing after a scan focuses the first row that has tiles, on its first tile. A
    /// later one keeps the focused tile and every shelf row as it was, and the Continue watching
    /// row's current tile on the same item, or on its first tile once that item left the row
    /// (`specs/026-home-screen.md, FR-23`). When the focused tile's item left Continue watching,
    /// its tile in its shelf row takes the focus and becomes that row's current tile
    /// (`specs/026-home-screen.md, FR-21`). A focused row that left otherwise focuses the first row
    /// that has tiles.
    ///
    /// The Continue watching row keeps the tile it showed first, and it and the focused row then
    /// scroll as far as shows their current tile (`specs/026-home-screen.md, FR-21`).
    fn show_continue(&mut self, items: Vec<usize>, columns: usize) {
        let before = self
            .focused_row()
            .filter(|_| self.started)
            .map(|row| (row.id, row.current_item()));
        let left_continue = before
            .filter(|(id, _)| *id == RowId::Continue)
            .and_then(|(_, item)| item)
            .filter(|item| !items.contains(item));
        let old_continue = self.rows.iter().find(|row| row.id == RowId::Continue);
        let continue_item = old_continue.and_then(Row::current_item);
        let continue_first = old_continue.map_or(0, |row| row.first);
        self.rows.retain(|row| row.id != RowId::Continue);
        if !items.is_empty() {
            let current = continue_item
                .and_then(|item| items.iter().position(|&candidate| candidate == item))
                .unwrap_or(0);
            let row = Row {
                id: RowId::Continue,
                items,
                current,
                first: continue_first,
                wraps: false,
            };
            self.rows.insert(0, row);
        }
        self.focused = left_continue
            .and_then(|item| self.focus_shelf_tile_of(item))
            .or_else(|| {
                let (id, _) = before?;
                self.rows.iter().position(|row| row.id == id)
            })
            .or_else(|| first_with_tiles(self.rows.iter().enumerate()))
            .unwrap_or(0);
        self.started = true;
        self.shown = self.shown.wrapping_add(1);
        let focused = self.focused;
        for (index, row) in self.rows.iter_mut().enumerate() {
            if row.id == RowId::Continue || index == focused {
                row.show_current(columns);
            }
        }
        self.scroll_to_focus(columns);
    }

    /// Makes the tile of `item`, an index into `Shows::series`, the current tile of the shelf row
    /// that holds it, and gives that row's index.
    fn focus_shelf_tile_of(&mut self, item: usize) -> Option<usize> {
        let (index, tile) = self.rows.iter().enumerate().find_map(|(index, row)| {
            let tile = row.items.iter().position(|&candidate| candidate == item)?;
            Some((index, tile))
        })?;
        self.rows.get_mut(index)?.current = tile;
        Some(index)
    }

    /// The index into `Shows::series` of the focused row's current tile, if it has one.
    pub(super) fn series(&self) -> Option<usize> {
        self.focused_row()?.current_item()
    }

    /// The position of the tile that the focused row shows first, with `line` tiles across.
    #[cfg(test)]
    pub(super) fn first_tile(&self, line: usize) -> usize {
        self.focused_row().map_or(0, |row| row.first_shown(line))
    }

    /// Makes tile `tile` the current tile of the focused row.
    pub(super) fn focus_tile(&mut self, tile: usize) {
        if let Some(row) = self.focused_row_mut() {
            row.current = tile;
        }
    }

    /// Focuses row `row` and scrolls the page to its focused line, with `columns` tiles across.
    fn focus_row(&mut self, row: usize, columns: usize) {
        self.focused = row;
        self.scroll_to_focus(columns);
    }

    /// Scrolls the page to the focused line of the focused row, with `columns` tiles across.
    pub(super) fn scroll_to_focus(&mut self, columns: usize) {
        self.scroll = page_scroll(&self.rows, self.focused, self.metrics, columns);
    }

    /// The nearest row above the focused row that has tiles.
    fn row_above(&self) -> Option<usize> {
        first_with_tiles(self.rows.iter().enumerate().take(self.focused).rev())
    }

    /// The nearest row below the focused row that has tiles.
    fn row_below(&self) -> Option<usize> {
        first_with_tiles(self.rows.iter().enumerate().skip(self.focused + 1))
    }

    pub(super) fn focused_row(&self) -> Option<&Row> {
        self.rows.get(self.focused)
    }

    fn focused_row_mut(&mut self) -> Option<&mut Row> {
        self.rows.get_mut(self.focused)
    }
}

/// The index of the first of `rows` that has tiles, each given with its index.
fn first_with_tiles<'a>(mut rows: impl Iterator<Item = (usize, &'a Row)>) -> Option<usize> {
    rows.find(|(_, row)| !row.items.is_empty())
        .map(|(index, _)| index)
}

impl App {
    /// Takes the lengths of the home screen that the window measured, places the rows by them and
    /// scrolls the page to the focused line (`specs/026-home-screen.md, FR-2`, `FR-5`).
    pub fn set_home_metrics(&mut self, metrics: Metrics) {
        self.browse.home.metrics = metrics;
        self.browse.home.scroll_to_focus(self.layout.tiles);
    }

    /// Selects the series on tile `tile` of the focused row, with no season selected
    /// (`specs/026-home-screen.md, FR-17`), and scrolls the page to its line.
    fn change_series(&mut self, tile: usize) {
        self.browse.select_series(tile);
        self.browse.home.scroll_to_focus(self.layout.tiles);
    }

    /// Works the Continue watching row out from the progress as it is now and scrolls the page to
    /// the focused line, as the home screen comes to show: `home_key` changes.
    ///
    /// After a scan it focuses the first tile of the row, or of the first shelf that has items;
    /// later it keeps the focused tile (`specs/026-home-screen.md, FR-8`, `FR-23`).
    pub(in crate::app) fn show_home(&mut self) {
        let items = self.continue_watching();
        self.browse.home.show_continue(items, self.layout.tiles);
    }

    /// Returns to the browse screen after a playback stopped or failed.
    ///
    /// A playback that started on the home screen returns to it, with Continue watching worked out
    /// again. One that started on a series page focuses the series' next up when the stop was at
    /// or past the watched point (`specs/026-home-screen.md, FR-21`).
    pub(in crate::app) fn return_to_browse(&mut self, watched_by_stop: bool) {
        if self.browse.zone == Some(Zone::Series) {
            self.show_home();
        } else if watched_by_stop {
            self.focus_next_up();
        }
    }

    /// The key of the home screen's latest showing, which changes each time the home screen comes
    /// to show and never otherwise (`specs/026-home-screen.md, FR-23`).
    #[must_use]
    pub(crate) fn home_key(&self) -> u32 {
        self.browse.home.shown
    }

    /// Whether the focus is on a tile of the Continue watching row.
    pub(super) fn on_continue_row(&self) -> bool {
        self.browse.zone == Some(Zone::Series)
            && self
                .browse
                .home
                .focused_row()
                .is_some_and(|row| row.id == RowId::Continue)
    }

    /// Plays the focused series' next up from its saved position, as its grid would, and opens no
    /// page (`specs/026-home-screen.md, FR-9`).
    pub(super) fn play_next_up(&mut self) -> Vec<Command> {
        let Some(video) = self.next_up_video() else {
            return Vec::new();
        };
        self.start_playback(video)
    }

    /// The video of the focused series' next up, an index into the scanned videos.
    fn next_up_video(&self) -> Option<usize> {
        let series = self.browse.home.series()?;
        let next_up = self.series_next_up(series)?;
        self.video_at(EpisodeAt {
            series,
            season: next_up.season,
            episode: next_up.episode,
        })
    }

    /// Moves the focus one line up or down in a row that wraps, and from its first or last line, or
    /// in any other row, to the current tile of the nearest row above or below that has tiles. It
    /// keeps the focus where it is on the first or last such row
    /// (`specs/026-home-screen.md, FR-6`).
    pub(super) fn move_up_or_down(&mut self, action: Action) {
        if let Some(tile) = self.tile_a_line_away(action) {
            self.change_series(tile);
            return;
        }
        let home = &self.browse.home;
        let row = match action {
            Action::Up => home.row_above(),
            Action::Down => home.row_below(),
            _ => None,
        };
        if let Some(row) = row {
            self.browse.home.focus_row(row, self.layout.tiles);
        }
    }

    /// The tile one line above or below the current tile of the focused row, in its column, when
    /// the row wraps and has that line: the line's last tile when it is shorter.
    fn tile_a_line_away(&self, action: Action) -> Option<usize> {
        self.tile_on_line(|line, last_line| match action {
            Action::Up => line.checked_sub(1),
            Action::Down => Some(line + 1).filter(|&below| below <= last_line),
            _ => None,
        })
    }

    /// The tile a page above or below the current tile of the focused row, when the row wraps: as
    /// many lines away as `lines_per_page` says, in the same column, stopping on the first or last
    /// line, and on its last tile when it is shorter (`specs/026-home-screen.md, FR-7`).
    fn tile_a_page_away(&self, action: Action) -> Option<usize> {
        let page = lines_per_page(self.browse.home.metrics);
        self.tile_on_line(|line, _| match action {
            Action::PageUp => Some(line.saturating_sub(page)),
            Action::PageDown => Some(line.saturating_add(page)),
            _ => None,
        })
    }

    /// The tile in the column of the current tile of the focused row, on the line that `target`
    /// picks from the current line and the last line, when the row wraps: the line's last tile
    /// when it is shorter, or when the line is past the last.
    fn tile_on_line(&self, target: impl FnOnce(usize, usize) -> Option<usize>) -> Option<usize> {
        let row = self.browse.home.focused_row().filter(|row| row.wraps)?;
        let last = row.items.len().checked_sub(1)?;
        let columns = self.layout.tiles;
        let (line, column) = (row.current / columns, row.current % columns);
        let line = target(line, last / columns)?;
        Some(card_in_row(line, column, columns, last))
    }

    /// Moves the current tile one tile or one page, stopping on the first and last tiles. A page
    /// is `layout.tiles` tiles, or in a row that wraps the lines that `tile_a_page_away` moves.
    pub(super) fn move_in_series_row(&mut self, action: Action) {
        if let Some(tile) = self.tile_a_page_away(action) {
            self.change_series(tile);
            return;
        }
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
            .first_shown(self.layout.tiles)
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
        let first = row.first_shown(tiles);
        if (first..first.saturating_add(tiles)).contains(&row.current) {
            return;
        }
        let Some(last) = row.items.len().checked_sub(1) else {
            return;
        };
        self.change_series((first + (tiles - 1) / 2).min(last));
    }

    pub(super) fn scroll_series_row_to_selection(&mut self) {
        let columns = self.layout.tiles;
        if let Some(row) = self.browse.home.focused_row_mut() {
            row.show_current(columns);
        }
    }
}
