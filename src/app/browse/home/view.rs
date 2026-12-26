//! What the home screen draws: its rows, each under its heading, with the tiles that show.

use std::ops::Range;

use super::geometry::{row_tops, shown_lines};
use super::{Row, RowId};
use crate::app::App;
use crate::app::browse::TileView;

const CONTINUE_HEADING: &str = "Continue watching";

/// One row of the home screen as the UI draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct RowView {
    pub id: RowId,
    /// `Continue watching`, or the name of the row's shelf.
    pub heading: String,
    /// The line that stands in place of the tiles of an empty shelf; empty for any other row.
    pub message: String,
    /// The tiles that show, from the `first` one.
    pub tiles: Vec<TileView>,
    /// The position among the row's tiles of the first tile that shows.
    pub first: usize,
    /// How far below the top of the page the row's heading starts.
    pub top: f32,
    /// Whether the row's tiles fill lines of the width of the screen, as the shelf grid does.
    pub wraps: bool,
}

/// The home screen as the UI draws it: every row, and how far the page scrolls.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeView {
    pub rows: Vec<RowView>,
    /// How far the page scrolls up.
    pub scroll: f32,
}

impl App {
    /// Every row of the home screen in order, none without a zone.
    ///
    /// Only the focused row's current tile is focused. A row's `top` is where the lengths of
    /// `set_home_metrics` place it, and `scroll` is how far the page scrolls to the focused line.
    /// A row that wraps hands the tiles of the lines that the rows area shows at that scroll.
    #[must_use]
    pub fn home(&self) -> HomeView {
        let home = &self.browse.home;
        let rows = if self.browse.zone.is_none() {
            Vec::new()
        } else {
            let tiles_hold_focus = self.tiles_hold_focus();
            home.rows
                .iter()
                .zip(row_tops(&home.rows, home.metrics, self.layout.tiles))
                .enumerate()
                .map(|(index, (row, top))| {
                    let shown = self.shown_positions(row, top);
                    RowView {
                        id: row.id,
                        heading: self.row_heading(row.id),
                        message: self.row_message(row),
                        first: shown.start,
                        tiles: self.tiles_at(row, shown, tiles_hold_focus && index == home.focused),
                        top,
                        wraps: row.wraps,
                    }
                })
                .collect()
        };
        HomeView {
            rows,
            scroll: home.scroll,
        }
    }

    /// The positions among `row`'s items of the tiles that show: `layout.tiles` tiles from its
    /// first, or, in a row that wraps and starts `top` below the top of the page, the tiles of
    /// the lines that the rows area shows. The last line may reach past the row's last item.
    fn shown_positions(&self, row: &Row, top: f32) -> Range<usize> {
        let columns = self.layout.tiles;
        if !row.wraps {
            let first = row.first_shown(columns);
            return first..first.saturating_add(columns);
        }
        let home = &self.browse.home;
        let lines = shown_lines(row.line_count(columns), top, home.scroll, home.metrics);
        lines.start.saturating_mul(columns)..lines.end.saturating_mul(columns)
    }

    /// What stands in place of the tiles of an empty shelf's row, and nothing for any other row:
    /// the error of the shelf's root, else that the root holds no video
    /// (`specs/026-home-screen.md`, FR-3).
    fn row_message(&self, row: &Row) -> String {
        let RowId::Shelf(shelf) = row.id else {
            return String::new();
        };
        if !row.items.is_empty() {
            return String::new();
        }
        // Only a root's own shelf is ever empty, and each of several roots is one shelf, in order
        // (`specs/025-library-shelves.md`, FR-3), so the shelf's index is its root's.
        if let Some(Some(error)) = self.browse.root_errors.get(shelf) {
            return error.clone();
        }
        self.roots.get(shelf).map_or_else(String::new, |root| {
            format!("No videos were found in {}", self.shown_folder(root))
        })
    }

    fn row_heading(&self, id: RowId) -> String {
        match id {
            RowId::Continue => CONTINUE_HEADING.to_owned(),
            RowId::Shelf(index) => self
                .shows
                .as_ref()
                .and_then(|shows| shows.shelves.get(index))
                .map_or_else(String::new, |shelf| shelf.name.clone()),
        }
    }
}

#[cfg(test)]
impl App {
    /// The tiles that the home screen shows in its focused row.
    pub(in crate::app) fn focused_row_tiles(&self) -> Vec<TileView> {
        self.home()
            .rows
            .into_iter()
            .nth(self.browse.home.focused)
            .map_or_else(Vec::new, |row| row.tiles)
    }
}
