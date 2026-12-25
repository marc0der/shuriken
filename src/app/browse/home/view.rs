//! What the home screen draws: its rows, each under its heading, with the tiles that show.

use super::RowId;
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
    /// Only the focused row's current tile is focused. A row's `message`, `top` and `wraps`, and
    /// the `scroll`, hold their empty values: this lays out no row yet.
    #[must_use]
    pub fn home(&self) -> HomeView {
        let home = &self.browse.home;
        let rows = if self.browse.zone.is_none() {
            Vec::new()
        } else {
            let tiles_hold_focus = self.tiles_hold_focus();
            home.rows
                .iter()
                .enumerate()
                .map(|(index, row)| RowView {
                    id: row.id,
                    heading: self.row_heading(row.id),
                    message: String::new(),
                    tiles: self.row_tiles(row, tiles_hold_focus && index == home.focused),
                    first: row.first,
                    top: 0.0,
                    wraps: false,
                })
                .collect()
        };
        HomeView { rows, scroll: 0.0 }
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
