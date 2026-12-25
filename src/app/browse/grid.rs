//! The season pills and the episode grid on the browse screen: moving, scrolling and focusing
//! their cards, and the selected series' seasons and episodes.

use super::{Layout, Zone, scrolled_by, scrolled_to};
use crate::app::next_up::NextUp;
use crate::app::{Action, App, Command};
use crate::shows::{Episode, Season, Series};

impl App {
    pub(super) fn has_pills(&self) -> bool {
        self.selected_seasons().len() > 1
    }

    pub(super) fn on_top_row(&self) -> bool {
        self.browse
            .card
            .is_some_and(|card| card < self.layout.columns)
    }

    /// Opens the selected series' page in the grid, with the selected series selected again as
    /// `select_series_for_next_up` does: on next up's card with its row on top, or, in a series
    /// without a next up, on the card last focused on its page, else on its first card
    /// (`specs/026-home-screen.md, FR-17`).
    pub(super) fn open_page(&mut self) {
        self.browse.season_cards.clear();
        self.select_series_for_next_up(self.browse.series);
        if self.browse.pending_next_up.is_none() {
            self.browse.select_last_place();
        }
        self.browse.enter_grid();
        self.scroll_grid_to_focus();
    }

    /// Moves the focus from the pills or the grid to the selected series tile, keeping the card
    /// last focused for the next `open_page`. A series with a next up, worked out now, is
    /// selected again as `select_series_for_next_up` selects it; a film series, which has none,
    /// and a series with no next up keep their season and card
    /// (`specs/020-back-to-next-up.md`, FR-1, FR-2, FR-4).
    pub(super) fn back_to_the_tile(&mut self) {
        let series = self.browse.series;
        self.browse.remember_place();
        if self.series_next_up(series).is_some() {
            self.select_series_for_next_up(series);
        }
        self.browse.zone = Some(Zone::Series);
    }

    /// Selects `season` unless it is already selected, which keeps its card and scroll, and
    /// shows the card last focused in `season` since the page opened, else next up's row when
    /// next up is in `season`.
    pub(super) fn change_season(&mut self, season: usize) {
        if season != self.browse.season {
            self.browse.select_season(season);
            self.scroll_grid_to_focus();
        }
    }

    /// Selects and focuses pill `index`, if the selected series shows it.
    pub(super) fn tap_season(&mut self, index: usize) {
        if !self.has_pills() || index >= self.selected_seasons().len() {
            return;
        }
        self.change_season(index);
        self.browse.zone = Some(Zone::Seasons);
    }

    /// Focuses and plays the card at `row` from the grid's top and `column`, if it exists.
    pub(super) fn tap_card(&mut self, row: usize, column: usize) -> Vec<Command> {
        if !self.focus_card_at(row, column) {
            return Vec::new();
        }
        self.play_focused_card()
    }

    /// Focuses the card at `row` from the grid's top and `column`, if it exists, and toggles
    /// whether it is watched without playing it.
    pub(super) fn long_press_card(&mut self, row: usize, column: usize) -> Vec<Command> {
        if !self.focus_card_at(row, column) {
            return Vec::new();
        }
        self.toggle_watched()
    }

    /// Focuses the card at `row` from the grid's top and `column` and scrolls it into view.
    /// Returns whether the card exists.
    fn focus_card_at(&mut self, row: usize, column: usize) -> bool {
        let columns = self.layout.columns;
        let Some(card) = self
            .browse
            .first_row
            .checked_add(row)
            .and_then(|row| row.checked_mul(columns))
            .and_then(|start| start.checked_add(column))
            .filter(|&card| column < columns && card < self.selected_episodes().len())
        else {
            return false;
        };
        self.browse.focus_card(card);
        self.scroll_focus_into_view();
        true
    }

    /// Moves the focused card one card in episode order, across rows, stopping on the grid's
    /// first and last cards, or one row or one page of rows, stopping at the ends of its
    /// column, or on the last card of a shorter last row.
    pub(super) fn move_in_grid(&mut self, action: Action) {
        let Some(card) = self.browse.card else {
            return;
        };
        let Some(last) = self.selected_episodes().len().checked_sub(1) else {
            return;
        };
        let columns = self.layout.columns;
        let page = self.layout.rows;
        let (row, column) = (card / columns, card % columns);
        let in_row = |target: usize| card_in_row(target, column, columns, last);
        self.browse.card = Some(match action {
            Action::Left if card > 0 => card - 1,
            Action::Right if card < last => card + 1,
            Action::Up => in_row(row.saturating_sub(1)),
            Action::Down => in_row(row + 1),
            Action::PageUp => in_row(row.saturating_sub(page)),
            Action::PageDown => in_row(row + page),
            _ => card,
        });
    }

