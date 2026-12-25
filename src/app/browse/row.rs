//! The series row on the browse screen: selecting a series, moving along the row and scrolling it.

use super::{Zone, scrolled_by, scrolled_to};
use crate::app::{Action, App};

impl App {
    /// Selects `series` unless it is already selected, which keeps its season and card.
    fn change_series(&mut self, series: usize) {
        if series != self.browse.series {
            self.select_series_for_next_up(series);
        }
    }

    /// Selects `series` on the season of its next up, which the grid focuses until a card has
    /// focus, or on its first season when it has none.
    pub(super) fn select_series_for_next_up(&mut self, series: usize) {
        let next_up = self.series_next_up(series);
        self.browse.select_series(series, next_up);
        self.scroll_grid_to_focus();
    }

    /// Selects the series with the most recently played episode, as `select_series_for_next_up`
    /// does, and scrolls the series row to its tile. Selects the first series the same way when
    /// no series has a last-played time, so its next up still applies (FR-10).
    pub(in crate::app) fn select_most_recently_played_series(&mut self) {
        if let Some(series) = self.most_recently_played_series() {
            self.select_series_for_next_up(series);
            self.scroll_series_row_to_selection();
        } else if self.series_count() > 0 {
            self.select_series_for_next_up(0);
        }
    }

    /// Moves the selected tile one tile or one page, stopping on the first and last tiles.
    pub(super) fn move_in_series_row(&mut self, action: Action) {
        let Some(last) = self.series_count().checked_sub(1) else {
            return;
        };
        let series = self.browse.series;
        let page = self.layout.tiles;
        let target = match action {
            Action::Left => series.saturating_sub(1),
            Action::Right => (series + 1).min(last),
            Action::PageUp => series.saturating_sub(page),
            Action::PageDown => (series + page).min(last),
            _ => series,
        };
        self.change_series(target);
    }

    /// Selects and focuses the series on tile `offset` of the series row, if it exists.
    pub(super) fn tap_tile(&mut self, offset: usize) {
        let Some(series) = self
            .browse
            .first_tile
            .checked_add(offset)
            .filter(|&series| series < self.series_count())
        else {
            return;
        };
        self.change_series(series);
        self.browse.zone = Some(Zone::Series);
    }

    pub(super) fn scroll_tiles(&mut self, by: i32) {
        let first_tile = self.browse.first_tile;
        self.browse.first_tile =
            scrolled_by(first_tile, by, self.layout.tiles, self.series_count());
    }

    /// Selects the left of the two middle visible tiles when the focused tile is off screen.
    pub(super) fn end_tiles_drag(&mut self) {
        if self.browse.zone != Some(Zone::Series) {
            return;
        }
        let first = self.browse.first_tile;
        let tiles = self.layout.tiles;
        if (first..first.saturating_add(tiles)).contains(&self.browse.series) {
            return;
        }
        let Some(last) = self.series_count().checked_sub(1) else {
            return;
        };
        self.change_series((first + (tiles - 1) / 2).min(last));
    }

    pub(super) fn scroll_series_row_to_selection(&mut self) {
        let browse = &self.browse;
        self.browse.first_tile = scrolled_to(
            browse.first_tile,
            browse.series,
            self.layout.tiles,
            self.series_count(),
        );
    }

    fn series_count(&self) -> usize {
        self.shows.as_ref().map_or(0, |shows| shows.series.len())
    }
}
