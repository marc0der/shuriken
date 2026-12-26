//! The season pills and the episode grid on the browse screen: moving, scrolling and focusing
//! their cards, and the selected series' seasons and episodes.

use super::{Zone, scrolled_by, scrolled_to};
use crate::app::next_up::NextUp;
use crate::app::{Action, App, Command};
use crate::shows::{Episode, EpisodeAt, Season, Series};

impl App {
    pub(super) fn has_pills(&self) -> bool {
        self.selected_seasons().len() > 1
    }

    /// The whole card rows that the selected series' page shows: fewer below a pill line.
    pub(super) fn grid_rows(&self) -> usize {
        match self.browse.rows_with_pills {
            Some(rows) if self.has_pills() => rows,
            _ => self.layout.rows,
        }
    }

    pub(super) fn on_top_row(&self) -> bool {
        self.browse
            .card
            .is_some_and(|card| card < self.layout.columns)
    }

    /// Opens the selected series' page in the grid: on next up's card with its row on top, or, in
    /// a series without a next up, on the card last focused on its page, else on its first card
    /// (`specs/026-home-screen.md, FR-17`).
    pub(super) fn open_page(&mut self) {
        self.browse.page_opens = self.browse.page_opens.wrapping_add(1);
        self.browse.reset_page();
        if let Some(next_up) = self.selected_next_up() {
            self.browse.focus_next_up(next_up);
            self.browse.first_row = next_up.episode / self.layout.columns;
        } else {
            self.browse.select_last_place();
            self.enter_grid();
        }
        self.scroll_grid_to_focus();
    }

    /// Focuses the card last focused in the selected season, or else next up's card when next up
    /// is in that season, or else its first card.
    pub(super) fn enter_grid(&mut self) {
        let next_up_card = self
            .selected_next_up()
            .filter(|next_up| next_up.season == self.browse.season)
            .map(|next_up| next_up.episode);
        self.browse
            .focus_card(self.browse.card.or(next_up_card).unwrap_or(0));
    }

    /// Moves the focus from the pills or the grid to the selected series tile, keeping the card
    /// last focused for the next `open_page`, selecting no season and working Continue watching
    /// out again (`specs/026-home-screen.md, FR-19`, `FR-23`).
    pub(super) fn back_to_the_tile(&mut self) {
        self.browse.remember_place();
        self.browse.reset_page();
        self.browse.zone = Some(Zone::Series);
        self.show_home();
    }

    /// Selects `season` unless it is already selected, which keeps its card and scroll, and
    /// shows the card last focused in `season` since the page opened, if any.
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
        self.play_focused()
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
        let page = self.grid_rows();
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
            Some(Zone::Grid) => self.grid_rows(),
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
        let (columns, rows) = (self.layout.columns, self.grid_rows());
        let first = self.browse.first_row;
        if (first..first.saturating_add(rows)).contains(&(card / columns)) {
            return;
        }
        let middle = first + (rows - 1) / 2;
        self.browse.card = Some(card_in_row(middle, card % columns, columns, last));
    }

    /// Scrolls the grid to the focused card, or, without one, keeps its last page full.
    pub(super) fn scroll_grid_to_focus(&mut self) {
        let (columns, rows) = (self.layout.columns, self.grid_rows());
        let browse = &self.browse;
        let focus_row = browse.card.map_or(browse.first_row, |card| card / columns);
        let card_rows = self.selected_episodes().len().div_ceil(columns);
        self.browse.first_row = scrolled_to(browse.first_row, focus_row, rows, card_rows);
    }

    /// Focuses the selected series' next up, in its season, after one of its episodes played to
    /// its end. Moves on to the next card of the season when the series has no next up, except
    /// in a film series, where the focus stays on its film (`specs/025-library-shelves.md, FR-15`).
    ///
    /// A playback that started on the home screen returns to it instead
    /// (`specs/026-home-screen.md, FR-21`).
    pub(in crate::app) fn focus_next_up_after_end(&mut self) {
        if self.browse.zone == Some(Zone::Series) {
            self.show_home();
            return;
        }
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
        let Some(next_up) = self.selected_next_up() else {
            return false;
        };
        self.focus_episode(next_up);
        true
    }

    /// Focuses `episode` of the selected series, selecting its season, and scrolls it into view.
    ///
    /// Does nothing on the home screen, which has no card to focus.
    pub(in crate::app) fn focus_episode(&mut self, episode: NextUp) {
        if self.browse.zone == Some(Zone::Series) {
            return;
        }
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

    /// Plays the focused card, or the focused film tile's film.
    pub(super) fn play_focused(&mut self) -> Vec<Command> {
        let Some(video) = self.focused_video() else {
            return Vec::new();
        };
        self.start_playback(video)
    }

    /// The video of the focused card or film tile, an index into the scanned videos.
    pub(in crate::app) fn focused_video(&self) -> Option<usize> {
        self.video_at(self.focused_place()?)
    }

    /// The video of the episode at `place`, an index into the scanned videos.
    pub(super) fn video_at(&self, place: EpisodeAt) -> Option<usize> {
        let episode = self
            .shows
            .as_ref()?
            .series
            .get(place.series)?
            .seasons
            .get(place.season)?
            .episodes
            .get(place.episode)?;
        Some(episode.video)
    }

    /// The series and place of the card last focused in the selected season, or of the focused
    /// film tile, whose film is the first episode of its series
    /// (`specs/026-home-screen.md, FR-15`).
    pub(in crate::app) fn focused_place(&self) -> Option<EpisodeAt> {
        let series = self.browse.home.series()?;
        if let Some(episode) = self.browse.card {
            return Some(EpisodeAt {
                series,
                season: self.browse.season,
                episode,
            });
        }
        self.on_film_tile().then_some(EpisodeAt {
            series,
            season: 0,
            episode: 0,
        })
    }

    /// Whether the home screen's focus is on the tile of a film.
    pub(super) fn on_film_tile(&self) -> bool {
        self.browse.zone == Some(Zone::Series)
            && self
                .selected_series_entry()
                .is_some_and(|series| series.film)
    }

    /// The selected series, while the browse screen shows one.
    pub(super) fn shown_series(&self) -> Option<&Series> {
        self.browse.zone?;
        self.selected_series_entry()
    }

    fn selected_series_entry(&self) -> Option<&Series> {
        self.shows.as_ref()?.series.get(self.browse.home.series()?)
    }

    fn selected_next_up(&self) -> Option<NextUp> {
        self.series_next_up(self.browse.home.series()?)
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
pub(super) fn card_in_row(row: usize, column: usize, columns: usize, last: usize) -> usize {
    (row.min(last / columns) * columns + column).min(last)
}