    /// Scrolls the grid, keeping its last page full while it has focus, or else stopping on
    /// its last row, since the series-focused layout shows fewer rows than `Layout::rows`.
    pub(super) fn scroll_grid(&mut self, by: i32) {
        let card_rows = self.selected_episodes().len().div_ceil(self.layout.columns);
        let last_page_rows = match self.browse.zone {
            Some(Zone::Grid) => self.layout.rows,
            _ => 1,
        };
        let first_row = self.browse.first_row;
        self.browse.first_row = scrolled_by(first_row, by, last_page_rows, card_rows);
    }

    /// Focuses the middle visible row, the upper of two, when the focused card is off screen.
    pub(super) fn end_grid_drag(&mut self) {
        if self.browse.zone != Some(Zone::Grid) {
            return;
        }
        let Some(card) = self.browse.card else {
            return;
        };
        let Some(last) = self.selected_episodes().len().checked_sub(1) else {
            return;
        };
        let Layout { columns, rows, .. } = self.layout;
        let first = self.browse.first_row;
        if (first..first.saturating_add(rows)).contains(&(card / columns)) {
            return;
        }
        let middle = first + (rows - 1) / 2;
        self.browse.card = Some(card_in_row(middle, card % columns, columns, last));
    }

    /// Scrolls the grid to the focused card. Without one, it puts a pending next up's row on top
    /// with one row visible, or else keeps the last page full.
    pub(super) fn scroll_grid_to_focus(&mut self) {
        let Layout { columns, rows, .. } = self.layout;
        let browse = &self.browse;
        let (focus_row, visible_rows) = match (browse.card, browse.next_up_card()) {
            (Some(card), _) => (card / columns, rows),
            (None, Some(next_up_card)) => (next_up_card / columns, 1),
            (None, None) => (browse.first_row, rows),
        };
        let card_rows = self.selected_episodes().len().div_ceil(columns);
        self.browse.first_row = scrolled_to(browse.first_row, focus_row, visible_rows, card_rows);
    }

    /// Focuses the selected series' next up, in its season, after one of its episodes played to
    /// its end. Moves on to the next card of the season when the series has no next up, except
    /// in a film series, where the focus stays on its film (`specs/025-library-shelves.md, FR-15`).
    pub(in crate::app) fn focus_next_up_after_end(&mut self) {
        let in_movies = self
            .selected_series_entry()
            .is_some_and(|series| series.film);
        if !self.focus_next_up() && !in_movies {
            self.focus_next_card();
        }
    }

    /// Focuses the selected series' next up, selecting its season, and scrolls it into view.
    /// Returns false, and keeps the focus, when the series has no next up.
    pub(in crate::app) fn focus_next_up(&mut self) -> bool {
        let Some(next_up) = self.series_next_up(self.browse.series) else {
            return false;
        };
        self.focus_episode(next_up);
        true
    }

    /// Focuses `episode` of the selected series, selecting its season, and scrolls it into view.
    pub(in crate::app) fn focus_episode(&mut self, episode: NextUp) {
        self.browse.focus_next_up(episode);
        self.scroll_focus_into_view();
    }

    /// Moves the focus from the played card to the next one, or keeps it on the season's last.
    fn focus_next_card(&mut self) {
        let Some(last) = self.selected_episodes().len().checked_sub(1) else {
            return;
        };
        if let Some(card) = self.browse.card {
            self.browse.card = Some((card + 1).min(last));
        }
        self.scroll_focus_into_view();
    }

    pub(super) fn play_focused_card(&mut self) -> Vec<Command> {
        let Some(video) = self.focused_video() else {
            return Vec::new();
        };
        self.start_playback(video)
    }

    /// The video of the card last focused in the selected season, an index into the scanned
    /// videos.
    pub(in crate::app) fn focused_video(&self) -> Option<usize> {
        let card = self.browse.card?;
        self.selected_episodes()
            .get(card)
            .map(|episode| episode.video)
    }

    /// The selected series, while the browse screen shows one.
    pub(super) fn shown_series(&self) -> Option<&Series> {
        self.browse.zone?;
        self.selected_series_entry()
    }

    fn selected_series_entry(&self) -> Option<&Series> {
        self.shows.as_ref()?.series.get(self.browse.series)
    }

    pub(super) fn selected_seasons(&self) -> &[Season] {
        self.selected_series_entry()
            .map_or(&[], |series| series.seasons.as_slice())
    }

    pub(super) fn selected_episodes(&self) -> &[Episode] {
        self.selected_seasons()
            .get(self.browse.season)
            .map_or(&[], |season| season.episodes.as_slice())
    }
}

/// The card in `column` of `row`, or of the last row when `row` is past it, or that row's last
/// card, `last`, when the row is shorter.
fn card_in_row(row: usize, column: usize, columns: usize, last: usize) -> usize {
    (row.min(last / columns) * columns + column).min(last)
}
