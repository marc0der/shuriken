//! Focus and selection on the browse screen: the series row, the season pills and the episode
//! grid.

use super::next_up::{self, NextUp, tile_label};
use super::{Action, App, Command};
use crate::progress::Entry;
use crate::shows::{Episode, Season, Series, Shows};

/// A part of the browse screen that can hold the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Series,
    Seasons,
    Grid,
}

/// The button of the quit dialog that has the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitChoice {
    Cancel,
    Quit,
}

/// How many series tiles, card columns and fully visible card rows the browse screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub tiles: usize,
    pub columns: usize,
    pub rows: usize,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            tiles: 1,
            columns: 1,
            rows: 1,
        }
    }
}

/// A control in the hint bar: its controller glyph and what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    pub glyph: &'static str,
    pub label: &'static str,
    /// Every label of the hint's slot in its steady row, which the label keeps room for so the
    /// row never moves when the label changes (`specs/018-steady-hints.md`, FR-1); empty for a
    /// slot with one label.
    pub rooms: &'static [&'static str],
}

const X_LABELS: &[&str] = &["Watched", "Unwatched"];

const EPISODES: Hint = Hint {
    glyph: "A",
    label: "Episodes",
    rooms: &[],
};
const PLAY: Hint = Hint {
    glyph: "A",
    label: "Play",
    rooms: &[],
};
const PAGE: Hint = Hint {
    glyph: "LB RB",
    label: "Page",
    rooms: &[],
};
const WATCHED: Hint = Hint {
    glyph: "X",
    label: "Watched",
    rooms: X_LABELS,
};
const UNWATCHED: Hint = Hint {
    glyph: "X",
    label: "Unwatched",
    rooms: X_LABELS,
};
const BACK: Hint = Hint {
    glyph: "B",
    label: "Back",
    rooms: &[],
};
const QUIT: Hint = Hint {
    glyph: "B",
    label: "Quit",
    rooms: &[],
};
const SELECT: Hint = Hint {
    glyph: "A",
    label: "Select",
    rooms: &[],
};
const CANCEL: Hint = Hint {
    glyph: "B",
    label: "Cancel",
    rooms: &[],
};

/// The grid's hints on an unwatched card (`specs/007-watch-progress.md`, FR-18).
const GRID_HINTS: &[Hint] = &[PLAY, PAGE, WATCHED, BACK];
/// The grid's hints on a watched card: with [`GRID_HINTS`], the grid's steady row
/// (`specs/018-steady-hints.md`, FR-5).
const GRID_HINTS_ON_WATCHED: &[Hint] = &[PLAY, PAGE, UNWATCHED, BACK];

/// A series tile as the series row draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileView {
    pub name: String,
    /// The tile's label: its short meta, or where its progress stands.
    pub meta: String,
    /// Whether a check icon goes before `meta`.
    pub watched: bool,
    /// An index into `Theme.series-tints`.
    pub tint: usize,
    pub focused: bool,
}

/// A season pill as the pill line draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PillView {
    pub name: String,
    pub selected: bool,
    pub focused: bool,
}

/// An episode card as the grid draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct CardView {
    /// Empty for an episode without an overline.
    pub overline: String,
    pub title: String,
    pub meta: String,
    /// Whether a check icon goes before the overline.
    pub watched: bool,
    /// How far the bar in the card's bottom padding fills, as a share of its rail's width from
    /// 0 to 1: the share of the duration watched at a saved position with a known duration,
    /// and 1 for a watched episode with no position; `None` draws no bar.
    pub progress: Option<f32>,
    pub focused: bool,
}

/// Which zone has the focus, the series, season and card it selected, and how far each scrolled.
#[derive(Debug, Default)]
pub(super) struct Browse {
    /// `None` while scanning and for an empty library.
    zone: Option<Zone>,
    series: usize,
    season: usize,
    /// The card last focused in the selected season, if any.
    card: Option<usize>,
    /// The selected series' next up, until a card gets focus.
    pending_next_up: Option<NextUp>,
    /// Whether the selected series is Movies and no card has had focus since it was selected,
    /// so entering a grid focuses that season's last-played film (FR-14).
    film_pending: bool,
    /// The series shown on the series row's first tile.
    first_tile: usize,
    /// The card row shown at the grid's top.
    first_row: usize,
}

impl Browse {
    /// The focus on the first series tile, or on nothing when `shows` has no series.
    pub(super) fn after_scan(shows: &Shows) -> Self {
        Self {
            zone: (!shows.series.is_empty()).then_some(Zone::Series),
            ..Self::default()
        }
    }

    /// Selects `series` with the season of its `next_up`, or its first season without one, no
    /// card focused yet and its grid at the top. `movies` marks the series as Movies.
    fn select_series(&mut self, series: usize, next_up: Option<NextUp>, movies: bool) {
        self.series = series;
        self.select_season(next_up.map_or(0, |next_up| next_up.season));
        self.pending_next_up = next_up;
        self.film_pending = movies;
    }

    /// Selects `season` of the selected series, no card focused yet and its grid at the top.
    fn select_season(&mut self, season: usize) {
        self.season = season;
        self.card = None;
        self.first_row = 0;
    }

    /// Focuses the card last focused in the selected season, or else next up's card when next up
    /// is in that season, or else `fallback`, or else its first card.
    fn enter_grid(&mut self, fallback: Option<usize>) {
        self.focus_card(self.card.or(self.next_up_card()).or(fallback).unwrap_or(0));
    }

    /// The card of the pending next up, when it is in the selected season.
    fn next_up_card(&self) -> Option<usize> {
        self.pending_next_up
            .filter(|next_up| next_up.season == self.season)
            .map(|next_up| next_up.episode)
    }

    /// Focuses `card` in the grid, which ends the wait for next up's card or the film's.
    fn focus_card(&mut self, card: usize) {
        self.zone = Some(Zone::Grid);
        self.card = Some(card);
        self.pending_next_up = None;
        self.film_pending = false;
    }

    /// Selects the season of `next_up` and focuses its card.
    fn focus_next_up(&mut self, next_up: NextUp) {
        if next_up.season != self.season {
            self.select_season(next_up.season);
        }
        self.focus_card(next_up.episode);
    }
}

impl App {
    #[must_use]
    pub fn zone(&self) -> Option<Zone> {
        self.browse.zone
    }

    /// The quit dialog's focused button; `None` while the dialog is closed.
    #[must_use]
    pub fn quit_dialog(&self) -> Option<QuitChoice> {
        self.quit_dialog
    }

    /// Acts on `action` while the quit dialog shows: Left and Right move between its buttons, A
    /// presses the focused one, a tap presses its button, and B closes the dialog as Cancel does.
    /// Closing it leaves the focus behind it where it was.
    pub(super) fn handle_quit_dialog(&mut self, action: Action) -> Vec<Command> {
        let choice = match (action, self.quit_dialog) {
            (Action::Left | Action::MoveLeft, Some(_)) => Some(QuitChoice::Cancel),
            (Action::Right | Action::MoveRight, Some(_)) => Some(QuitChoice::Quit),
            (Action::Confirm, Some(QuitChoice::Quit)) | (Action::TapQuit, _) => {
                return vec![Command::Quit];
            }
            (Action::Confirm, Some(QuitChoice::Cancel))
            | (Action::Back | Action::TapCancelQuit, _) => None,
            (_, choice) => choice,
        };
        self.quit_dialog = choice;
        Vec::new()
    }

    /// The index into `Shows::series` of the selected series; `None` without a zone.
    #[must_use]
    pub fn selected_series(&self) -> Option<usize> {
        self.browse.zone.map(|_| self.browse.series)
    }

    /// The index into `Series::seasons` of the selected season; `None` without a zone.
    #[must_use]
    pub fn selected_season(&self) -> Option<usize> {
        self.browse.zone.map(|_| self.browse.season)
    }

    /// The index into `Season::episodes` of the card last focused in the selected season.
    #[must_use]
    pub fn card(&self) -> Option<usize> {
        self.browse.card
    }

    /// The series shown on the series row's first tile.
    #[must_use]
    pub fn first_tile(&self) -> usize {
        self.browse.first_tile
    }

    /// The card row shown at the grid's top.
    #[must_use]
    pub fn first_row(&self) -> usize {
        self.browse.first_row
    }

    /// The hint bar's controls: the quit dialog's while it shows, else the focused zone's, and
    /// B Quit alone without a zone.
    #[must_use]
    pub fn hints(&self) -> &'static [Hint] {
        if self.quit_dialog.is_some() {
            return &[SELECT, CANCEL];
        }
        match self.browse.zone {
            None => &[QUIT],
            Some(Zone::Series) => &[EPISODES, PAGE, QUIT],
            Some(Zone::Seasons) => &[EPISODES, BACK],
            Some(Zone::Grid) if self.focused_card_is_watched() => GRID_HINTS_ON_WATCHED,
            Some(Zone::Grid) => GRID_HINTS,
        }
    }

    /// The focused card's place in its season, as `5 of 28`, while the grid has focus.
    #[must_use]
    pub fn position(&self) -> Option<String> {
        if self.browse.zone != Some(Zone::Grid) {
            return None;
        }
        let card = self.browse.card?;
        Some(format!(
            "{} of {}",
            card + 1,
            self.selected_episodes().len()
        ))
    }

    /// The series row's visible tiles, from `first_tile`; none without a zone, and none focused
    /// while the quit dialog shows.
    #[must_use]
    pub fn tiles(&self) -> Vec<TileView> {
        let (Some(zone), Some(shows)) = (self.browse.zone, &self.shows) else {
            return Vec::new();
        };
        shows
            .series
            .iter()
            .enumerate()
            .skip(self.browse.first_tile)
            .take(self.layout.tiles)
            .map(|(index, series)| {
                let label = tile_label(series, |video| self.progress_of(video));
                TileView {
                    name: series.name.clone(),
                    meta: label.text,
                    watched: label.check,
                    tint: series.tint,
                    focused: zone == Zone::Series
                        && index == self.browse.series
                        && self.quit_dialog.is_none(),
                }
            })
            .collect()
    }

    /// The selected series' season pills, when it has several; none without a zone.
    #[must_use]
    pub fn pills(&self) -> Vec<PillView> {
        let Some(zone) = self.browse.zone else {
            return Vec::new();
        };
        if !self.has_pills() {
            return Vec::new();
        }
        self.selected_seasons()
            .iter()
            .enumerate()
            .map(|(index, season)| {
                let selected = index == self.browse.season;
                PillView {
                    name: season.name.clone(),
                    selected,
                    focused: selected && zone == Zone::Seasons,
                }
            })
            .collect()
    }

    /// The grid's visible cards, row by row from `first_row`; none without a zone.
    #[must_use]
    pub fn cards(&self) -> Vec<CardView> {
        let Some(zone) = self.browse.zone else {
            return Vec::new();
        };
        let Layout { columns, rows, .. } = self.layout;
        self.selected_episodes()
            .iter()
            .enumerate()
            .skip(self.browse.first_row.saturating_mul(columns))
            .take(rows.saturating_mul(columns))
            .map(|(index, episode)| {
                let entry = self.progress_of(episode.video);
                CardView {
                    overline: episode.overline.clone().unwrap_or_default(),
                    title: episode.title.clone(),
                    meta: episode.meta.clone(),
                    watched: entry.is_some_and(|entry| entry.watched),
                    progress: entry.and_then(card_bar),
                    focused: zone == Zone::Grid && self.browse.card == Some(index),
                }
            })
            .collect()
    }

    /// The selected series' name; empty without a zone.
    #[must_use]
    pub fn selected_name(&self) -> &str {
        self.shown_series().map_or("", |series| &series.name)
    }

    /// The selected series' meta line; empty without a zone.
    #[must_use]
    pub fn selected_meta(&self) -> &str {
        self.shown_series().map_or("", |series| &series.meta)
    }

    /// Takes the counts the browse screen shows, each at least 1, and keeps the focus in view.
    pub fn set_layout(&mut self, layout: Layout) {
        self.layout = Layout {
            tiles: layout.tiles.max(1),
            columns: layout.columns.max(1),
            rows: layout.rows.max(1),
        };
        self.scroll_focus_into_view();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "debt: split the match into one method per zone"
    )]
    pub(super) fn handle_browse(&mut self, action: Action) -> Vec<Command> {
        let action = match action {
            Action::MoveUp => Action::Up,
            Action::MoveDown => Action::Down,
            Action::MoveLeft => Action::Left,
            Action::MoveRight => Action::Right,
            other => other,
        };
        match (self.browse.zone, action) {
            (
                Some(Zone::Series),
                Action::Left | Action::Right | Action::PageUp | Action::PageDown,
            ) => self.move_in_series_row(action),
            (Some(Zone::Series), Action::Down) => {
                if self.has_pills() {
                    self.browse.zone = Some(Zone::Seasons);
                } else {
                    self.browse.enter_grid(self.pending_film_card());
                }
            }
            (Some(Zone::Seasons), Action::Left) => {
                if let Some(previous) = self.browse.season.checked_sub(1) {
                    self.change_season(previous);
                }
            }
            (Some(Zone::Seasons), Action::Right) => {
                let next = self.browse.season + 1;
                if next < self.selected_seasons().len() {
                    self.change_season(next);
                }
            }
            (Some(Zone::Series | Zone::Seasons), Action::Confirm)
            | (Some(Zone::Seasons), Action::Down) => {
                self.browse.enter_grid(self.pending_film_card());
            }
            (Some(Zone::Seasons | Zone::Grid), Action::Back | Action::TapSeriesName) => {
                self.back_to_the_tile();
            }
            (Some(Zone::Seasons), Action::Up) => self.browse.zone = Some(Zone::Series),
            (Some(Zone::Series) | None, Action::Back) => {
                self.quit_dialog = Some(QuitChoice::Cancel);
            }
            (Some(Zone::Grid), Action::Up) if self.on_top_row() => {
                self.browse.zone = Some(if self.has_pills() {
                    Zone::Seasons
                } else {
                    Zone::Series
                });
            }
            (
                Some(Zone::Grid),
                Action::Left
                | Action::Right
                | Action::Up
                | Action::Down
                | Action::PageUp
                | Action::PageDown,
            ) => self.move_in_grid(action),
            (Some(Zone::Grid), Action::Confirm) => return self.play_focused_card(),
            (Some(Zone::Grid), Action::ToggleWatched) => return self.toggle_watched(),
            (Some(_), Action::TapTile(offset)) => self.tap_tile(offset),
            (Some(_), Action::TapSeason(index)) => self.tap_season(index),
            (Some(_), Action::TapCard(row, column)) => return self.tap_card(row, column),
            (Some(_), Action::LongPressCard(row, column)) => {
                return self.long_press_card(row, column);
            }
            // A drag scrolls without moving the focus, so it skips the scroll back to the focus.
            (
                Some(_),
                Action::ScrollTiles(_)
                | Action::ScrollGrid(_)
                | Action::TilesDragEnded
                | Action::GridDragEnded,
            ) => {
                self.handle_drag(action);
                return Vec::new();
            }
            _ => {}
        }
        match self.browse.zone {
            Some(Zone::Series) => self.scroll_series_row_to_selection(),
            Some(Zone::Grid) => self.scroll_grid_to_focus(),
            Some(Zone::Seasons) | None => {}
        }
        Vec::new()
    }

    fn has_pills(&self) -> bool {
        self.selected_seasons().len() > 1
    }

    fn on_top_row(&self) -> bool {
        self.browse
            .card
            .is_some_and(|card| card < self.layout.columns)
    }

    /// Selects `series` unless it is already selected, which keeps its season and card.
    fn change_series(&mut self, series: usize) {
        if series != self.browse.series {
            self.select_series_for_next_up(series);
        }
    }

    /// Selects `series` on the season of its next up, which the grid focuses until a card has
    /// focus, or on its first season when it has none. In Movies, the grid focuses each season's
    /// last-played film until a card has focus.
    pub(super) fn select_series_for_next_up(&mut self, series: usize) {
        let next_up = self.series_next_up(series);
        let movies = self
            .shows
            .as_ref()
            .and_then(|shows| shows.series.get(series))
            .is_some_and(|series| series.movies);
        self.browse.select_series(series, next_up, movies);
        self.scroll_grid_to_focus();
    }

    /// Moves the focus from the pills or the grid to the selected series tile. A series with a
    /// next up, worked out now, is selected again as `select_series_for_next_up` selects it, so
    /// A leads to next up again; Movies, which has none, and a series with no next up keep their
    /// season and card (`specs/020-back-to-next-up.md`, FR-1, FR-2, FR-4).
    fn back_to_the_tile(&mut self) {
        let series = self.browse.series;
        if self.series_next_up(series).is_some() {
            self.select_series_for_next_up(series);
        }
        self.browse.zone = Some(Zone::Series);
    }

    /// The selected season's last-played film, while Movies waits for its first card focus.
    fn pending_film_card(&self) -> Option<usize> {
        if !self.browse.film_pending {
            return None;
        }
        let season = self.selected_seasons().get(self.browse.season)?;
        next_up::last_played_in_season(season, |video| self.progress_of(video))
    }

    /// Selects the series with the most recently played episode, as `select_series_for_next_up`
    /// does, and scrolls the series row to its tile. Selects the first series the same way when
    /// no series has a last-played time, so its next up still applies (FR-10).
    pub(super) fn select_most_recently_played_series(&mut self) {
        if let Some(series) = self.most_recently_played_series() {
            self.select_series_for_next_up(series);
            self.scroll_series_row_to_selection();
        } else if self.series_count() > 0 {
            self.select_series_for_next_up(0);
        }
    }

    /// Selects `season` unless it is already selected, which keeps its card and scroll, and
    /// shows next up's row when next up is in `season`.
    fn change_season(&mut self, season: usize) {
        if season != self.browse.season {
            self.browse.select_season(season);
            self.scroll_grid_to_focus();
        }
    }

    /// Moves the selected tile one tile or one page, stopping on the first and last tiles.
    fn move_in_series_row(&mut self, action: Action) {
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
    fn tap_tile(&mut self, offset: usize) {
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

    /// Selects and focuses pill `index`, if the selected series shows it.
    fn tap_season(&mut self, index: usize) {
        if !self.has_pills() || index >= self.selected_seasons().len() {
            return;
        }
        self.change_season(index);
        self.browse.zone = Some(Zone::Seasons);
    }

    /// Focuses and plays the card at `row` from the grid's top and `column`, if it exists.
    fn tap_card(&mut self, row: usize, column: usize) -> Vec<Command> {
        if !self.focus_card_at(row, column) {
            return Vec::new();
        }
        self.play_focused_card()
    }

    /// Focuses the card at `row` from the grid's top and `column`, if it exists, and toggles
    /// whether it is watched without playing it.
    fn long_press_card(&mut self, row: usize, column: usize) -> Vec<Command> {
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
    fn move_in_grid(&mut self, action: Action) {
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

    fn handle_drag(&mut self, action: Action) {
        match action {
            Action::ScrollTiles(by) => self.scroll_tiles(by),
            Action::ScrollGrid(by) => self.scroll_grid(by),
            Action::TilesDragEnded => self.end_tiles_drag(),
            Action::GridDragEnded => self.end_grid_drag(),
            _ => {}
        }
    }

    fn scroll_tiles(&mut self, by: i32) {
        let first_tile = self.browse.first_tile;
        self.browse.first_tile =
            scrolled_by(first_tile, by, self.layout.tiles, self.series_count());
    }

    /// Scrolls the grid, keeping its last page full while it has focus, or else stopping on
    /// its last row, since the series-focused layout shows fewer rows than `Layout::rows`.
    fn scroll_grid(&mut self, by: i32) {
        let card_rows = self.selected_episodes().len().div_ceil(self.layout.columns);
        let last_page_rows = match self.browse.zone {
            Some(Zone::Grid) => self.layout.rows,
            _ => 1,
        };
        let first_row = self.browse.first_row;
        self.browse.first_row = scrolled_by(first_row, by, last_page_rows, card_rows);
    }

    /// Selects the left of the two middle visible tiles when the focused tile is off screen.
    fn end_tiles_drag(&mut self) {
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

    /// Focuses the middle visible row, the upper of two, when the focused card is off screen.
    fn end_grid_drag(&mut self) {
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

    /// Scrolls the series row to the selected tile and the grid to the focused card.
    fn scroll_focus_into_view(&mut self) {
        if self.browse.zone.is_none() {
            return;
        }
        self.scroll_series_row_to_selection();
        self.scroll_grid_to_focus();
    }

    fn scroll_series_row_to_selection(&mut self) {
        let browse = &self.browse;
        self.browse.first_tile = scrolled_to(
            browse.first_tile,
            browse.series,
            self.layout.tiles,
            self.series_count(),
        );
    }

    /// Scrolls the grid to the focused card. Without one, it puts a pending next up's row on top
    /// with one row visible, or else keeps the last page full.
    fn scroll_grid_to_focus(&mut self) {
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
    /// in Movies, where the focus stays on the played film (FR-14).
    pub(super) fn focus_next_up_after_end(&mut self) {
        let in_movies = self
            .selected_series_entry()
            .is_some_and(|series| series.movies);
        if !self.focus_next_up() && !in_movies {
            self.focus_next_card();
        }
    }

    /// Focuses the selected series' next up, selecting its season, and scrolls it into view.
    /// Returns false, and keeps the focus, when the series has no next up.
    pub(super) fn focus_next_up(&mut self) -> bool {
        let Some(next_up) = self.series_next_up(self.browse.series) else {
            return false;
        };
        self.focus_episode(next_up);
        true
    }

    /// Focuses `episode` of the selected series, selecting its season, and scrolls it into view.
    pub(super) fn focus_episode(&mut self, episode: NextUp) {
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

    fn play_focused_card(&mut self) -> Vec<Command> {
        let Some(video) = self.focused_video() else {
            return Vec::new();
        };
        self.start_playback(video)
    }

    /// The video of the card last focused in the selected season, an index into the scanned
    /// videos.
    pub(super) fn focused_video(&self) -> Option<usize> {
        let card = self.browse.card?;
        self.selected_episodes()
            .get(card)
            .map(|episode| episode.video)
    }

    fn focused_card_is_watched(&self) -> bool {
        self.focused_video()
            .and_then(|video| self.progress_of(video))
            .is_some_and(|entry| entry.watched)
    }

    fn series_count(&self) -> usize {
        self.shows.as_ref().map_or(0, |shows| shows.series.len())
    }

    /// The selected series, while the browse screen shows one.
    fn shown_series(&self) -> Option<&Series> {
        self.browse.zone?;
        self.selected_series_entry()
    }

    fn selected_series_entry(&self) -> Option<&Series> {
        self.shows.as_ref()?.series.get(self.browse.series)
    }

    fn selected_seasons(&self) -> &[Season] {
        self.selected_series_entry()
            .map_or(&[], |series| series.seasons.as_slice())
    }

    fn selected_episodes(&self) -> &[Episode] {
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

/// The first of `count` items to show, `visible` at a time, after a scroll of `by` items from
/// `first`, stopping on the first item and on a full last page.
fn scrolled_by(first: usize, by: i32, visible: usize, count: usize) -> usize {
    first
        .saturating_add_signed(by as isize)
        .min(count.saturating_sub(visible))
}

/// The first of `count` items to show, `visible` at a time, so that item `focus` shows in full
/// and the last page is full.
fn scrolled_to(first: usize, focus: usize, visible: usize, count: usize) -> usize {
    first
        .clamp((focus + 1).saturating_sub(visible), focus)
        .min(count.saturating_sub(visible))
}

/// How far the card's bar fills, from 0 to 1: full for a watched episode with no position, else
/// the share its saved position has watched; `None` without a position or a duration above 0.
#[expect(
    clippy::cast_possible_truncation,
    reason = "debt: a named helper that narrows f64 to f32 and says how it rounds"
)]
fn card_bar(entry: &Entry) -> Option<f32> {
    let Some(position) = entry.position else {
        return entry.watched.then_some(1.0);
    };
    let duration = entry.duration.filter(|&seconds| seconds > 0)?;
    Some((f64::from(position) / f64::from(duration)).clamp(0.0, 1.0) as f32)
}

/// Panics unless `rows` form a steady row (`specs/018-steady-hints.md`, Terms): each slot holds
/// one glyph in every row, and each hint keeps room for every label its slot shows, and for no
/// label it never shows.
#[cfg(test)]
pub(super) fn assert_steady(rows: &[&[Hint]]) {
    let slots = rows.first().map_or(0, |row| row.len());
    assert!(
        rows.iter().all(|row| row.len() == slots),
        "{rows:?} differ in length"
    );
    for slot in 0..slots {
        let hints: Vec<Hint> = rows.iter().map(|row| row[slot]).collect();
        let mut labels: Vec<&str> = hints.iter().map(|hint| hint.label).collect();
        labels.sort_unstable();
        labels.dedup();
        let wanted_rooms: &[&str] = if labels.len() == 1 { &[] } else { &labels };
        for hint in &hints {
            assert_eq!(hint.glyph, hints[0].glyph, "slot {slot} of {rows:?}");
            let mut rooms = hint.rooms.to_vec();
            rooms.sort_unstable();
            assert_eq!(
                rooms, wanted_rooms,
                "{hint:?} does not keep room for exactly the labels {labels:?} of its slot"
            );
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use super::*;
    use crate::app::Screen;
    use crate::library::Video;
    use crate::progress::{Entry, Mark, Store};

    fn scanned(paths: &[&str]) -> App {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(
            paths
                .iter()
                .map(|path| Video::new(Path::new("/media"), PathBuf::from(path), 0))
                .collect(),
        );
        app
    }

    /// Series `A` with one season of two episodes, `B` with two seasons, and `C` with one.
    fn library() -> App {
        scanned(&[
            "/media/A/A - 01.mkv",
            "/media/A/A - 02.mkv",
            "/media/B/Season 1/B - 01.mkv",
            "/media/B/Season 2/B - 01.mkv",
            "/media/C/C - 01.mkv",
        ])
    }

    /// One series, `S`, with one season of `episodes` episodes, its grid focused on card 0.
    fn grid(episodes: usize, columns: usize, rows: usize) -> App {
        let paths: Vec<String> = (1..=episodes)
            .map(|number| format!("/media/S/S - {number:02}.mkv"))
            .collect();
        let mut app = scanned(&paths.iter().map(String::as_str).collect::<Vec<_>>());
        app.set_layout(Layout {
            tiles: 1,
            columns,
            rows,
        });
        handle_all(&mut app, &[Action::Down]);
        app
    }

    /// `count` series of one episode each, `tiles` tiles across, focused on the first tile.
    fn series_row(count: usize, tiles: usize) -> App {
        let paths: Vec<String> = (0..count)
            .map(|series| format!("/media/S{series:02}.mkv"))
            .collect();
        let mut app = scanned(&paths.iter().map(String::as_str).collect::<Vec<_>>());
        app.set_layout(Layout {
            tiles,
            columns: 1,
            rows: 1,
        });
        app
    }

    /// One series, `S`, with `count` seasons of `episodes` episodes, two cards across, focused
    /// on its tile.
    fn seasons(count: usize, episodes: usize) -> App {
        let paths: Vec<String> = (1..=count)
            .flat_map(|season| {
                (1..=episodes)
                    .map(move |number| format!("/media/S/Season {season}/S - {number:02}.mkv"))
            })
            .collect();
        let mut app = scanned(&paths.iter().map(String::as_str).collect::<Vec<_>>());
        app.set_layout(Layout {
            tiles: 1,
            columns: 2,
            rows: 2,
        });
        app
    }

    fn store_of(entries: &[(&str, Entry)]) -> Store {
        let mut store = Store::default();
        for (key, entry) in entries {
            *store.entry_mut(key) = entry.clone();
        }
        store
    }

    /// `paths` scanned with `tiles` tiles across and two cards across, with the progress store
    /// `entries`, by key, read before the scan finishes as at startup.
    fn scanned_after_progress(paths: &[&str], tiles: usize, entries: &[(&str, Entry)]) -> App {
        let mut app = App::new(Path::new("/media"), None);
        app.set_layout(Layout {
            tiles,
            columns: 2,
            rows: 2,
        });
        app.set_progress(store_of(entries));
        app.finish_scan(
            paths
                .iter()
                .map(|path| Video::new(Path::new("/media"), PathBuf::from(path), 0))
                .collect(),
        );
        app
    }

    fn played_at(stamp: u64) -> Entry {
        Entry {
            last_played: Some(stamp),
            ..Entry::default()
        }
    }

    /// The key of the second episode of `S`'s second season in `a_then_two_seasons`.
    const SEASON_2_EPISODE_2: &str = "S/Season 2/S - 02.mkv";

    /// Series `A` of one episode, then `S` with two seasons of three episodes each, two cards
    /// across, focused on `A`'s tile. `entries` is the progress store, by key.
    fn a_then_two_seasons(entries: &[(&str, Entry)]) -> App {
        let mut app = scanned(&[
            "/media/A/A - 01.mkv",
            "/media/S/Season 1/S - 01.mkv",
            "/media/S/Season 1/S - 02.mkv",
            "/media/S/Season 1/S - 03.mkv",
            "/media/S/Season 2/S - 01.mkv",
            "/media/S/Season 2/S - 02.mkv",
            "/media/S/Season 2/S - 03.mkv",
        ]);
        app.set_layout(Layout {
            tiles: 1,
            columns: 2,
            rows: 2,
        });
        app.set_progress(store_of(entries));
        app
    }

    /// `a_then_two_seasons` with `S`'s next up at the second episode of its second season.
    fn next_up_in_season_2() -> App {
        let unfinished = Entry {
            position: Some(300),
            last_played: Some(5),
            ..Entry::default()
        };
        a_then_two_seasons(&[(SEASON_2_EPISODE_2, unfinished)])
    }

    /// `a_then_two_seasons` with `S`'s next up at the second episode of its first season, so that
    /// Right in the pills leads away from next up's season.
    fn next_up_in_season_1() -> App {
        let unfinished = Entry {
            position: Some(300),
            last_played: Some(5),
            ..Entry::default()
        };
        a_then_two_seasons(&[("S/Season 1/S - 02.mkv", unfinished)])
    }

    /// Series `A` of one episode, then `S` with two seasons of eight episodes each, two cards
    /// across and two rows, focused on `A`'s tile. `S`'s next up is episode `number` of its second
    /// season.
    fn next_up_in_a_long_season(number: usize) -> App {
        next_up_in_season_2_of(8, number)
    }

    /// Series `A` of one episode, then `S` with two seasons of `episodes` episodes each, two cards
    /// across and two rows, focused on `A`'s tile. `S`'s next up is episode `number` of its second
    /// season.
    fn next_up_in_season_2_of(episodes: usize, number: usize) -> App {
        let mut paths = vec![String::from("/media/A/A - 01.mkv")];
        for season in 1..=2 {
            for episode in 1..=episodes {
                paths.push(format!("/media/S/Season {season}/S - {episode:02}.mkv"));
            }
        }
        let mut app = scanned(&paths.iter().map(String::as_str).collect::<Vec<_>>());
        app.set_layout(Layout {
            tiles: 1,
            columns: 2,
            rows: 2,
        });
        let unfinished = Entry {
            position: Some(300),
            last_played: Some(5),
            ..Entry::default()
        };
        let mut store = Store::default();
        *store.entry_mut(&format!("S/Season 2/S - {number:02}.mkv")) = unfinished;
        app.set_progress(store);
        app
    }

    /// The zone, selected series and season, focused card, first tile and first row.
    pub(in crate::app) type Focus = (
        Option<Zone>,
        Option<usize>,
        Option<usize>,
        Option<usize>,
        usize,
        usize,
    );

    pub(in crate::app) fn focus(app: &App) -> Focus {
        (
            app.zone(),
            app.selected_series(),
            app.selected_season(),
            app.card(),
            app.first_tile(),
            app.first_row(),
        )
    }

    fn handle_all(app: &mut App, actions: &[Action]) {
        for &action in actions {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
        }
    }

    #[test]
    fn finished_scan_focuses_the_first_tile() {
        let app = scanned(&[
            "/media/Gantz/Season 2/Gantz - 01.mkv",
            "/media/Akira.mkv",
            "/media/Gantz/Season 1/Gantz - 01.mkv",
        ]);

        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(0));
        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), None);
        assert_eq!(app.shows().unwrap().series[0].name, "Akira");
    }

    #[test]
    fn finished_scan_focuses_the_tile_of_the_most_recently_played_series() {
        let app = scanned_after_progress(
            &["/media/A.mkv", "/media/B.mkv", "/media/C.mkv"],
            3,
            &[("C.mkv", played_at(5)), ("B.mkv", played_at(9))],
        );

        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.card(), None);
    }

    #[test]
    fn finished_scan_focuses_the_first_series_when_it_was_played_last() {
        let app = scanned_after_progress(
            &[
                "/media/A/Season 1/A - 01.mkv",
                "/media/A/Season 2/A - 01.mkv",
                "/media/B.mkv",
            ],
            3,
            &[
                ("A/Season 2/A - 01.mkv", played_at(9)),
                ("B.mkv", played_at(5)),
            ],
        );

        assert_eq!(app.selected_series(), Some(0));
        assert_eq!(app.selected_season(), Some(1));
    }

    #[test]
    fn finished_scan_selects_the_season_of_next_up_of_the_most_recent_series() {
        let mut app = scanned_after_progress(
            &[
                "/media/A.mkv",
                "/media/S/Season 1/S - 01.mkv",
                "/media/S/Season 1/S - 02.mkv",
                "/media/S/Season 2/S - 01.mkv",
                "/media/S/Season 2/S - 02.mkv",
            ],
            1,
            &[(
                "S/Season 2/S - 02.mkv",
                Entry {
                    position: Some(300),
                    last_played: Some(5),
                    ..Entry::default()
                },
            )],
        );

        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), None);
        handle_all(&mut app, &[Action::Confirm]);
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn finished_scan_scrolls_the_series_row_to_the_most_recently_played_series() {
        let paths: Vec<String> = (0..10).map(|n| format!("/media/S{n:02}.mkv")).collect();
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();

        let app = scanned_after_progress(&paths, 3, &[("S07.mkv", played_at(5))]);

        assert_eq!(app.selected_series(), Some(7));
        assert_eq!(app.first_tile(), 5);
        assert_eq!(app.tiles().iter().filter(|tile| tile.focused).count(), 1);
    }

    #[test]
    fn finished_scan_keeps_the_first_tile_when_no_series_in_the_scan_has_a_last_played_time() {
        let app = scanned_after_progress(
            &["/media/A.mkv", "/media/B.mkv"],
            2,
            &[
                ("Gone.mkv", played_at(9)),
                (
                    "B.mkv",
                    Entry {
                        watched: true,
                        ..Entry::default()
                    },
                ),
            ],
        );

        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(0));
        assert_eq!(app.first_tile(), 0);
    }

    #[test]
    fn startup_selects_next_up_of_a_first_series_without_a_last_played_time() {
        let watched = Entry {
            watched: true,
            ..Entry::default()
        };
        let mut app = scanned_after_progress(
            &[
                "/media/A/Season 1/A - 01.mkv",
                "/media/A/Season 1/A - 02.mkv",
                "/media/A/Season 2/A - 01.mkv",
                "/media/A/Season 2/A - 02.mkv",
                "/media/B.mkv",
            ],
            2,
            &[
                ("A/Season 1/A - 01.mkv", watched.clone()),
                ("A/Season 1/A - 02.mkv", watched),
            ],
        );
        let next_up = app.series_next_up(0).expect("a next up after the marks");

        assert_eq!(next_up.season, 1);
        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(0));
        assert_eq!(app.first_tile(), 0);
        assert_eq!(app.selected_season(), Some(next_up.season));
        handle_all(&mut app, &[Action::Confirm]);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.selected_season(), Some(next_up.season));
        assert_eq!(app.card(), Some(next_up.episode));
    }

    #[test]
    fn finished_scan_of_an_empty_folder_with_progress_focuses_nothing() {
        let app = scanned_after_progress(&[], 3, &[("Gone.mkv", played_at(9))]);

        assert_eq!(app.zone(), None);
        assert_eq!(app.selected_series(), None);
    }

    #[test]
    fn finished_scan_of_an_empty_folder_focuses_nothing() {
        let app = scanned(&[]);

        assert_eq!(app.zone(), None);
        assert_eq!(app.selected_series(), None);
        assert_eq!(app.selected_season(), None);
        assert_eq!(app.card(), None);
    }

    #[test]
    fn scanning_focuses_nothing() {
        let app = App::new(Path::new("/media"), None);

        assert_eq!(app.zone(), None);
        assert_eq!(app.selected_series(), None);
        assert_eq!(app.selected_season(), None);
        assert_eq!(app.card(), None);
    }

    #[test]
    fn right_in_the_series_row_selects_the_next_series() {
        let mut app = library();

        handle_all(&mut app, &[Action::Right]);
        assert_eq!(app.selected_series(), Some(1));

        handle_all(&mut app, &[Action::Right]);
        assert_eq!(app.selected_series(), Some(2));
        assert_eq!(app.zone(), Some(Zone::Series));
    }

    #[test]
    fn left_in_the_series_row_selects_the_previous_series() {
        let mut app = library();

        handle_all(&mut app, &[Action::Right, Action::Right, Action::Left]);

        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.zone(), Some(Zone::Series));
    }

    #[test]
    fn left_on_the_first_tile_does_not_wrap() {
        let mut app = library();

        handle_all(&mut app, &[Action::Left]);

        assert_eq!(app.selected_series(), Some(0));
    }

    #[test]
    fn right_on_the_last_tile_does_not_wrap() {
        let mut app = library();

        handle_all(&mut app, &[Action::Right, Action::Right, Action::Right]);

        assert_eq!(app.selected_series(), Some(2));
    }

    #[test]
    fn a_new_series_starts_on_its_first_season_without_a_card() {
        for action in [Action::Left, Action::Right] {
            let mut app = library();
            app.browse.series = 1;
            app.browse.season = 1;
            app.browse.card = Some(1);

            handle_all(&mut app, &[action]);

            assert_ne!(app.selected_series(), Some(1), "{action:?}");
            assert_eq!(app.selected_season(), Some(0), "{action:?}");
            assert_eq!(app.card(), None, "{action:?}");
        }
    }

    #[test]
    fn a_move_against_the_end_of_the_row_keeps_the_season_and_card() {
        let mut app = library();
        app.browse.season = 1;
        app.browse.card = Some(1);

        handle_all(&mut app, &[Action::Left]);

        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn down_from_a_series_with_several_seasons_focuses_the_pills() {
        let mut app = library();

        handle_all(&mut app, &[Action::Right, Action::Down]);

        assert_eq!(app.zone(), Some(Zone::Seasons));
        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), None);
    }

    #[test]
    fn down_from_a_series_with_one_season_focuses_the_first_card() {
        let mut app = library();

        handle_all(&mut app, &[Action::Down]);

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn down_from_the_series_row_focuses_the_last_focused_card() {
        let mut app = library();
        app.browse.card = Some(1);

        handle_all(&mut app, &[Action::Down]);

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn confirm_in_the_grid_plays_the_focused_card() {
        let mut app = scanned(&["/media/A/A - 02.mkv", "/media/A/A - 01.mkv"]);
        handle_all(&mut app, &[Action::Down]);

        let commands = app.handle(Action::Confirm);

        assert_eq!(
            commands,
            vec![Command::Play(PathBuf::from("/media/A/A - 01.mkv"), None)]
        );
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn moves_and_pages_without_a_zone_have_no_effect() {
        for mut app in [App::new(Path::new("/media"), None), scanned(&[])] {
            app.set_layout(Layout {
                tiles: 3,
                columns: 2,
                rows: 2,
            });
            handle_all(
                &mut app,
                &[
                    Action::Left,
                    Action::Right,
                    Action::Up,
                    Action::Down,
                    Action::MoveUp,
                    Action::MoveDown,
                    Action::MoveLeft,
                    Action::MoveRight,
                    Action::PageUp,
                    Action::PageDown,
                    Action::Confirm,
                ],
            );

            assert_eq!(app.zone(), None);
            assert_eq!(app.card(), None);
            assert_eq!(app.first_tile(), 0);
            assert_eq!(app.first_row(), 0);
            assert_eq!(app.screen(), Screen::Browse);
        }
    }

    #[test]
    fn right_in_the_grid_moves_one_card_along_its_row() {
        let mut app = grid(9, 3, 3);

        handle_all(&mut app, &[Action::Right]);
        assert_eq!(app.card(), Some(1));

        handle_all(&mut app, &[Action::Right]);
        assert_eq!(app.card(), Some(2));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn left_in_the_grid_moves_one_card_along_its_row() {
        let mut app = grid(9, 3, 3);
        app.browse.card = Some(5);

        handle_all(&mut app, &[Action::Left]);
        assert_eq!(app.card(), Some(4));

        handle_all(&mut app, &[Action::Left]);
        assert_eq!(app.card(), Some(3));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn right_on_the_last_card_of_a_row_moves_across_rows() {
        let mut app = grid(9, 3, 3);
        app.browse.card = Some(2);

        handle_all(&mut app, &[Action::Right]);
        assert_eq!(app.card(), Some(3));

        handle_all(&mut app, &[Action::Right; 3]);
        assert_eq!(app.card(), Some(6));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn right_into_a_shorter_last_row_moves_across_rows() {
        let mut app = grid(7, 3, 3);
        app.browse.card = Some(5);

        handle_all(&mut app, &[Action::Right]);

        assert_eq!(app.card(), Some(6));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn left_on_the_first_card_of_a_row_moves_across_rows() {
        let mut app = grid(9, 3, 3);
        app.browse.card = Some(6);

        handle_all(&mut app, &[Action::Left]);
        assert_eq!(app.card(), Some(5));

        handle_all(&mut app, &[Action::Left; 3]);
        assert_eq!(app.card(), Some(2));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn left_on_the_grids_first_card_stays_in_the_grid_across_rows() {
        let mut app = seasons(2, 6);
        handle_all(&mut app, &[Action::Down, Action::Down]);
        let before = focus(&app);
        assert_eq!((before.0, before.3), (Some(Zone::Grid), Some(0)));

        handle_all(&mut app, &[Action::Left]);

        assert_eq!(focus(&app), before);
    }

    #[test]
    fn right_on_the_grids_last_card_does_not_wrap_across_rows() {
        let mut app = grid(9, 3, 3);
        app.browse.card = Some(8);

        handle_all(&mut app, &[Action::Right]);

        assert_eq!(app.card(), Some(8));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn a_season_of_one_row_stops_at_its_ends_across_rows() {
        let mut app = grid(3, 3, 3);

        handle_all(&mut app, &[Action::Right; 4]);
        assert_eq!(app.card(), Some(2));

        handle_all(&mut app, &[Action::Left; 4]);
        assert_eq!(app.card(), Some(0));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn held_stick_walks_across_rows() {
        let mut app = grid(7, 3, 3);

        let mut cards = Vec::new();
        for _ in 0..9 {
            handle_all(&mut app, &[Action::MoveRight]);
            cards.push(app.card());
        }

        let walked: Vec<_> = [1, 2, 3, 4, 5, 6, 6, 6, 6].map(Some).into();
        assert_eq!(cards, walked);

        handle_all(&mut app, &[Action::MoveLeft; 9]);
        assert_eq!(app.card(), Some(0));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn scrolls_to_the_card_across_rows() {
        let mut app = grid(12, 2, 2);
        app.browse.card = Some(3);

        handle_all(&mut app, &[Action::Right]);
        assert_eq!((app.card(), app.first_row()), (Some(4), 1));

        handle_all(&mut app, &[Action::Left]);
        assert_eq!((app.card(), app.first_row()), (Some(3), 1));

        handle_all(&mut app, &[Action::Left, Action::Left]);
        assert_eq!((app.card(), app.first_row()), (Some(1), 0));
    }

    #[test]
    fn right_on_the_last_card_of_a_shorter_row_has_no_effect() {
        let mut app = grid(7, 3, 3);
        app.browse.card = Some(6);

        handle_all(&mut app, &[Action::Right]);

        assert_eq!(app.card(), Some(6));
    }

    #[test]
    fn down_in_the_grid_moves_one_row_in_the_same_column() {
        let mut app = grid(9, 3, 3);
        app.browse.card = Some(1);

        handle_all(&mut app, &[Action::Down]);
        assert_eq!(app.card(), Some(4));

        handle_all(&mut app, &[Action::Down]);
        assert_eq!(app.card(), Some(7));
    }

    #[test]
    fn up_in_the_grid_moves_one_row_in_the_same_column() {
        let mut app = grid(9, 3, 3);
        app.browse.card = Some(8);

        handle_all(&mut app, &[Action::Up]);
        assert_eq!(app.card(), Some(5));

        handle_all(&mut app, &[Action::Up]);
        assert_eq!(app.card(), Some(2));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn down_on_the_last_row_has_no_effect() {
        let mut app = grid(9, 3, 3);
        app.browse.card = Some(7);

        handle_all(&mut app, &[Action::Down]);

        assert_eq!(app.card(), Some(7));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn down_to_a_shorter_row_takes_its_last_card() {
        let mut app = grid(7, 3, 3);
        app.browse.card = Some(5);

        handle_all(&mut app, &[Action::Down]);
        assert_eq!(app.card(), Some(6));

        handle_all(&mut app, &[Action::Up]);
        assert_eq!(app.card(), Some(3));
    }

    #[test]
    fn stick_moves_act_as_the_dpad_in_the_grid() {
        let mut app = grid(9, 3, 3);

        handle_all(&mut app, &[Action::MoveRight]);
        assert_eq!(app.card(), Some(1));

        handle_all(&mut app, &[Action::MoveDown, Action::MoveDown]);
        assert_eq!(app.card(), Some(7));

        handle_all(&mut app, &[Action::MoveLeft]);
        assert_eq!(app.card(), Some(6));

        handle_all(&mut app, &[Action::MoveUp]);
        assert_eq!(app.card(), Some(3));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn stick_moves_act_as_the_dpad_in_the_series_row() {
        let mut app = library();

        handle_all(&mut app, &[Action::MoveRight, Action::MoveRight]);
        assert_eq!(app.selected_series(), Some(2));

        handle_all(&mut app, &[Action::MoveLeft]);
        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.zone(), Some(Zone::Series));

        let before = focus(&app);
        handle_all(&mut app, &[Action::MoveUp]);
        assert_eq!(focus(&app), before);

        handle_all(&mut app, &[Action::MoveDown]);
        assert_eq!(app.zone(), Some(Zone::Seasons));
    }

    #[test]
    fn stick_moves_act_as_the_dpad_in_the_pills() {
        let mut app = seasons(2, 6);
        handle_all(&mut app, &[Action::Down]);

        handle_all(&mut app, &[Action::MoveRight]);
        assert_eq!(app.selected_season(), Some(1));

        handle_all(&mut app, &[Action::MoveLeft]);
        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.zone(), Some(Zone::Seasons));

        handle_all(&mut app, &[Action::MoveDown]);
        assert_eq!(app.zone(), Some(Zone::Grid));

        handle_all(&mut app, &[Action::MoveUp, Action::MoveUp]);
        assert_eq!(app.zone(), Some(Zone::Series));
    }

    #[test]
    fn stick_down_in_the_series_row_enters_the_grid() {
        let mut app = library();

        handle_all(&mut app, &[Action::MoveDown]);

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn down_past_the_last_visible_row_scrolls_the_grid() {
        let mut app = grid(12, 2, 2);

        handle_all(&mut app, &[Action::Down]);
        assert_eq!(app.first_row(), 0);

        handle_all(&mut app, &[Action::Down]);
        assert_eq!(app.card(), Some(4));
        assert_eq!(app.first_row(), 1);

        handle_all(&mut app, &[Action::Down, Action::Down]);
        assert_eq!(app.card(), Some(8));
        assert_eq!(app.first_row(), 3);
    }

    #[test]
    fn up_above_the_first_visible_row_scrolls_the_grid_back() {
        let mut app = grid(12, 2, 2);
        handle_all(&mut app, &[Action::Down, Action::Down, Action::Down]);
        assert_eq!(app.first_row(), 2);

        handle_all(&mut app, &[Action::Up]);
        assert_eq!(app.first_row(), 2);

        handle_all(&mut app, &[Action::Up]);
        assert_eq!(app.card(), Some(2));
        assert_eq!(app.first_row(), 1);
    }

    #[test]
    fn right_past_the_last_visible_tile_scrolls_the_series_row() {
        let mut app = series_row(6, 3);

        handle_all(&mut app, &[Action::Right, Action::Right]);
        assert_eq!(app.first_tile(), 0);

        handle_all(&mut app, &[Action::Right]);
        assert_eq!(app.selected_series(), Some(3));
        assert_eq!(app.first_tile(), 1);
    }

    #[test]
    fn left_before_the_first_visible_tile_scrolls_the_series_row_back() {
        let mut app = series_row(6, 3);
        handle_all(&mut app, &[Action::Right; 5]);
        assert_eq!(app.first_tile(), 3);

        handle_all(&mut app, &[Action::Left, Action::Left]);
        assert_eq!(app.first_tile(), 3);

        handle_all(&mut app, &[Action::Left]);
        assert_eq!(app.selected_series(), Some(2));
        assert_eq!(app.first_tile(), 2);
    }

    #[test]
    fn a_new_series_shows_its_grid_from_the_top() {
        let mut app = library();
        app.browse.first_row = 1;

        handle_all(&mut app, &[Action::Right]);

        assert_eq!(app.first_row(), 0);
    }

    #[test]
    fn end_of_an_episode_scrolls_the_next_card_into_view() {
        let mut app = grid(6, 2, 1);
        app.browse.card = Some(1);
        let _ = app.handle(Action::Confirm);

        let _ = app.playback_ended();

        assert_eq!(app.card(), Some(2));
        assert_eq!(app.first_row(), 1);
    }

    #[test]
    fn set_layout_keeps_the_focused_card_visible() {
        let mut app = grid(12, 2, 4);
        handle_all(&mut app, &[Action::Down; 3]);
        assert_eq!((app.card(), app.first_row()), (Some(6), 0));

        app.set_layout(Layout {
            tiles: 1,
            columns: 2,
            rows: 2,
        });
        assert_eq!(app.first_row(), 2);

        app.set_layout(Layout {
            tiles: 1,
            columns: 4,
            rows: 1,
        });
        assert_eq!(app.card(), Some(6));
        assert_eq!(app.first_row(), 1);
    }

    #[test]
    fn set_layout_keeps_the_last_page_full() {
        let mut app = grid(12, 2, 2);
        handle_all(&mut app, &[Action::Down; 5]);
        assert_eq!((app.card(), app.first_row()), (Some(10), 4));

        app.set_layout(Layout {
            tiles: 1,
            columns: 2,
            rows: 4,
        });

        assert_eq!(app.first_row(), 2);
    }

    #[test]
    fn set_layout_keeps_the_selected_tile_visible() {
        let mut app = series_row(8, 4);
        handle_all(&mut app, &[Action::Right; 6]);
        assert_eq!(app.first_tile(), 3);

        app.set_layout(Layout {
            tiles: 2,
            columns: 1,
            rows: 1,
        });
        assert_eq!(app.first_tile(), 5);

        app.set_layout(Layout {
            tiles: 6,
            columns: 1,
            rows: 1,
        });
        assert_eq!(app.selected_series(), Some(6));
        assert_eq!(app.first_tile(), 2);
    }

    #[test]
    fn set_layout_keeps_each_count_at_least_one() {
        let mut app = grid(3, 2, 2);
        app.set_layout(Layout {
            tiles: 0,
            columns: 0,
            rows: 0,
        });

        handle_all(&mut app, &[Action::Down]);
        assert_eq!(app.card(), Some(1));
        assert_eq!(app.first_row(), 1);

        handle_all(&mut app, &[Action::Right]);
        assert_eq!(app.card(), Some(2));
        assert_eq!(app.first_row(), 2);
    }

    #[test]
    fn up_in_the_series_row_has_no_effect() {
        let mut app = library();
        handle_all(&mut app, &[Action::Right]);
        let before = focus(&app);

        handle_all(&mut app, &[Action::Up, Action::MoveUp]);

        assert_eq!(focus(&app), before);
        assert_eq!(app.zone(), Some(Zone::Series));
    }

    #[test]
    fn right_in_the_pills_selects_the_next_season() {
        let mut app = seasons(3, 1);
        handle_all(&mut app, &[Action::Down, Action::Right]);
        assert_eq!(app.selected_season(), Some(1));

        handle_all(&mut app, &[Action::Right]);
        assert_eq!(app.selected_season(), Some(2));
        assert_eq!(app.zone(), Some(Zone::Seasons));
        assert_eq!(app.selected_series(), Some(0));
    }

    #[test]
    fn left_in_the_pills_selects_the_previous_season() {
        let mut app = seasons(3, 1);
        handle_all(
            &mut app,
            &[Action::Down, Action::Right, Action::Right, Action::Left],
        );

        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.zone(), Some(Zone::Seasons));
    }

    #[test]
    fn left_on_the_first_pill_does_not_wrap() {
        let mut app = seasons(3, 1);

        handle_all(&mut app, &[Action::Down, Action::Left]);

        assert_eq!(app.selected_season(), Some(0));
    }

    #[test]
    fn right_on_the_last_pill_does_not_wrap() {
        let mut app = seasons(3, 1);

        handle_all(
            &mut app,
            &[Action::Down, Action::Right, Action::Right, Action::Right],
        );

        assert_eq!(app.selected_season(), Some(2));
    }

    #[test]
    fn a_new_season_shows_its_grid_from_the_top_without_a_card() {
        for (action, season) in [(Action::Left, 0), (Action::Right, 2)] {
            let mut app = seasons(3, 6);
            handle_all(&mut app, &[Action::Down]);
            app.browse.season = 1;
            app.browse.card = Some(5);
            app.browse.first_row = 1;

            handle_all(&mut app, &[action]);

            assert_eq!(app.selected_season(), Some(season), "{action:?}");
            assert_eq!(app.card(), None, "{action:?}");
            assert_eq!(app.first_row(), 0, "{action:?}");
        }
    }

    #[test]
    fn a_move_against_the_end_of_the_pills_keeps_the_card() {
        let mut app = seasons(2, 6);
        handle_all(&mut app, &[Action::Down]);
        app.browse.card = Some(5);
        app.browse.first_row = 1;

        handle_all(&mut app, &[Action::Left]);

        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), Some(5));
        assert_eq!(app.first_row(), 1);
    }

    #[test]
    fn down_in_the_pills_enters_the_grid_of_the_selected_season() {
        let mut app = seasons(2, 3);

        handle_all(&mut app, &[Action::Down, Action::Right, Action::Down]);

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn up_in_the_pills_focuses_the_selected_tile() {
        let mut app = seasons(2, 3);

        handle_all(&mut app, &[Action::Down, Action::Right, Action::Up]);

        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_season(), Some(1));
    }

    #[test]
    fn down_from_the_series_row_focuses_the_selected_pill() {
        let mut app = seasons(2, 3);
        handle_all(&mut app, &[Action::Down, Action::Right, Action::Up]);

        handle_all(&mut app, &[Action::Down]);

        assert_eq!(app.zone(), Some(Zone::Seasons));
        assert_eq!(app.selected_season(), Some(1));
    }

    #[test]
    fn up_from_the_grids_top_row_focuses_the_selected_pill() {
        let mut app = seasons(2, 6);
        handle_all(
            &mut app,
            &[Action::Down, Action::Right, Action::Down, Action::Right],
        );
        assert_eq!(app.card(), Some(1));

        handle_all(&mut app, &[Action::Up]);

        assert_eq!(app.zone(), Some(Zone::Seasons));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn up_from_the_grids_top_row_without_pills_focuses_the_selected_tile() {
        let mut app = grid(6, 2, 2);
        handle_all(&mut app, &[Action::Right]);

        handle_all(&mut app, &[Action::Up]);

        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(0));
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn up_from_a_lower_grid_row_stays_in_the_grid() {
        let mut app = seasons(2, 6);
        handle_all(&mut app, &[Action::Down, Action::Down, Action::Down]);
        assert_eq!(app.card(), Some(2));

        handle_all(&mut app, &[Action::Up]);

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn confirm_on_a_tile_enters_the_grid() {
        for mut app in [library(), seasons(2, 3)] {
            assert_eq!(app.handle(Action::Confirm), Vec::new());

            assert_eq!(app.zone(), Some(Zone::Grid));
            assert_eq!(app.selected_season(), Some(0));
            assert_eq!(app.card(), Some(0));
            assert_eq!(app.screen(), Screen::Browse);
        }
    }

    #[test]
    fn confirm_on_a_pill_enters_the_grid_of_the_selected_season() {
        let mut app = seasons(2, 3);
        handle_all(&mut app, &[Action::Down, Action::Right]);

        assert_eq!(app.handle(Action::Confirm), Vec::new());

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(0));
        assert_eq!(app.screen(), Screen::Browse);
    }

    #[test]
    fn entering_the_grid_focuses_the_last_focused_card() {
        let ways_in: [&[Action]; 3] = [
            &[Action::Confirm],
            &[Action::Down, Action::Confirm],
            &[Action::Down, Action::Down],
        ];
        for way_in in ways_in {
            let mut app = seasons(2, 6);
            handle_all(
                &mut app,
                &[Action::Down, Action::Down, Action::Right, Action::Down],
            );
            assert_eq!(app.card(), Some(3));
            handle_all(&mut app, &[Action::Back]);

            handle_all(&mut app, way_in);

            assert_eq!(app.zone(), Some(Zone::Grid), "{way_in:?}");
            assert_eq!(app.card(), Some(3), "{way_in:?}");
        }
    }

    #[test]
    fn a_series_with_a_next_up_is_selected_on_its_season_without_a_card() {
        let mut app = next_up_in_season_2();

        handle_all(&mut app, &[Action::Right]);

        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), None);
        assert_eq!(app.zone(), Some(Zone::Series));
    }

    #[test]
    fn a_series_without_a_next_up_is_selected_on_its_first_season() {
        let watched_a = Entry {
            watched: true,
            last_played: Some(5),
            ..Entry::default()
        };
        let mut app = a_then_two_seasons(&[("A/A - 01.mkv", watched_a)]);

        handle_all(&mut app, &[Action::Right, Action::Down, Action::Down]);

        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn confirm_and_down_through_the_pills_focus_next_up_in_a_later_season() {
        let ways_in: [&[Action]; 3] = [
            &[Action::Confirm],
            &[Action::Down, Action::Confirm],
            &[Action::Down, Action::Down],
        ];
        for way_in in ways_in {
            let mut app = next_up_in_season_2();
            handle_all(&mut app, &[Action::Right]);

            handle_all(&mut app, way_in);

            assert_eq!(app.zone(), Some(Zone::Grid), "{way_in:?}");
            assert_eq!(app.selected_season(), Some(1), "{way_in:?}");
            assert_eq!(app.card(), Some(1), "{way_in:?}");
        }
    }

    #[test]
    fn down_from_a_series_with_one_season_focuses_next_up() {
        let watched = Entry {
            watched: true,
            last_played: Some(5),
            ..Entry::default()
        };
        let mut app = scanned(&[
            "/media/A/A - 01.mkv",
            "/media/B/B - 01.mkv",
            "/media/B/B - 02.mkv",
            "/media/B/B - 03.mkv",
        ]);
        let mut store = Store::default();
        *store.entry_mut("B/B - 01.mkv") = watched;
        app.set_progress(store);

        handle_all(&mut app, &[Action::Right, Action::Down]);

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn a_tap_on_a_tile_selects_the_season_of_next_up() {
        let mut app = next_up_in_season_2();

        handle_all(&mut app, &[Action::TapTile(1)]);

        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.zone(), Some(Zone::Series));
        handle_all(&mut app, &[Action::Confirm]);
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn a_tile_drag_that_selects_a_series_selects_the_season_of_next_up() {
        let mut app = next_up_in_season_2();
        handle_all(&mut app, &[Action::ScrollTiles(1), Action::TilesDragEnded]);

        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.selected_season(), Some(1));
    }

    #[test]
    fn a_page_to_a_series_selects_the_season_of_next_up() {
        let mut app = next_up_in_season_2();

        handle_all(&mut app, &[Action::PageDown]);

        assert_eq!(app.selected_series(), Some(1));
        assert_eq!(app.selected_season(), Some(1));
    }

    #[test]
    fn entering_another_season_does_not_focus_next_up() {
        let mut app = next_up_in_season_2();
        handle_all(&mut app, &[Action::Right, Action::Down, Action::Left]);
        assert_eq!(app.selected_season(), Some(0));

        handle_all(&mut app, &[Action::Down]);

        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn entering_another_season_outside_movies_does_not_focus_its_last_played_episode() {
        let watched = Entry {
            watched: true,
            ..played_at(5)
        };
        let unfinished = Entry {
            position: Some(300),
            ..played_at(9)
        };
        let mut app = a_then_two_seasons(&[
            ("S/Season 1/S - 03.mkv", watched),
            (SEASON_2_EPISODE_2, unfinished),
        ]);
        handle_all(&mut app, &[Action::Right, Action::Down, Action::Left]);
        assert_eq!(app.selected_season(), Some(0));

        handle_all(&mut app, &[Action::Down]);

        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn next_up_waits_for_the_first_card_focus_only() {
        let mut app = next_up_in_season_2();
        handle_all(&mut app, &[Action::Right, Action::Down, Action::Left]);
        handle_all(&mut app, &[Action::Down, Action::Up, Action::Right]);
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), None);

        handle_all(&mut app, &[Action::Down]);

        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn a_tapped_card_ends_the_wait_for_next_up() {
        let mut app = next_up_in_season_2();
        handle_all(&mut app, &[Action::Right, Action::Down, Action::Left]);
        let _ = app.handle(Action::TapCard(0, 0));
        let _ = app.handle(Action::Back);
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.card(), Some(0));

        handle_all(&mut app, &[Action::Up, Action::Right, Action::Down]);

        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(0));
    }

    /// Series `A` of one episode, then `Movies` of six films, cards 0 to 5 in title order.
    const A_THEN_MOVIES: [&str; 7] = [
        "/media/A/A - 01.mkv",
        "/media/Movies/Akira (1988).mkv",
        "/media/Movies/Amélie (2001).mkv",
        "/media/Movies/Paprika (2006).mkv",
        "/media/Movies/Perfect Blue (1997).mkv",
        "/media/Movies/Spirited Away (2001).mkv",
        "/media/Movies/Tokyo Godfathers (2003).mkv",
    ];

    /// `A_THEN_MOVIES` with two tiles across, two cards across and two rows, focused on `A`'s
    /// tile, played after every film. Akira is watched, Paprika unfinished and Tokyo Godfathers
    /// last played.
    fn a_then_movies() -> App {
        let store = [
            ("A/A - 01.mkv", played_at(100)),
            (
                "Movies/Akira (1988).mkv",
                Entry {
                    watched: true,
                    ..played_at(3)
                },
            ),
            (
                "Movies/Paprika (2006).mkv",
                Entry {
                    position: Some(600),
                    duration: Some(5_400),
                    ..played_at(5)
                },
            ),
            ("Movies/Tokyo Godfathers (2003).mkv", played_at(9)),
        ];
        let app = scanned_after_progress(&A_THEN_MOVIES, 2, &store);
        assert_eq!(app.selected_series(), Some(0));
        app
    }

    #[test]
    fn entering_the_movies_grid_focuses_the_last_played_film() {
        let ways_in: [&[Action]; 3] = [
            &[Action::Right, Action::Down],
            &[Action::Right, Action::Confirm],
            &[Action::TapTile(1), Action::Confirm],
        ];
        for way_in in ways_in {
            let mut app = a_then_movies();

            handle_all(&mut app, way_in);

            assert_eq!(app.selected_series(), Some(1), "{way_in:?}");
            assert_eq!(app.zone(), Some(Zone::Grid), "{way_in:?}");
            assert_eq!(app.card(), Some(5), "{way_in:?}");
            assert_eq!(app.first_row(), 1, "{way_in:?}");
            let focused = app.progress_of(app.focused_video().unwrap());
            assert_eq!(focused.unwrap().last_played, Some(9), "{way_in:?}");
        }
    }

    #[test]
    fn entering_the_movies_grid_without_a_last_played_film_focuses_its_first_card() {
        let marked = Entry {
            watched: true,
            ..Entry::default()
        };
        let mut app =
            scanned_after_progress(&A_THEN_MOVIES, 2, &[("Movies/Paprika (2006).mkv", marked)]);

        handle_all(&mut app, &[Action::Right, Action::Down]);

        assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(0)));
    }

    #[test]
    fn the_movies_grid_waits_for_the_last_played_film_only_until_a_card_has_focus() {
        let mut app = a_then_movies();
        handle_all(&mut app, &[Action::Right, Action::Down, Action::Left]);
        assert_eq!(app.card(), Some(4));

        handle_all(&mut app, &[Action::Back, Action::Down]);
        assert_eq!(app.card(), Some(4));

        handle_all(
            &mut app,
            &[Action::Back, Action::Left, Action::Right, Action::Down],
        );
        assert_eq!(app.card(), Some(5));
    }

    #[test]
    fn startup_on_movies_enters_its_grid_on_the_last_played_film() {
        let mut app = scanned_after_progress(
            &A_THEN_MOVIES,
            2,
            &[
                ("A/A - 01.mkv", played_at(1)),
                ("Movies/Amélie (2001).mkv", played_at(7)),
            ],
        );
        assert_eq!(app.selected_series(), Some(1));

        handle_all(&mut app, &[Action::Down]);

        assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(1)));
    }

    /// Series `A` of one episode, then `Movies` with the seasons `Anime` and `Drama`, focused on
    /// `A`'s tile. Each season's last-played film is its second card: Paprika, played at 9, and
    /// Léon, played at 4.
    fn a_then_movies_in_two_seasons() -> App {
        scanned_after_progress(
            &[
                "/media/A/A - 01.mkv",
                "/media/Movies/Anime/Akira (1988).mkv",
                "/media/Movies/Anime/Paprika (2006).mkv",
                "/media/Movies/Drama/Amélie (2001).mkv",
                "/media/Movies/Drama/Léon (1994).mkv",
                "/media/Movies/Drama/Stalker (1979).mkv",
            ],
            2,
            &[
                ("A/A - 01.mkv", played_at(100)),
                ("Movies/Anime/Paprika (2006).mkv", played_at(9)),
                ("Movies/Drama/Léon (1994).mkv", played_at(4)),
            ],
        )
    }

    #[test]
    fn entering_a_season_of_movies_focuses_that_season_s_last_played_film() {
        let ways_in: [(&[Action], usize, u64); 2] = [
            (&[Action::Right, Action::Confirm], 0, 9),
            (
                &[Action::Right, Action::Down, Action::Right, Action::Down],
                1,
                4,
            ),
        ];
        for (way_in, season, stamp) in ways_in {
            let mut app = a_then_movies_in_two_seasons();

            handle_all(&mut app, way_in);

            assert_eq!(app.selected_season(), Some(season), "{way_in:?}");
            assert_eq!(app.card(), Some(1), "{way_in:?}");
            let focused = app.progress_of(app.focused_video().unwrap());
            assert_eq!(focused.unwrap().last_played, Some(stamp), "{way_in:?}");
        }
    }

    #[test]
    fn a_focused_film_ends_the_wait_for_the_last_played_film_in_every_season() {
        let mut app = a_then_movies_in_two_seasons();
        handle_all(&mut app, &[Action::Right, Action::Confirm]);
        assert_eq!((app.selected_season(), app.card()), (Some(0), Some(1)));

        handle_all(&mut app, &[Action::Up, Action::Right, Action::Down]);

        assert_eq!((app.selected_season(), app.card()), (Some(1), Some(0)));
    }

    #[test]
    fn a_folder_named_movies_in_lower_case_enters_on_its_last_played_film() {
        let mut app = scanned_after_progress(
            &[
                "/media/A/A - 01.mkv",
                "/media/movies/Akira (1988).mkv",
                "/media/movies/Paprika (2006).mkv",
            ],
            2,
            &[
                ("A/A - 01.mkv", played_at(100)),
                ("movies/Akira (1988).mkv", played_at(5)),
                ("movies/Paprika (2006).mkv", played_at(9)),
            ],
        );
        assert_eq!(app.tiles()[1].meta, "2 episodes");

        handle_all(&mut app, &[Action::Right, Action::Down]);

        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn a_mark_in_movies_changes_only_its_film_and_keeps_its_focus() {
        let mut app = a_then_movies();
        app.set_wall_clock(5_000);
        handle_all(&mut app, &[Action::Right, Action::Down, Action::Left]);
        let before = app.progress_snapshot();
        let focus_before = focus(&app);

        assert_eq!(
            app.handle(Action::ToggleWatched),
            [
                Command::SaveProgress,
                Command::ProgressMarked(Mark::Watched)
            ]
        );

        let after = app.progress_snapshot();
        let marked = after.get("Movies/Spirited Away (2001).mkv").unwrap();
        assert!(marked.watched);
        assert_eq!(marked.last_played, Some(5_000));
        for key in [
            "A/A - 01.mkv",
            "Movies/Akira (1988).mkv",
            "Movies/Paprika (2006).mkv",
            "Movies/Tokyo Godfathers (2003).mkv",
        ] {
            assert_eq!(after.get(key), before.get(key), "{key}");
        }
        assert_eq!(after.len(), before.len() + 1);
        assert_eq!(focus(&app), focus_before);
        assert_eq!(app.series_next_up(1), None);
        handle_all(&mut app, &[Action::Back]);
        let tile = app.tiles().remove(1);
        assert_eq!((tile.meta.as_str(), tile.watched), ("6 episodes", false));
    }

    #[test]
    fn selecting_a_series_puts_next_up_s_row_on_top_of_its_grid() {
        let ways: [&[Action]; 4] = [
            &[Action::Right],
            &[Action::PageDown],
            &[Action::TapTile(1)],
            &[Action::ScrollTiles(1), Action::TilesDragEnded],
        ];
        for way in ways {
            let mut app = next_up_in_a_long_season(6);

            handle_all(&mut app, way);

            assert_eq!(app.selected_season(), Some(1), "{way:?}");
            assert_eq!(app.card(), None, "{way:?}");
            assert_eq!(app.first_row(), 2, "{way:?}");
        }
    }

    #[test]
    fn set_layout_keeps_next_up_s_row_on_top() {
        let mut app = next_up_in_a_long_season(6);
        handle_all(&mut app, &[Action::TapTile(1)]);

        app.set_layout(Layout {
            tiles: 1,
            columns: 2,
            rows: 3,
        });
        assert_eq!(app.first_row(), 2);

        app.set_layout(Layout {
            tiles: 1,
            columns: 3,
            rows: 3,
        });
        assert_eq!(app.first_row(), 1);
    }

    #[test]
    fn entering_the_grid_keeps_next_up_s_row_on_top() {
        let mut app = next_up_in_a_long_season(6);
        handle_all(&mut app, &[Action::TapTile(1), Action::Confirm]);

        assert_eq!(app.card(), Some(5));
        assert_eq!(app.first_row(), 2);
    }

    #[test]
    fn entering_the_grid_near_a_season_s_end_shows_its_last_rows() {
        let mut app = next_up_in_a_long_season(8);
        handle_all(&mut app, &[Action::TapTile(1)]);
        assert_eq!(app.first_row(), 3);

        handle_all(&mut app, &[Action::Confirm]);

        assert_eq!(app.card(), Some(7));
        assert_eq!(app.first_row(), 2);
    }

    #[test]
    fn a_pill_move_to_another_season_shows_its_grid_from_the_top() {
        let mut app = next_up_in_a_long_season(6);
        handle_all(&mut app, &[Action::TapTile(1), Action::Down]);
        assert_eq!(app.zone(), Some(Zone::Seasons));
        assert_eq!(app.first_row(), 2);

        handle_all(&mut app, &[Action::Left]);

        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.first_row(), 0);
    }

    #[test]
    fn a_pill_move_back_to_next_up_s_season_puts_its_row_on_top() {
        let mut app = next_up_in_a_long_season(6);
        handle_all(&mut app, &[Action::TapTile(1), Action::Down, Action::Left]);
        assert_eq!(app.first_row(), 0);

        handle_all(&mut app, &[Action::Right]);

        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.first_row(), 2);
    }

    #[test]
    fn a_pill_tap_selects_a_season_and_shows_its_grid_from_next_up_or_the_top() {
        let mut app = next_up_in_a_long_season(6);
        handle_all(&mut app, &[Action::TapTile(1)]);

        handle_all(&mut app, &[Action::TapSeason(0)]);
        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.first_row(), 0);

        handle_all(&mut app, &[Action::TapSeason(1)]);
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.first_row(), 2);
    }

    #[test]
    fn a_tap_on_the_selected_pill_keeps_a_dragged_grid() {
        let mut app = next_up_in_a_long_season(6);
        handle_all(&mut app, &[Action::TapTile(1), Action::ScrollGrid(-1)]);
        assert_eq!(app.first_row(), 1);

        handle_all(&mut app, &[Action::TapSeason(1)]);

        assert_eq!(app.first_row(), 1);
    }

    #[test]
    fn selecting_the_selected_series_again_keeps_its_season() {
        let mut app = next_up_in_season_2();
        handle_all(&mut app, &[Action::Right, Action::Down, Action::Left]);
        handle_all(&mut app, &[Action::Up]);
        assert_eq!(app.selected_season(), Some(0));

        handle_all(&mut app, &[Action::TapTile(0), Action::Confirm]);

        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn back_in_the_pills_focuses_the_selected_tile() {
        let mut app = seasons(2, 3);
        handle_all(&mut app, &[Action::Down, Action::Right]);

        assert_eq!(app.handle(Action::Back), Vec::new());

        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(0));
        assert_eq!(app.selected_season(), Some(1));
    }

    #[test]
    fn back_in_the_grid_focuses_the_selected_tile() {
        let mut app = seasons(2, 6);
        handle_all(
            &mut app,
            &[Action::Down, Action::Right, Action::Down, Action::Down],
        );
        assert_eq!(app.card(), Some(2));

        assert_eq!(app.handle(Action::Back), Vec::new());

        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(2));
        assert_eq!(app.screen(), Screen::Browse);
    }

    /// The actions that take the focus from the pills or the grid back to the series tile
    /// (`specs/020-back-to-next-up.md`, Terms): `Back`, which B, Esc and Backspace give, and a
    /// tap on the selected series' name.
    const BACK_TO_THE_TILE: [Action; 2] = [Action::Back, Action::TapSeriesName];

    #[test]
    fn back_from_another_season_s_grid_leads_a_and_down_to_next_up() {
        let ways_in: [&[Action]; 3] = [
            &[Action::Confirm],
            &[Action::Down, Action::Confirm],
            &[Action::Down, Action::Down],
        ];
        for back in BACK_TO_THE_TILE {
            for way_in in ways_in {
                let mut app = next_up_in_season_1();
                handle_all(
                    &mut app,
                    &[
                        Action::Right,
                        Action::Confirm,
                        back,
                        Action::Down,
                        Action::Right,
                    ],
                );
                handle_all(&mut app, &[Action::Confirm]);
                assert_eq!(
                    (app.selected_season(), app.card()),
                    (Some(1), Some(0)),
                    "{back:?}"
                );

                handle_all(&mut app, &[back]);
                handle_all(&mut app, way_in);

                let at = format!("{back:?}, then {way_in:?}");
                assert_eq!(app.zone(), Some(Zone::Grid), "{at}");
                assert_eq!(app.selected_season(), Some(0), "{at}");
                assert_eq!(app.card(), Some(1), "{at}");
            }
        }
    }

    #[test]
    fn back_in_the_pills_on_another_season_selects_next_up_s_season_again() {
        for back in BACK_TO_THE_TILE {
            let mut app = next_up_in_season_1();
            handle_all(&mut app, &[Action::Right, Action::Down, Action::Right]);
            assert_eq!(app.selected_season(), Some(1), "{back:?}");

            assert_eq!(app.handle(back), Vec::new(), "{back:?}");

            assert_eq!(app.zone(), Some(Zone::Series), "{back:?}");
            assert_eq!(app.selected_season(), Some(0), "{back:?}");
            assert_eq!(app.card(), None, "{back:?}");
            assert_eq!(app.quit_dialog(), None, "{back:?}");
            handle_all(&mut app, &[Action::Confirm]);
            assert_eq!(app.card(), Some(1), "{back:?}");
        }
    }

    #[test]
    fn back_after_moving_away_from_next_up_in_its_season_leads_a_to_next_up() {
        for back in BACK_TO_THE_TILE {
            let mut app = next_up_in_a_long_season(3);
            handle_all(
                &mut app,
                &[Action::Right, Action::Confirm, Action::Down, Action::Down],
            );
            assert_eq!(
                (app.selected_season(), app.card(), app.first_row()),
                (Some(1), Some(6), 2),
                "{back:?}"
            );

            handle_all(&mut app, &[back]);

            assert_eq!(app.zone(), Some(Zone::Series), "{back:?}");
            assert_eq!(app.card(), None, "{back:?}");
            assert_eq!(app.first_row(), 1, "{back:?}");
            handle_all(&mut app, &[Action::Confirm]);
            assert_eq!(
                (app.selected_season(), app.card(), app.first_row()),
                (Some(1), Some(2), 1),
                "{back:?}"
            );
        }
    }

    #[test]
    fn back_on_next_up_s_card_forgets_it_and_puts_next_up_s_row_on_top() {
        // Next up on the grid's top row, and next up near its season's end, where entering the
        // grid shows the season's last rows.
        for (number, row_in_grid, row_after) in [(3, 1, 1), (8, 2, 3)] {
            for back in BACK_TO_THE_TILE {
                let at = format!("{back:?} on episode {number}");
                let mut app = next_up_in_a_long_season(number);
                handle_all(&mut app, &[Action::Right, Action::Confirm]);
                assert_eq!(app.card(), Some(number - 1), "{at}");
                assert_eq!(app.first_row(), row_in_grid, "{at}");

                handle_all(&mut app, &[back]);

                assert_eq!(app.zone(), Some(Zone::Series), "{at}");
                assert_eq!(app.card(), None, "{at}");
                assert_eq!(app.first_row(), row_after, "{at}");
            }
        }
    }

    #[test]
    fn back_after_x_marks_next_up_watched_leads_a_to_the_new_next_up() {
        for back in BACK_TO_THE_TILE {
            let unfinished = Entry {
                position: Some(300),
                last_played: Some(5),
                ..Entry::default()
            };
            let mut app = a_then_two_seasons(&[("S/Season 1/S - 03.mkv", unfinished)]);
            handle_all(&mut app, &[Action::Right, Action::Confirm]);
            assert_eq!(
                (app.selected_season(), app.card()),
                (Some(0), Some(2)),
                "{back:?}"
            );
            assert_eq!(
                app.handle(Action::ToggleWatched),
                marked(Mark::Watched),
                "{back:?}"
            );

            handle_all(&mut app, &[back]);

            assert_eq!(app.selected_season(), Some(1), "{back:?}");
            handle_all(&mut app, &[Action::Confirm]);
            assert_eq!(
                (app.selected_season(), app.card()),
                (Some(1), Some(0)),
                "{back:?}"
            );
        }
    }

    #[test]
    fn back_after_next_up_wrapped_to_the_first_episode_selects_the_first_season() {
        let every_episode_of_s = [
            "S/Season 1/S - 01.mkv",
            "S/Season 1/S - 02.mkv",
            "S/Season 1/S - 03.mkv",
            "S/Season 2/S - 01.mkv",
            SEASON_2_EPISODE_2,
            "S/Season 2/S - 03.mkv",
        ];
        let watched_in_order: Vec<(&str, Entry)> = every_episode_of_s
            .into_iter()
            .zip(1..)
            .map(|(key, stamp)| {
                let watched = Entry {
                    watched: true,
                    ..played_at(stamp)
                };
                (key, watched)
            })
            .collect();
        let mut app = a_then_two_seasons(&watched_in_order);
        handle_all(
            &mut app,
            &[Action::Right, Action::Down, Action::Right, Action::Down],
        );
        assert_eq!((app.selected_season(), app.card()), (Some(1), Some(0)));

        handle_all(&mut app, &[Action::Back, Action::Confirm]);

        assert_eq!((app.selected_season(), app.card()), (Some(0), Some(0)));
    }

    #[test]
    fn back_from_another_season_puts_next_up_s_row_on_top() {
        for back in BACK_TO_THE_TILE {
            let mut app = next_up_in_season_2_of(12, 5);
            handle_all(
                &mut app,
                &[Action::Right, Action::Down, Action::Left, Action::Down],
            );
            assert_eq!(
                (app.selected_season(), app.first_row()),
                (Some(0), 0),
                "{back:?}"
            );

            handle_all(&mut app, &[back]);

            assert_eq!(
                (app.selected_season(), app.first_row()),
                (Some(1), 2),
                "{back:?}"
            );
        }
    }

    #[test]
    fn back_from_several_rows_below_next_up_puts_next_up_s_row_on_top() {
        for back in BACK_TO_THE_TILE {
            let mut app = next_up_in_season_2_of(12, 5);
            handle_all(&mut app, &[Action::Right, Action::Confirm]);
            handle_all(&mut app, &[Action::Down; 3]);
            assert_eq!((app.card(), app.first_row()), (Some(10), 4), "{back:?}");

            handle_all(&mut app, &[back]);

            assert_eq!(
                (app.selected_season(), app.first_row()),
                (Some(1), 2),
                "{back:?}"
            );
        }
    }

    #[test]
    fn back_in_movies_keeps_the_season_and_its_last_focused_film() {
        for back in BACK_TO_THE_TILE {
            let mut app = a_then_movies_in_two_seasons();
            handle_all(
                &mut app,
                &[
                    Action::Right,
                    Action::Down,
                    Action::Right,
                    Action::Down,
                    Action::Right,
                ],
            );
            let browsed = focus(&app);
            assert_eq!((browsed.2, browsed.3), (Some(1), Some(2)), "{back:?}");

            handle_all(&mut app, &[back]);

            assert_eq!(app.zone(), Some(Zone::Series), "{back:?}");
            assert_eq!(
                (app.selected_season(), app.card(), app.first_row()),
                (Some(1), Some(2), browsed.5),
                "{back:?}"
            );
            handle_all(&mut app, &[Action::Confirm]);
            assert_eq!(
                (app.selected_season(), app.card()),
                (Some(1), Some(2)),
                "{back:?}"
            );
        }
    }

    #[test]
    fn back_in_a_series_without_next_up_keeps_its_season_and_card() {
        for back in BACK_TO_THE_TILE {
            let mut app = seasons(2, 6);
            handle_all(
                &mut app,
                &[Action::Down, Action::Right, Action::Down, Action::Down],
            );
            assert_eq!(
                (app.selected_season(), app.card()),
                (Some(1), Some(2)),
                "{back:?}"
            );

            handle_all(&mut app, &[back, Action::Confirm]);

            assert_eq!(
                (app.zone(), app.selected_season(), app.card()),
                (Some(Zone::Grid), Some(1), Some(2)),
                "{back:?}"
            );
        }
    }

    #[test]
    fn up_from_another_season_s_pill_keeps_its_season_and_card() {
        // Up from the pill alone, and Up from the grid's top row and then the pill.
        let ways_up: [(&[Action], Option<usize>, usize); 2] = [
            (&[Action::Up], None, 0),
            (
                &[Action::Down, Action::Right, Action::Up, Action::Up],
                Some(1),
                1,
            ),
        ];
        for (way_up, card, card_entered) in ways_up {
            let mut app = next_up_in_season_2();
            handle_all(&mut app, &[Action::Right, Action::Down, Action::Left]);

            handle_all(&mut app, way_up);

            assert_eq!(
                (app.zone(), app.selected_season(), app.card()),
                (Some(Zone::Series), Some(0), card),
                "{way_up:?}"
            );
            handle_all(&mut app, &[Action::Confirm]);
            assert_eq!(
                (app.selected_season(), app.card()),
                (Some(0), Some(card_entered)),
                "{way_up:?}"
            );
        }
    }

    #[test]
    fn up_from_the_top_row_of_one_season_keeps_a_card_other_than_next_up() {
        let watched = Entry {
            watched: true,
            ..played_at(5)
        };
        let mut app = scanned_after_progress(
            &[
                "/media/A/A - 01.mkv",
                "/media/B/B - 01.mkv",
                "/media/B/B - 02.mkv",
                "/media/B/B - 03.mkv",
            ],
            2,
            &[("B/B - 01.mkv", watched)],
        );
        handle_all(&mut app, &[Action::Confirm]);
        assert_eq!((app.selected_series(), app.card()), (Some(1), Some(1)));
        handle_all(&mut app, &[Action::Left]);

        handle_all(&mut app, &[Action::Up]);

        assert_eq!((app.zone(), app.card()), (Some(Zone::Series), Some(0)));
        handle_all(&mut app, &[Action::Confirm]);
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn back_on_the_tile_of_a_series_with_next_up_asks_to_quit_and_keeps_its_season() {
        let mut app = next_up_in_season_2();
        handle_all(
            &mut app,
            &[Action::Right, Action::Down, Action::Left, Action::Up],
        );
        let before = focus(&app);
        assert_eq!((before.0, before.2), (Some(Zone::Series), Some(0)));

        handle_all(&mut app, &[Action::Back]);

        assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel));
        assert_eq!(focus(&app), before);
    }

    #[test]
    fn quit_dialog_stays_closed_on_back_in_the_pills_and_the_grid() {
        let [_, mut pills, mut grid] = each_zone_of_b();

        for app in [&mut pills, &mut grid] {
            let zone = app.zone();
            assert_ne!(zone, Some(Zone::Series));

            assert_eq!(app.handle(Action::Back), Vec::new(), "{zone:?}");

            assert_eq!(app.quit_dialog(), None, "{zone:?}");
            assert_eq!(app.zone(), Some(Zone::Series), "{zone:?}");
        }
    }

    #[test]
    fn quit_dialog_opens_on_the_second_back_from_the_grid() {
        let [_, _, mut app] = each_zone_of_b();
        assert_eq!(app.zone(), Some(Zone::Grid));

        handle_all(&mut app, &[Action::Back]);
        assert_eq!(app.quit_dialog(), None);
        assert_eq!(app.zone(), Some(Zone::Series));

        handle_all(&mut app, &[Action::Back]);
        assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel));
        assert_eq!(app.selected_series(), Some(1));
    }

    #[test]
    fn quit_dialog_stays_closed_on_a_series_name_tap() {
        for mut app in each_zone_of_b() {
            let zone = app.zone();

            assert_eq!(app.handle(Action::TapSeriesName), Vec::new(), "{zone:?}");

            assert_eq!(app.quit_dialog(), None, "{zone:?}");
            assert_eq!(app.zone(), Some(Zone::Series), "{zone:?}");
            assert_eq!(app.selected_series(), Some(1), "{zone:?}");
        }
    }

    #[test]
    fn quit_dialog_survives_a_finished_scan() {
        let mut app = App::new(Path::new("/media"), None);
        app.set_layout(Layout {
            tiles: 3,
            columns: 2,
            rows: 2,
        });
        app.set_progress(store_of(&[("B/B - 01.mkv", played_at(5))]));
        handle_all(&mut app, &[Action::Back, Action::Right]);
        assert_eq!(app.quit_dialog(), Some(QuitChoice::Quit));

        app.finish_scan(
            [
                "/media/A/A - 01.mkv",
                "/media/B/B - 01.mkv",
                "/media/C/C - 01.mkv",
            ]
            .iter()
            .map(|path| Video::new(Path::new("/media"), PathBuf::from(path), 0))
            .collect(),
        );
        assert_eq!(app.quit_dialog(), Some(QuitChoice::Quit));
        assert_eq!(app.selected_series(), Some(1));
        assert!(app.tiles().iter().all(|tile| !tile.focused));

        handle_all(&mut app, &[Action::Left, Action::Back]);
        assert_eq!(app.quit_dialog(), None);
        let focused: Vec<bool> = app.tiles().iter().map(|tile| tile.focused).collect();
        assert_eq!(focused, [false, true, false]);
    }

    /// The library of `seasons(2, 6)` focused in each zone, with a card remembered.
    fn each_zone() -> [App; 3] {
        [
            vec![Action::Down, Action::Down, Action::Right, Action::Back],
            vec![Action::Down, Action::Down, Action::Right, Action::Up],
            vec![Action::Down, Action::Down, Action::Right],
        ]
        .map(|actions| {
            let mut app = seasons(2, 6);
            handle_all(&mut app, &actions);
            app
        })
    }

    #[test]
    fn each_zone_fixture_focuses_each_zone() {
        let zones = each_zone().map(|app| app.zone());

        assert_eq!(
            zones,
            [Some(Zone::Series), Some(Zone::Seasons), Some(Zone::Grid)]
        );
    }

    #[test]
    fn info_and_video_taps_keep_the_focus_in_every_zone() {
        for mut app in each_zone() {
            let before = focus(&app);

            handle_all(
                &mut app,
                &[
                    Action::ToggleInfo,
                    Action::TapVideo(Duration::from_millis(1_000)),
                    Action::TapVideo(Duration::from_millis(1_100)),
                ],
            );

            assert_eq!(focus(&app), before);
            assert_eq!(app.screen(), Screen::Browse);
            assert!(!app.info_visible());
            assert!(!app.paused());
        }
    }

    #[test]
    fn snapshot_and_quit_keep_the_focus_in_every_zone() {
        for mut app in each_zone() {
            let before = focus(&app);

            assert_eq!(app.handle(Action::Snapshot), vec![Command::Snapshot]);
            assert_eq!(app.handle(Action::Quit), vec![Command::Quit]);

            assert_eq!(focus(&app), before);
            assert_eq!(app.screen(), Screen::Browse);
        }
    }

    #[test]
    fn toggle_watched_has_no_effect_on_tiles_and_pills() {
        let [mut tiles, mut pills, _] = each_zone();

        for (zone, app) in [(Zone::Series, &mut tiles), (Zone::Seasons, &mut pills)] {
            let before = focus(app);
            assert_eq!(app.zone(), Some(zone));

            assert_eq!(app.handle(Action::ToggleWatched), Vec::new(), "{zone:?}");

            assert_eq!(focus(app), before, "{zone:?}");
            assert!(app.progress_snapshot().is_empty(), "{zone:?}");
        }
    }

    #[test]
    fn toggle_watched_in_the_grid_marks_the_focused_card_of_the_selected_season() {
        let mut grid = seasons(2, 6);
        handle_all(
            &mut grid,
            &[Action::Down, Action::Right, Action::Down, Action::Right],
        );
        assert_eq!((grid.selected_season(), grid.card()), (Some(1), Some(1)));

        let commands = grid.handle(Action::ToggleWatched);

        assert_eq!(
            commands,
            vec![
                Command::SaveProgress,
                Command::ProgressMarked(Mark::Watched)
            ]
        );
        let marked = grid.progress_snapshot();
        assert_eq!(marked.len(), 1);
        assert!(marked.get("S/Season 2/S - 02.mkv").unwrap().watched);
    }

    #[test]
    fn marking_a_card_in_a_season_after_next_up_moves_next_up_past_it() {
        let mut app = a_then_two_seasons(&[("S/Season 1/S - 02.mkv", played_at(5))]);
        app.set_wall_clock(5_000);
        handle_all(
            &mut app,
            &[Action::Right, Action::Down, Action::Right, Action::Down],
        );
        assert_eq!(
            (app.selected_series(), app.selected_season(), app.card()),
            (Some(1), Some(1), Some(0))
        );

        let _ = app.handle(Action::ToggleWatched);

        let snapshot = app.progress_snapshot();
        let marked = snapshot.get("S/Season 2/S - 01.mkv").unwrap();
        assert!(marked.watched);
        assert_eq!(marked.last_played, Some(5_000));
        assert_eq!(
            app.series_next_up(1),
            Some(NextUp {
                season: 1,
                episode: 1
            })
        );
    }

    #[test]
    fn marking_a_card_in_a_season_before_next_up_keeps_next_up() {
        let mut app = a_then_two_seasons(&[(SEASON_2_EPISODE_2, played_at(5))]);
        app.set_wall_clock(5_000);
        handle_all(
            &mut app,
            &[
                Action::Right,
                Action::Down,
                Action::Left,
                Action::Down,
                Action::Down,
            ],
        );
        assert_eq!(
            (app.selected_series(), app.selected_season(), app.card()),
            (Some(1), Some(0), Some(2))
        );
        let next_up = app.series_next_up(1);
        assert_eq!(
            next_up,
            Some(NextUp {
                season: 1,
                episode: 1
            })
        );

        let _ = app.handle(Action::ToggleWatched);

        let snapshot = app.progress_snapshot();
        let marked = snapshot.get("S/Season 1/S - 03.mkv").unwrap();
        assert!(marked.watched);
        assert_eq!(marked.last_played, None);
        assert_eq!(app.series_next_up(1), next_up);
    }

    #[test]
    fn page_down_in_the_series_row_moves_one_page_of_tiles() {
        let mut app = series_row(10, 3);

        handle_all(&mut app, &[Action::PageDown]);
        assert_eq!(app.selected_series(), Some(3));
        assert_eq!(app.first_tile(), 1);

        handle_all(&mut app, &[Action::PageDown]);
        assert_eq!(app.selected_series(), Some(6));
        assert_eq!(app.first_tile(), 4);
        assert_eq!(app.zone(), Some(Zone::Series));
    }

    #[test]
    fn page_down_in_the_series_row_stops_on_the_last_tile() {
        let mut app = series_row(10, 3);
        handle_all(&mut app, &[Action::PageDown; 3]);
        assert_eq!(app.selected_series(), Some(9));

        handle_all(&mut app, &[Action::PageDown]);

        assert_eq!(app.selected_series(), Some(9));
        assert_eq!(app.first_tile(), 7);
    }

    #[test]
    fn page_up_in_the_series_row_moves_one_page_of_tiles() {
        let mut app = series_row(10, 3);
        handle_all(&mut app, &[Action::Right; 8]);
        assert_eq!(app.first_tile(), 6);

        handle_all(&mut app, &[Action::PageUp]);

        assert_eq!(app.selected_series(), Some(5));
        assert_eq!(app.first_tile(), 5);
    }

    #[test]
    fn page_up_in_the_series_row_stops_on_the_first_tile() {
        let mut app = series_row(10, 3);
        handle_all(&mut app, &[Action::Right, Action::Right]);

        handle_all(&mut app, &[Action::PageUp]);
        assert_eq!(app.selected_series(), Some(0));

        handle_all(&mut app, &[Action::PageUp]);
        assert_eq!(app.selected_series(), Some(0));
        assert_eq!(app.first_tile(), 0);
    }

    #[test]
    fn a_page_to_a_new_series_starts_on_its_first_season_without_a_card() {
        for (action, series) in [(Action::PageUp, 0), (Action::PageDown, 2)] {
            let mut app = library();
            app.browse.series = 1;
            app.browse.season = 1;
            app.browse.card = Some(1);
            app.browse.first_row = 1;

            handle_all(&mut app, &[action]);

            assert_eq!(app.selected_series(), Some(series), "{action:?}");
            assert_eq!(app.selected_season(), Some(0), "{action:?}");
            assert_eq!(app.card(), None, "{action:?}");
            assert_eq!(app.first_row(), 0, "{action:?}");
        }
    }

    #[test]
    fn a_page_against_the_end_of_the_row_keeps_the_season_and_card() {
        let mut app = library();
        app.browse.season = 1;
        app.browse.card = Some(1);

        handle_all(&mut app, &[Action::PageUp]);

        assert_eq!(app.selected_series(), Some(0));
        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.card(), Some(1));
    }

    #[test]
    fn page_down_in_the_grid_moves_one_page_of_rows_in_the_same_column() {
        let mut app = grid(30, 3, 2);
        handle_all(&mut app, &[Action::Right]);

        handle_all(&mut app, &[Action::PageDown]);
        assert_eq!(app.card(), Some(7));
        assert_eq!(app.first_row(), 1);

        handle_all(&mut app, &[Action::PageDown]);
        assert_eq!(app.card(), Some(13));
        assert_eq!(app.first_row(), 3);
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn page_down_in_the_grid_stops_on_the_last_row() {
        let mut app = grid(21, 3, 3);
        app.browse.card = Some(13);

        handle_all(&mut app, &[Action::PageDown]);
        assert_eq!(app.card(), Some(19));
        assert_eq!(app.first_row(), 4);

        handle_all(&mut app, &[Action::PageDown]);
        assert_eq!(app.card(), Some(19));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn page_down_to_a_shorter_last_row_takes_its_last_card() {
        let mut app = grid(20, 3, 3);
        app.browse.card = Some(14);

        handle_all(&mut app, &[Action::PageDown]);

        assert_eq!(app.card(), Some(19));
    }

    #[test]
    fn page_up_in_the_grid_moves_one_page_of_rows_in_the_same_column() {
        let mut app = grid(21, 3, 2);
        handle_all(
            &mut app,
            &[Action::Right, Action::PageDown, Action::PageDown],
        );
        handle_all(&mut app, &[Action::PageDown]);
        assert_eq!((app.card(), app.first_row()), (Some(19), 5));

        handle_all(&mut app, &[Action::PageUp]);

        assert_eq!(app.card(), Some(13));
        assert_eq!(app.first_row(), 4);
    }

    #[test]
    fn page_up_in_the_grid_stops_on_the_first_row() {
        let mut app = grid(21, 3, 3);
        app.browse.card = Some(5);

        handle_all(&mut app, &[Action::PageUp]);
        assert_eq!(app.card(), Some(2));

        handle_all(&mut app, &[Action::PageUp]);
        assert_eq!(app.card(), Some(2));
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn pages_in_the_pills_have_no_effect() {
        let mut app = seasons(3, 6);
        handle_all(&mut app, &[Action::Down, Action::Right]);
        let before = focus(&app);

        handle_all(
            &mut app,
            &[Action::PageDown, Action::PageUp, Action::PageUp],
        );

        assert_eq!(focus(&app), before);
        assert_eq!(app.zone(), Some(Zone::Seasons));
    }

    #[test]
    fn moves_follow_more_columns_while_the_error_shows() {
        let mut app = grid(20, 2, 4);
        app.browse.card = Some(3);
        let _ = app.handle(Action::Confirm);
        let _ = app.playback_failed("unsupported codec");
        assert!(app.error().is_some());

        app.set_layout(Layout {
            tiles: 1,
            columns: 4,
            rows: 3,
        });

        handle_all(&mut app, &[Action::Down]);
        assert_eq!(app.card(), Some(7));

        handle_all(&mut app, &[Action::Left, Action::Up]);
        assert_eq!(app.card(), Some(2));
    }

    #[test]
    fn pages_follow_fewer_rows_while_the_error_shows() {
        let mut app = grid(30, 2, 4);
        app.browse.card = Some(1);
        let _ = app.handle(Action::Confirm);
        let _ = app.playback_failed("unsupported codec");
        assert!(app.error().is_some());

        app.set_layout(Layout {
            tiles: 1,
            columns: 3,
            rows: 2,
        });

        handle_all(&mut app, &[Action::PageDown]);
        assert_eq!(app.card(), Some(7));
        assert_eq!(app.first_row(), 1);

        handle_all(&mut app, &[Action::PageDown, Action::PageUp]);
        assert_eq!(app.card(), Some(7));
        assert_eq!(app.first_row(), 2);
    }

    /// `library()` three tiles across, two cards across and two rows down, focused in each zone
    /// of series `B`, which has two seasons, with its second season and a card selected.
    fn each_zone_of_b() -> [App; 3] {
        let ways_in: [&[Action]; 3] = [&[Action::Back], &[Action::Up], &[]];
        ways_in.map(|way_in| {
            let mut app = library();
            app.set_layout(Layout {
                tiles: 3,
                columns: 2,
                rows: 2,
            });
            handle_all(
                &mut app,
                &[Action::Right, Action::Down, Action::Right, Action::Down],
            );
            handle_all(&mut app, way_in);
            app
        })
    }

    #[test]
    fn each_zone_of_b_fixture_focuses_each_zone_of_b() {
        for (app, zone) in each_zone_of_b()
            .iter()
            .zip([Zone::Series, Zone::Seasons, Zone::Grid])
        {
            assert_eq!(app.zone(), Some(zone));
            assert_eq!(app.selected_series(), Some(1), "{zone:?}");
            assert_eq!(app.selected_season(), Some(1), "{zone:?}");
            assert_eq!(app.card(), Some(0), "{zone:?}");
        }
    }

    #[test]
    fn tap_on_a_tile_selects_and_focuses_its_series() {
        for mut app in each_zone_of_b() {
            let zone = app.zone();

            assert_eq!(app.handle(Action::TapTile(2)), Vec::new(), "{zone:?}");

            assert_eq!(app.zone(), Some(Zone::Series), "{zone:?}");
            assert_eq!(app.selected_series(), Some(2), "{zone:?}");
            assert_eq!(app.selected_season(), Some(0), "{zone:?}");
            assert_eq!(app.card(), None, "{zone:?}");
            assert_eq!(app.screen(), Screen::Browse, "{zone:?}");
        }
    }

    #[test]
    fn tap_on_a_tile_counts_from_the_first_visible_tile() {
        let mut app = series_row(8, 3);
        handle_all(&mut app, &[Action::Right; 5]);
        assert_eq!(app.first_tile(), 3);

        handle_all(&mut app, &[Action::TapTile(1)]);

        assert_eq!(app.selected_series(), Some(4));
        assert_eq!(app.first_tile(), 3);
    }

    #[test]
    fn tap_on_the_selected_tile_keeps_its_season_and_card() {
        for mut app in each_zone_of_b() {
            let zone = app.zone();

            handle_all(&mut app, &[Action::TapTile(1)]);

            assert_eq!(app.zone(), Some(Zone::Series), "{zone:?}");
            assert_eq!(app.selected_series(), Some(1), "{zone:?}");
            assert_eq!(app.selected_season(), Some(1), "{zone:?}");
            assert_eq!(app.card(), Some(0), "{zone:?}");
        }
    }

    #[test]
    fn tap_past_the_last_tile_has_no_effect() {
        for mut app in each_zone_of_b() {
            let before = focus(&app);

            handle_all(&mut app, &[Action::TapTile(3), Action::TapTile(usize::MAX)]);

            assert_eq!(focus(&app), before);
        }
    }

    #[test]
    fn tap_on_a_pill_selects_and_focuses_its_season() {
        for mut app in each_zone_of_b() {
            let zone = app.zone();

            assert_eq!(app.handle(Action::TapSeason(0)), Vec::new(), "{zone:?}");

            assert_eq!(app.zone(), Some(Zone::Seasons), "{zone:?}");
            assert_eq!(app.selected_series(), Some(1), "{zone:?}");
            assert_eq!(app.selected_season(), Some(0), "{zone:?}");
            assert_eq!(app.card(), None, "{zone:?}");
            assert_eq!(app.screen(), Screen::Browse, "{zone:?}");
        }
    }

    #[test]
    fn tap_on_a_pill_shows_its_grid_from_the_top() {
        let mut app = seasons(2, 6);
        handle_all(&mut app, &[Action::Down; 4]);
        assert_eq!((app.zone(), app.first_row()), (Some(Zone::Grid), 1));

        handle_all(&mut app, &[Action::TapSeason(1)]);

        assert_eq!(app.selected_season(), Some(1));
        assert_eq!(app.first_row(), 0);
    }

    #[test]
    fn tap_on_the_selected_pill_keeps_the_card() {
        for mut app in each_zone_of_b() {
            let zone = app.zone();

            handle_all(&mut app, &[Action::TapSeason(1)]);

            assert_eq!(app.zone(), Some(Zone::Seasons), "{zone:?}");
            assert_eq!(app.selected_season(), Some(1), "{zone:?}");
            assert_eq!(app.card(), Some(0), "{zone:?}");
        }
    }

    #[test]
    fn tap_on_a_missing_pill_has_no_effect() {
        for mut app in each_zone_of_b() {
            let before = focus(&app);

            handle_all(&mut app, &[Action::TapSeason(2)]);

            assert_eq!(focus(&app), before);
        }
    }

    #[test]
    fn tap_on_a_pill_of_a_series_with_one_season_has_no_effect() {
        let mut app = library();
        handle_all(&mut app, &[Action::Down]);
        let before = focus(&app);

        handle_all(&mut app, &[Action::TapSeason(0)]);

        assert_eq!(focus(&app), before);
        assert_eq!(app.zone(), Some(Zone::Grid));
    }

    #[test]
    fn tap_on_a_card_plays_it() {
        for mut app in each_zone() {
            let zone = app.zone();

            let commands = app.handle(Action::TapCard(1, 1));

            assert_eq!(
                commands,
                vec![Command::Play(
                    PathBuf::from("/media/S/Season 1/S - 04.mkv"),
                    None
                )],
                "{zone:?}"
            );
            assert_eq!(app.screen(), Screen::Playing, "{zone:?}");
            assert_eq!(app.zone(), Some(Zone::Grid), "{zone:?}");
            assert_eq!(app.selected_season(), Some(0), "{zone:?}");
            assert_eq!(app.card(), Some(3), "{zone:?}");
        }
    }

    #[test]
    fn tap_on_a_card_counts_from_the_first_visible_row() {
        let mut app = grid(12, 2, 2);
        handle_all(&mut app, &[Action::Down; 3]);
        assert_eq!((app.card(), app.first_row()), (Some(6), 2));

        let commands = app.handle(Action::TapCard(1, 1));

        assert_eq!(
            commands,
            vec![Command::Play(PathBuf::from("/media/S/S - 08.mkv"), None)]
        );
        assert_eq!(app.card(), Some(7));
        assert_eq!(app.first_row(), 2);
    }

    #[test]
    fn tap_on_a_card_below_the_grid_scrolls_it_into_view() {
        let mut app = grid(12, 2, 2);

        let commands = app.handle(Action::TapCard(3, 1));

        assert_eq!(
            commands,
            vec![Command::Play(PathBuf::from("/media/S/S - 08.mkv"), None)]
        );
        assert_eq!(app.card(), Some(7));
        assert_eq!(app.first_row(), 2);
    }

    fn marked(mark: Mark) -> Vec<Command> {
        vec![Command::SaveProgress, Command::ProgressMarked(mark)]
    }

    #[test]
    fn long_press_on_a_card_focuses_and_marks_it_without_playing() {
        for mut app in each_zone() {
            let zone = app.zone();

            let commands = app.handle(Action::LongPressCard(1, 1));

            assert_eq!(commands, marked(Mark::Watched), "{zone:?}");
            assert_eq!(app.screen(), Screen::Browse, "{zone:?}");
            assert_eq!(app.zone(), Some(Zone::Grid), "{zone:?}");
            assert_eq!(app.selected_season(), Some(0), "{zone:?}");
            assert_eq!(app.card(), Some(3), "{zone:?}");
            let snapshot = app.progress_snapshot();
            assert_eq!(snapshot.len(), 1, "{zone:?}");
            assert!(
                snapshot.get("S/Season 1/S - 04.mkv").unwrap().watched,
                "{zone:?}"
            );
        }
    }

    #[test]
    fn long_press_on_a_watched_card_marks_it_new_again() {
        let mut app = seasons(2, 6);
        handle_all(&mut app, &[Action::Down, Action::Down, Action::Right]);
        assert_eq!(
            app.handle(Action::LongPressCard(1, 1)),
            marked(Mark::Watched)
        );

        assert_eq!(
            app.handle(Action::LongPressCard(1, 1)),
            marked(Mark::Unwatched)
        );

        let snapshot = app.progress_snapshot();
        assert!(!snapshot.get("S/Season 1/S - 04.mkv").unwrap().watched);
    }

    #[test]
    fn long_press_marks_the_pressed_card_and_not_the_one_in_focus() {
        let [_, _, mut grid] = each_zone();
        assert_eq!(grid.card(), Some(1));

        let _ = grid.handle(Action::LongPressCard(0, 0));

        assert_eq!(grid.card(), Some(0));
        let snapshot = grid.progress_snapshot();
        assert_eq!(snapshot.len(), 1);
        assert!(snapshot.get("S/Season 1/S - 01.mkv").unwrap().watched);
    }

    #[test]
    fn long_press_on_a_card_counts_from_the_first_visible_row() {
        let mut app = grid(12, 2, 2);
        handle_all(&mut app, &[Action::Down; 3]);
        assert_eq!((app.card(), app.first_row()), (Some(6), 2));

        assert_eq!(
            app.handle(Action::LongPressCard(1, 1)),
            marked(Mark::Watched)
        );

        assert_eq!(app.card(), Some(7));
        assert_eq!(app.first_row(), 2);
        assert!(
            app.progress_snapshot()
                .get("S/S - 08.mkv")
                .is_some_and(|entry| entry.watched)
        );
    }

    #[test]
    fn long_press_past_the_columns_or_the_last_card_has_no_effect() {
        for mut app in each_zone() {
            let before = focus(&app);

            handle_all(
                &mut app,
                &[
                    Action::LongPressCard(0, 2),
                    Action::LongPressCard(3, 0),
                    Action::LongPressCard(usize::MAX, 0),
                    Action::LongPressCard(0, usize::MAX),
                ],
            );

            assert_eq!(focus(&app), before);
            assert!(app.progress_snapshot().is_empty());
        }
    }

    #[test]
    fn long_press_while_playing_has_no_effect() {
        let mut app = seasons(2, 6);
        handle_all(&mut app, &[Action::Down, Action::Down, Action::Right]);
        let _ = app.handle(Action::Confirm);
        let before = focus(&app);

        assert_eq!(app.handle(Action::LongPressCard(0, 0)), Vec::new());

        assert_eq!(focus(&app), before);
        assert_eq!(app.screen(), Screen::Playing);
        assert!(app.progress_snapshot().is_empty());
    }

    #[test]
    fn long_press_without_a_zone_has_no_effect() {
        for mut app in [App::new(Path::new("/media"), None), scanned(&[])] {
            handle_all(&mut app, &[Action::LongPressCard(0, 0)]);

            assert_eq!(app.zone(), None);
            assert_eq!(app.card(), None);
            assert!(app.progress_snapshot().is_empty());
        }
    }

    #[test]
    fn tap_past_the_columns_or_the_last_card_has_no_effect() {
        for mut app in each_zone() {
            let before = focus(&app);

            handle_all(
                &mut app,
                &[
                    Action::TapCard(0, 2),
                    Action::TapCard(3, 0),
                    Action::TapCard(usize::MAX, 0),
                    Action::TapCard(0, usize::MAX),
                ],
            );

            assert_eq!(focus(&app), before);
            assert_eq!(app.screen(), Screen::Browse);
        }
    }

    #[test]
    fn tap_on_the_series_name_focuses_the_selected_tile() {
        for mut app in each_zone_of_b() {
            let zone = app.zone();

            assert_eq!(app.handle(Action::TapSeriesName), Vec::new(), "{zone:?}");

            assert_eq!(app.zone(), Some(Zone::Series), "{zone:?}");
            assert_eq!(app.selected_series(), Some(1), "{zone:?}");
            assert_eq!(app.selected_season(), Some(1), "{zone:?}");
            assert_eq!(app.card(), Some(0), "{zone:?}");
        }
    }

    #[test]
    fn taps_while_playing_have_no_effect() {
        let mut app = seasons(2, 6);
        handle_all(&mut app, &[Action::Down, Action::Down, Action::Right]);
        let _ = app.handle(Action::Confirm);
        let before = focus(&app);

        handle_all(
            &mut app,
            &[
                Action::TapTile(0),
                Action::TapSeason(1),
                Action::TapCard(0, 0),
                Action::TapSeriesName,
            ],
        );

        assert_eq!(focus(&app), before);
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(
            app.playing().map(|video| video.path.clone()),
            Some(PathBuf::from("/media/S/Season 1/S - 02.mkv"))
        );
    }

    #[test]
    fn taps_without_a_zone_have_no_effect() {
        for mut app in [App::new(Path::new("/media"), None), scanned(&[])] {
            handle_all(
                &mut app,
                &[
                    Action::TapTile(0),
                    Action::TapSeason(0),
                    Action::TapCard(0, 0),
                    Action::TapSeriesName,
                ],
            );

            assert_eq!(app.zone(), None);
            assert_eq!(app.card(), None);
            assert_eq!(app.screen(), Screen::Browse);
        }
    }

    #[test]
    fn double_tap_on_a_tile_acts_as_two_taps() {
        for (mut once, mut twice) in each_zone_of_b().into_iter().zip(each_zone_of_b()) {
            let zone = twice.zone();

            handle_all(&mut once, &[Action::TapTile(2)]);
            handle_all(&mut twice, &[Action::TapTile(2), Action::TapTile(2)]);

            assert_eq!(twice.zone(), Some(Zone::Series), "{zone:?}");
            assert_eq!(twice.selected_series(), Some(2), "{zone:?}");
            assert_eq!(twice.selected_season(), Some(0), "{zone:?}");
            assert_eq!(twice.card(), None, "{zone:?}");
            assert_eq!(focus(&twice), focus(&once), "{zone:?}");
            assert_eq!(twice.screen(), Screen::Browse, "{zone:?}");
        }
    }

    #[test]
    fn double_tap_on_a_pill_acts_as_two_taps() {
        for (mut once, mut twice) in each_zone_of_b().into_iter().zip(each_zone_of_b()) {
            let zone = twice.zone();

            handle_all(&mut once, &[Action::TapSeason(0)]);
            handle_all(&mut twice, &[Action::TapSeason(0), Action::TapSeason(0)]);

            assert_eq!(twice.zone(), Some(Zone::Seasons), "{zone:?}");
            assert_eq!(twice.selected_series(), Some(1), "{zone:?}");
            assert_eq!(twice.selected_season(), Some(0), "{zone:?}");
            assert_eq!(twice.card(), None, "{zone:?}");
            assert_eq!(focus(&twice), focus(&once), "{zone:?}");
            assert_eq!(twice.screen(), Screen::Browse, "{zone:?}");
        }
    }

    #[test]
    fn double_tap_on_a_card_plays_it_then_taps_the_video() {
        for mut app in each_zone() {
            let zone = app.zone();
            let played = PathBuf::from("/media/S/Season 1/S - 04.mkv");

            assert_eq!(
                app.handle(Action::TapCard(1, 1)),
                vec![Command::Play(played.clone(), None)],
                "{zone:?}"
            );
            let while_playing = focus(&app);
            assert_eq!(
                app.handle(Action::TapVideo(Duration::from_millis(1_000))),
                Vec::new(),
                "{zone:?}"
            );

            assert!(app.info_visible(), "{zone:?}");
            assert!(!app.paused(), "{zone:?}");
            assert_eq!(app.screen(), Screen::Playing, "{zone:?}");
            assert_eq!(
                app.playing().map(|video| video.path.clone()),
                Some(played),
                "{zone:?}"
            );
            assert_eq!(focus(&app), while_playing, "{zone:?}");
            assert_eq!(app.card(), Some(3), "{zone:?}");
        }
    }

    /// `each_zone_of_b()` one tile across, which scrolls the series row to `B`'s tile.
    fn each_zone_of_b_one_tile_across() -> [App; 3] {
        each_zone_of_b().map(|mut app| {
            app.set_layout(Layout {
                tiles: 1,
                columns: 2,
                rows: 2,
            });
            app
        })
    }

    #[test]
    fn tile_drag_keeps_the_focus() {
        for mut app in each_zone_of_b_one_tile_across() {
            let (zone, series, season, card, first_tile, first_row) = focus(&app);
            assert_eq!(first_tile, 1, "{zone:?}");

            assert_eq!(app.handle(Action::ScrollTiles(1)), Vec::new(), "{zone:?}");
            assert_eq!(
                focus(&app),
                (zone, series, season, card, 2, first_row),
                "{zone:?}"
            );

            handle_all(&mut app, &[Action::ScrollTiles(-2)]);
            assert_eq!(
                focus(&app),
                (zone, series, season, card, 0, first_row),
                "{zone:?}"
            );
        }
    }

    #[test]
    fn tile_drag_stops_on_the_first_tile_and_a_full_last_page() {
        let mut app = series_row(8, 3);

        handle_all(&mut app, &[Action::ScrollTiles(4)]);
        assert_eq!(app.first_tile(), 4);

        handle_all(&mut app, &[Action::ScrollTiles(4)]);
        assert_eq!(app.first_tile(), 5);

        handle_all(&mut app, &[Action::ScrollTiles(i32::MAX)]);
        assert_eq!(app.first_tile(), 5);

        handle_all(&mut app, &[Action::ScrollTiles(-4)]);
        assert_eq!(app.first_tile(), 1);

        handle_all(&mut app, &[Action::ScrollTiles(i32::MIN)]);
        assert_eq!(app.first_tile(), 0);
        assert_eq!(app.selected_series(), Some(0));
    }

    #[test]
    fn grid_drag_keeps_the_focus() {
        for mut app in each_zone() {
            let (zone, series, season, card, first_tile, first_row) = focus(&app);
            assert_eq!((card, first_row), (Some(1), 0), "{zone:?}");

            assert_eq!(app.handle(Action::ScrollGrid(1)), Vec::new(), "{zone:?}");
            assert_eq!(
                focus(&app),
                (zone, series, season, card, first_tile, 1),
                "{zone:?}"
            );

            handle_all(&mut app, &[Action::ScrollGrid(-1)]);
            assert_eq!(
                focus(&app),
                (zone, series, season, card, first_tile, 0),
                "{zone:?}"
            );
        }
    }

    #[test]
    fn no_effect_controls_keep_a_dragged_grid() {
        let [mut app, ..] = each_zone();
        assert_eq!(app.zone(), Some(Zone::Series));

        handle_all(&mut app, &[Action::ScrollGrid(1)]);
        assert_eq!(app.first_row(), 1);

        for action in [Action::Up, Action::Back, Action::ToggleInfo] {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            assert_eq!(app.first_row(), 1, "{action:?}");
        }
        assert_eq!(app.zone(), Some(Zone::Series));
    }

    #[test]
    fn pages_in_the_pills_keep_a_dragged_series_row() {
        let [_, mut app, _] = each_zone_of_b_one_tile_across();
        assert_eq!(app.zone(), Some(Zone::Seasons));

        handle_all(&mut app, &[Action::ScrollTiles(1)]);
        assert_eq!(app.first_tile(), 2);

        for action in [Action::PageUp, Action::PageDown] {
            assert_eq!(app.handle(action), Vec::new(), "{action:?}");
            assert_eq!(app.first_tile(), 2, "{action:?}");
        }
        assert_eq!(app.zone(), Some(Zone::Seasons));
    }

    #[test]
    fn grid_drag_outside_the_grid_reaches_the_last_row() {
        let [series_row, pills, _] = each_zone();
        for mut app in [series_row, pills] {
            let zone = app.zone();

            assert_eq!(app.handle(Action::ScrollGrid(5)), Vec::new(), "{zone:?}");

            assert_eq!(app.first_row(), 2, "{zone:?}");
            assert_eq!(app.zone(), zone);
            assert_eq!(app.card(), Some(1), "{zone:?}");
        }
    }

    #[test]
    fn grid_drag_stops_on_the_first_row_and_a_full_last_page() {
        let mut app = grid(12, 2, 2);

        handle_all(&mut app, &[Action::ScrollGrid(3)]);
        assert_eq!(app.first_row(), 3);

        handle_all(&mut app, &[Action::ScrollGrid(3)]);
        assert_eq!(app.first_row(), 4);

        handle_all(&mut app, &[Action::ScrollGrid(i32::MAX)]);
        assert_eq!(app.first_row(), 4);

        handle_all(&mut app, &[Action::ScrollGrid(-1)]);
        assert_eq!(app.first_row(), 3);

        handle_all(&mut app, &[Action::ScrollGrid(i32::MIN)]);
        assert_eq!(app.first_row(), 0);
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn tile_drag_end_selects_the_left_middle_tile() {
        let cases: [(usize, &[Action], usize); 3] = [
            (4, &[Action::ScrollTiles(5)], 6),
            (3, &[Action::ScrollTiles(4)], 5),
            (
                4,
                &[
                    Action::PageDown,
                    Action::PageDown,
                    Action::PageDown,
                    Action::ScrollTiles(-6),
                ],
                1,
            ),
        ];
        for (tiles, drag, series) in cases {
            let mut app = series_row(10, tiles);
            handle_all(&mut app, drag);
            let first_tile = app.first_tile();

            assert_eq!(app.handle(Action::TilesDragEnded), Vec::new());

            assert_eq!(app.zone(), Some(Zone::Series), "{drag:?}");
            assert_eq!(app.selected_series(), Some(series), "{drag:?}");
            assert_eq!(app.first_tile(), first_tile, "{drag:?}");
        }
    }

    #[test]
    fn tile_drag_end_starts_the_new_series_on_its_first_season() {
        let [mut app, ..] = each_zone_of_b_one_tile_across();
        handle_all(&mut app, &[Action::ScrollTiles(1)]);

        handle_all(&mut app, &[Action::TilesDragEnded]);

        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.selected_series(), Some(2));
        assert_eq!(app.selected_season(), Some(0));
        assert_eq!(app.card(), None);
        assert_eq!(app.first_tile(), 2);
    }

    #[test]
    fn tile_drag_end_with_the_selected_tile_visible_keeps_it() {
        let mut app = series_row(10, 4);
        handle_all(&mut app, &[Action::Right, Action::ScrollTiles(1)]);
        let before = focus(&app);
        assert_eq!(app.first_tile(), 1);

        handle_all(&mut app, &[Action::TilesDragEnded]);

        assert_eq!(focus(&app), before);
    }

    #[test]
    fn tile_drag_end_outside_the_series_row_keeps_the_focus() {
        for mut app in each_zone_of_b_one_tile_across().into_iter().skip(1) {
            handle_all(&mut app, &[Action::ScrollTiles(1)]);
            let before = focus(&app);

            handle_all(&mut app, &[Action::TilesDragEnded]);

            assert_eq!(focus(&app), before);
        }
    }

    #[test]
    fn grid_drag_end_focuses_the_middle_visible_row() {
        let cases: [(usize, &[Action], usize); 3] = [
            (4, &[Action::ScrollGrid(5)], 19),
            (3, &[Action::ScrollGrid(5)], 19),
            (
                4,
                &[
                    Action::PageDown,
                    Action::PageDown,
                    Action::PageDown,
                    Action::ScrollGrid(-6),
                ],
                4,
            ),
        ];
        for (rows, drag, card) in cases {
            let mut app = grid(30, 3, rows);
            handle_all(&mut app, &[Action::Right]);
            handle_all(&mut app, drag);
            let first_row = app.first_row();

            assert_eq!(app.handle(Action::GridDragEnded), Vec::new());

            assert_eq!(app.zone(), Some(Zone::Grid), "{drag:?}");
            assert_eq!(app.card(), Some(card), "{drag:?}");
            assert_eq!(app.first_row(), first_row, "{drag:?}");
        }
    }

    #[test]
    fn grid_drag_end_takes_the_last_card_of_a_shorter_middle_row() {
        let mut app = grid(8, 3, 1);
        handle_all(
            &mut app,
            &[Action::Right, Action::Right, Action::ScrollGrid(2)],
        );
        assert_eq!(app.first_row(), 2);

        handle_all(&mut app, &[Action::GridDragEnded]);

        assert_eq!(app.card(), Some(7));
    }

    #[test]
    fn grid_drag_end_with_the_focused_card_visible_keeps_it() {
        let mut app = grid(30, 3, 4);
        handle_all(
            &mut app,
            &[
                Action::Right,
                Action::Down,
                Action::Down,
                Action::Down,
                Action::Down,
            ],
        );
        assert_eq!((app.card(), app.first_row()), (Some(13), 1));
        handle_all(&mut app, &[Action::ScrollGrid(1)]);
        let before = focus(&app);

        handle_all(&mut app, &[Action::GridDragEnded]);

        assert_eq!(focus(&app), before);
    }

    #[test]
    fn grid_drag_end_outside_the_grid_keeps_the_focus() {
        for mut app in each_zone().into_iter().take(2) {
            handle_all(&mut app, &[Action::ScrollGrid(1)]);
            let before = focus(&app);

            handle_all(&mut app, &[Action::GridDragEnded]);

            assert_eq!(focus(&app), before);
        }
    }

    #[test]
    fn drags_while_playing_have_no_effect() {
        let mut app = grid(30, 3, 2);
        app.set_layout(Layout {
            tiles: 1,
            columns: 3,
            rows: 2,
        });
        let _ = app.handle(Action::Confirm);
        let before = focus(&app);

        handle_all(
            &mut app,
            &[
                Action::ScrollTiles(1),
                Action::ScrollGrid(5),
                Action::TilesDragEnded,
                Action::GridDragEnded,
            ],
        );

        assert_eq!(focus(&app), before);
        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn drags_without_a_zone_have_no_effect() {
        for mut app in [App::new(Path::new("/media"), None), scanned(&[])] {
            handle_all(
                &mut app,
                &[
                    Action::ScrollTiles(1),
                    Action::ScrollGrid(1),
                    Action::TilesDragEnded,
                    Action::GridDragEnded,
                ],
            );

            assert_eq!(app.zone(), None);
            assert_eq!(app.card(), None);
            assert_eq!(app.first_tile(), 0);
            assert_eq!(app.first_row(), 0);
        }
    }

    #[test]
    fn series_row_hints_are_episodes_page_quit() {
        let app = library();

        assert_eq!(app.hints(), &[EPISODES, PAGE, QUIT]);
    }

    #[test]
    fn pill_hints_are_episodes_back() {
        let mut app = library();
        handle_all(&mut app, &[Action::Right, Action::Down]);

        assert_eq!(app.zone(), Some(Zone::Seasons));
        assert_eq!(app.hints(), &[EPISODES, BACK]);
    }

    #[test]
    fn grid_hints_are_play_page_watched_back() {
        let app = grid(3, 2, 1);

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.hints(), &[PLAY, PAGE, WATCHED, BACK]);
    }

    #[test]
    fn grid_hints_read_unwatched_on_a_watched_card() {
        let mut app = grid(3, 2, 1);
        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(app.hints(), &[PLAY, PAGE, UNWATCHED, BACK]);
    }

    #[test]
    fn toggle_watched_turns_the_grid_hint_to_unwatched_and_back() {
        let mut app = grid(3, 2, 1);

        let _ = app.handle(Action::ToggleWatched);
        assert_eq!(app.hints(), &[PLAY, PAGE, UNWATCHED, BACK]);

        let _ = app.handle(Action::ToggleWatched);
        assert_eq!(app.hints(), &[PLAY, PAGE, WATCHED, BACK]);
    }

    #[test]
    fn grid_hints_follow_the_focused_card() {
        let mut app = grid(3, 3, 1);
        let _ = app.handle(Action::ToggleWatched);
        assert_eq!(app.hints(), &[PLAY, PAGE, UNWATCHED, BACK]);

        handle_all(&mut app, &[Action::Right]);
        assert_eq!(app.card(), Some(1));
        assert_eq!(app.hints(), &[PLAY, PAGE, WATCHED, BACK]);

        handle_all(&mut app, &[Action::Left]);
        assert_eq!(app.hints(), &[PLAY, PAGE, UNWATCHED, BACK]);
    }

    #[test]
    fn grid_hints_read_unwatched_on_a_watched_card_that_is_also_unfinished() {
        let entry = Entry {
            watched: true,
            position: Some(300),
            duration: Some(1400),
            ..Entry::default()
        };
        let mut app = grid(3, 2, 1);
        app.set_progress(store_of(&[("S/S - 01.mkv", entry)]));

        assert_eq!(app.hints(), &[PLAY, PAGE, UNWATCHED, BACK]);
    }

    #[test]
    fn grid_hints_read_watched_on_an_unfinished_card_that_is_not_watched() {
        let entry = Entry {
            position: Some(300),
            duration: Some(1400),
            last_played: Some(5),
            ..Entry::default()
        };
        let mut app = grid(3, 2, 1);
        app.set_progress(store_of(&[("S/S - 01.mkv", entry)]));

        assert_eq!(app.hints(), &[PLAY, PAGE, WATCHED, BACK]);
    }

    #[test]
    fn hint_glyphs_and_labels_follow_fr_12_and_fr_18() {
        let hints = [
            EPISODES, PLAY, PAGE, WATCHED, UNWATCHED, BACK, QUIT, SELECT, CANCEL,
        ]
        .map(|hint| (hint.glyph, hint.label));

        assert_eq!(
            hints,
            [
                ("A", "Episodes"),
                ("A", "Play"),
                ("LB RB", "Page"),
                ("X", "Watched"),
                ("X", "Unwatched"),
                ("B", "Back"),
                ("B", "Quit"),
                ("A", "Select"),
                ("B", "Cancel"),
            ]
        );
    }

    #[test]
    fn grid_hints_on_unwatched_and_watched_cards_form_a_steady_row() {
        assert_steady(&[GRID_HINTS, GRID_HINTS_ON_WATCHED]);
        assert_eq!(
            [GRID_HINTS[2].rooms, GRID_HINTS_ON_WATCHED[2].rooms],
            [["Watched", "Unwatched"]; 2]
        );
    }

    #[test]
    fn hints_outside_the_grid_keep_no_room() {
        for hint in [EPISODES, PLAY, PAGE, BACK, QUIT, SELECT, CANCEL] {
            assert!(hint.rooms.is_empty(), "{hint:?}");
        }
    }

    #[test]
    #[should_panic(expected = "does not keep room for exactly the labels")]
    fn a_changing_slot_whose_hint_keeps_no_room_is_not_steady() {
        let no_room = Hint {
            rooms: &[],
            ..WATCHED
        };
        assert_steady(&[&[no_room], &[UNWATCHED]]);
    }

    #[test]
    #[should_panic(expected = "does not keep room for exactly the labels")]
    fn a_hint_that_keeps_room_for_only_some_labels_of_its_slot_is_not_steady() {
        let one_label = Hint {
            rooms: &["Watched"],
            ..WATCHED
        };
        assert_steady(&[&[one_label], &[UNWATCHED]]);
    }

    #[test]
    #[should_panic(expected = "does not keep room for exactly the labels")]
    fn a_hint_that_keeps_room_for_a_label_its_slot_never_shows_is_not_steady() {
        let extra_label = Hint {
            rooms: &["Watched", "Unwatched", "Seen"],
            ..WATCHED
        };
        assert_steady(&[&[extra_label], &[UNWATCHED]]);
    }

    #[test]
    fn no_zone_shows_only_quit() {
        for app in [App::new(Path::new("/media"), None), scanned(&[])] {
            assert_eq!(app.hints(), &[QUIT]);
        }
    }

    #[test]
    fn the_quit_dialog_hints_are_select_and_cancel() {
        let mut series_row = library();
        let mut scanning = App::new(Path::new("/media"), None);
        let mut empty = scanned(&[]);
        for app in [&mut series_row, &mut scanning, &mut empty] {
            let _ = app.handle(Action::Back);
            assert!(app.quit_dialog().is_some());
            assert_eq!(app.hints(), &[SELECT, CANCEL]);

            let _ = app.handle(Action::Right);
            assert_eq!(app.hints(), &[SELECT, CANCEL]);
        }
    }

    #[test]
    fn closing_the_quit_dialog_brings_back_the_hints_behind_it() {
        let mut app = library();
        handle_all(&mut app, &[Action::Back, Action::Back]);

        assert_eq!(app.quit_dialog(), None);
        assert_eq!(app.hints(), &[EPISODES, PAGE, QUIT]);
    }

    #[test]
    fn position_counts_the_focused_card_in_its_season() {
        let mut app = grid(28, 2, 3);
        handle_all(&mut app, &[Action::Down, Action::Down, Action::Right]);

        assert_eq!(app.card(), Some(5));
        assert_eq!(app.position().as_deref(), Some("6 of 28"));
    }

    #[test]
    fn position_shows_only_while_the_grid_has_focus() {
        let mut app = library();
        handle_all(&mut app, &[Action::Down, Action::Down]);
        assert_eq!(app.position().as_deref(), Some("2 of 2"));

        handle_all(&mut app, &[Action::Back]);
        assert_eq!(app.zone(), Some(Zone::Series));
        assert_eq!(app.card(), Some(1));
        assert_eq!(app.position(), None);

        handle_all(&mut app, &[Action::Right, Action::Down]);
        assert_eq!(app.zone(), Some(Zone::Seasons));
        assert_eq!(app.position(), None);
    }

    #[test]
    fn no_zone_shows_no_position() {
        for app in [App::new(Path::new("/media"), None), scanned(&[])] {
            assert_eq!(app.position(), None);
        }
    }

    fn tile_names(app: &App) -> Vec<String> {
        app.tiles().into_iter().map(|tile| tile.name).collect()
    }

    fn focused_tiles(app: &App) -> Vec<String> {
        app.tiles()
            .into_iter()
            .filter(|tile| tile.focused)
            .map(|tile| tile.name)
            .collect()
    }

    #[test]
    fn tiles_show_one_page_from_the_first_tile() {
        let mut app = series_row(10, 3);
        handle_all(&mut app, &[Action::PageDown]);

        assert_eq!(app.first_tile(), 1);
        assert_eq!(tile_names(&app), ["S01", "S02", "S03"]);
        assert_eq!(focused_tiles(&app), ["S03"]);
    }

    #[test]
    fn tiles_stop_after_the_last_series() {
        let mut app = library();
        app.set_layout(Layout {
            tiles: 5,
            columns: 1,
            rows: 1,
        });

        assert_eq!(tile_names(&app), ["A", "B", "C"]);
    }

    #[test]
    fn tiles_show_each_short_meta_and_each_tint() {
        let mut app = library();
        app.set_layout(Layout {
            tiles: 3,
            columns: 1,
            rows: 1,
        });
        let tiles = app.tiles();
        let tints: Vec<usize> = app
            .shows()
            .unwrap()
            .series
            .iter()
            .map(|series| series.tint)
            .collect();

        assert_eq!(
            tiles
                .iter()
                .map(|tile| tile.meta.as_str())
                .collect::<Vec<_>>(),
            ["2 episodes", "2 seasons", "1 episode"]
        );
        assert_eq!(
            tiles.iter().map(|tile| tile.tint).collect::<Vec<_>>(),
            tints
        );
    }

    #[test]
    fn tiles_show_each_series_progress_label_and_check() {
        let entries = [
            (
                "A/A - 01.mkv",
                Entry {
                    watched: true,
                    last_played: Some(1),
                    ..Entry::default()
                },
            ),
            (
                "B/B - 01.mkv",
                Entry {
                    watched: true,
                    last_played: Some(2),
                    ..Entry::default()
                },
            ),
        ];
        let app = scanned_after_progress(
            &[
                "/media/A/A - 01.mkv",
                "/media/B/B - 01.mkv",
                "/media/B/B - 02.mkv",
                "/media/C/C - 01.mkv",
                "/media/C/C - 02.mkv",
            ],
            4,
            &entries,
        );

        let tiles: Vec<(String, bool)> = app
            .tiles()
            .into_iter()
            .map(|tile| (tile.meta, tile.watched))
            .collect();

        assert_eq!(
            tiles,
            [
                ("Watched".to_owned(), true),
                ("S1, E2".to_owned(), false),
                ("2 episodes".to_owned(), false),
            ]
        );
    }

    #[test]
    fn a_one_video_series_tile_shows_its_next_up_label() {
        let unfinished = Entry {
            position: Some(4200),
            duration: Some(5540),
            played: true,
            last_played: Some(1),
            ..Entry::default()
        };
        let app =
            scanned_after_progress(&["/media/A/A - 01.mkv"], 1, &[("A/A - 01.mkv", unfinished)]);

        let tile = app.tiles().remove(0);

        assert_eq!((tile.meta.as_str(), tile.watched), ("S1, E1", false));
    }

    #[test]
    fn tiles_follow_the_store_as_a_card_is_marked() {
        let mut app = scanned_after_progress(&["/media/A/A - 01.mkv"], 1, &[]);
        let tile = |app: &App| {
            let tile = app.tiles().remove(0);
            (tile.meta, tile.watched)
        };

        assert_eq!(tile(&app), ("1 episode".to_owned(), false));

        handle_all(&mut app, &[Action::Down]);
        assert_eq!(
            app.handle(Action::ToggleWatched),
            [
                Command::SaveProgress,
                Command::ProgressMarked(Mark::Watched)
            ]
        );
        assert_eq!(tile(&app), ("Watched".to_owned(), true));

        assert_eq!(
            app.handle(Action::ToggleWatched),
            [
                Command::SaveProgress,
                Command::ProgressMarked(Mark::Unwatched)
            ]
        );
        assert_eq!(tile(&app), ("1 episode".to_owned(), false));
    }

    #[test]
    fn tiles_mark_the_selected_tile_only_while_the_series_row_has_focus() {
        let [series, seasons, grid] = each_zone_of_b();

        assert_eq!(focused_tiles(&series), ["B"]);
        assert_eq!(focused_tiles(&seasons), Vec::<String>::new());
        assert_eq!(focused_tiles(&grid), Vec::<String>::new());
    }

    #[test]
    fn pills_list_the_seasons_and_mark_the_selected_one() {
        for app in each_zone_of_b() {
            let pills = app.pills();

            assert_eq!(
                pills
                    .iter()
                    .map(|pill| pill.name.as_str())
                    .collect::<Vec<_>>(),
                ["Season 1", "Season 2"]
            );
            assert_eq!(
                pills.iter().map(|pill| pill.selected).collect::<Vec<_>>(),
                [false, true]
            );
        }
    }

    #[test]
    fn pills_mark_the_selected_pill_focused_only_while_the_pills_have_focus() {
        for app in each_zone_of_b() {
            let focused: Vec<bool> = app.pills().iter().map(|pill| pill.focused).collect();
            let expected = [false, app.zone() == Some(Zone::Seasons)];

            assert_eq!(focused, expected, "{:?}", app.zone());
        }
    }

    #[test]
    fn a_series_with_one_season_shows_no_pills() {
        let mut app = library();
        handle_all(&mut app, &[Action::Down]);

        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.pills(), Vec::new());
    }

    fn card_titles(app: &App) -> Vec<String> {
        app.cards().into_iter().map(|card| card.title).collect()
    }

    #[test]
    fn cards_show_whole_rows_from_the_first_row() {
        let mut app = grid(10, 2, 2);
        handle_all(&mut app, &[Action::Down, Action::Down, Action::Down]);

        assert_eq!(app.first_row(), 2);
        assert_eq!(
            card_titles(&app),
            ["Episode 5", "Episode 6", "Episode 7", "Episode 8"]
        );
    }

    #[test]
    fn cards_stop_after_the_last_episode() {
        let mut app = grid(5, 2, 2);
        handle_all(&mut app, &[Action::Down, Action::Down]);

        assert_eq!(app.first_row(), 1);
        assert_eq!(card_titles(&app), ["Episode 3", "Episode 4", "Episode 5"]);
    }

    #[test]
    fn cards_mark_only_the_focused_card() {
        let mut app = grid(6, 2, 3);
        handle_all(&mut app, &[Action::Down, Action::Right]);

        let focused: Vec<bool> = app.cards().iter().map(|card| card.focused).collect();

        assert_eq!(focused, [false, false, false, true, false, false]);
    }

    #[test]
    fn cards_show_no_focus_outside_the_grid() {
        for app in each_zone() {
            let focused = app.cards().iter().filter(|card| card.focused).count();
            let expected = usize::from(app.zone() == Some(Zone::Grid));

            assert_eq!(app.card(), Some(1), "{:?}", app.zone());
            assert_eq!(focused, expected, "{:?}", app.zone());
        }
    }

    #[test]
    fn cards_show_the_overline_title_and_meta() {
        let mut app = App::new(Path::new("/media"), None);
        app.finish_scan(vec![Video::new(
            Path::new("/media"),
            PathBuf::from("/media/S/S - 07.mkv"),
            512,
        )]);
        handle_all(&mut app, &[Action::Down]);

        assert_eq!(
            app.cards(),
            [CardView {
                overline: "EP 07".to_owned(),
                title: "Episode 7".to_owned(),
                meta: "512 B".to_owned(),
                watched: false,
                progress: None,
                focused: true,
            }]
        );
    }

    /// The `(watched, progress)` of every card `app` shows.
    fn card_progress(app: &App) -> Vec<(bool, Option<f32>)> {
        app.cards()
            .iter()
            .map(|card| (card.watched, card.progress))
            .collect()
    }

    fn unfinished(position: u32, duration: u32) -> Entry {
        Entry {
            position: Some(position),
            duration: Some(duration),
            ..Entry::default()
        }
    }

    #[test]
    fn a_card_with_no_entry_is_new() {
        let app = grid(2, 2, 1);

        assert_eq!(card_progress(&app), [(false, None), (false, None)]);
    }

    #[test]
    fn an_unfinished_card_shows_the_share_of_the_duration_watched() {
        let mut app = grid(3, 3, 1);
        app.set_progress(store_of(&[("S/S - 02.mkv", unfinished(300, 1200))]));

        assert_eq!(
            card_progress(&app),
            [(false, None), (false, Some(0.25)), (false, None)]
        );
    }

    #[test]
    fn a_watched_card_hands_a_full_bar() {
        let mut app = grid(3, 3, 1);
        let marked_before_any_play = Entry {
            watched: true,
            ..Entry::default()
        };
        let played = Entry {
            duration: Some(1200),
            ..marked_before_any_play
        };
        app.set_progress(store_of(&[
            ("S/S - 01.mkv", played),
            ("S/S - 02.mkv", marked_before_any_play),
        ]));

        assert_eq!(
            card_progress(&app),
            [(true, Some(1.0)), (true, Some(1.0)), (false, None)]
        );
    }

    #[test]
    fn a_watched_and_unfinished_card_shows_both() {
        let mut app = grid(2, 2, 1);
        let rewatch = Entry {
            watched: true,
            ..unfinished(600, 1200)
        };
        app.set_progress(store_of(&[("S/S - 01.mkv", rewatch)]));

        assert_eq!(card_progress(&app), [(true, Some(0.5)), (false, None)]);
    }

    #[test]
    fn a_position_with_no_known_duration_shows_no_progress() {
        let mut app = grid(3, 3, 1);
        let no_duration = Entry {
            position: Some(300),
            ..Entry::default()
        };
        app.set_progress(store_of(&[
            ("S/S - 01.mkv", no_duration),
            ("S/S - 02.mkv", unfinished(300, 0)),
        ]));

        assert_eq!(
            card_progress(&app),
            [(false, None), (false, None), (false, None)]
        );
    }

    #[test]
    fn a_position_past_the_duration_shows_a_full_bar() {
        let mut app = grid(1, 1, 1);
        app.set_progress(store_of(&[("S/S - 01.mkv", unfinished(1300, 1200))]));

        assert_eq!(card_progress(&app), [(false, Some(1.0))]);
    }

    #[test]
    fn cards_read_the_entry_of_their_own_episode_after_the_grid_scrolls() {
        let mut app = grid(4, 2, 1);
        app.set_progress(store_of(&[("S/S - 03.mkv", unfinished(600, 1200))]));
        assert_eq!(card_progress(&app), [(false, None), (false, None)]);

        handle_all(&mut app, &[Action::Down]);

        assert_eq!(app.first_row(), 1);
        assert_eq!(card_progress(&app), [(false, Some(0.5)), (false, None)]);
    }

    #[test]
    fn cards_read_the_entry_of_their_episode_in_a_later_season_of_a_later_series() {
        let mut app = a_then_two_seasons(&[(SEASON_2_EPISODE_2, unfinished(300, 1200))]);

        handle_all(&mut app, &[Action::Right, Action::Down, Action::Right]);

        assert!(app.pills()[1].selected);
        assert_eq!(
            card_progress(&app),
            [(false, None), (false, Some(0.25)), (false, None)]
        );
    }

    #[test]
    fn cards_follow_the_store_as_a_card_is_marked() {
        let mut app = grid(2, 2, 1);
        app.set_progress(store_of(&[("S/S - 01.mkv", unfinished(300, 1200))]));
        assert_eq!(card_progress(&app), [(false, Some(0.25)), (false, None)]);

        let _ = app.handle(Action::ToggleWatched);

        assert_eq!(card_progress(&app), [(true, Some(1.0)), (false, None)]);
    }

    #[test]
    fn a_card_without_an_overline_shows_an_empty_one() {
        let mut app = scanned(&["/media/Akira.mkv"]);
        handle_all(&mut app, &[Action::Down]);

        let cards = app.cards();

        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].title, "Akira");
        assert_eq!(cards[0].overline, "");
    }

    #[test]
    fn selected_name_and_meta_follow_the_selected_series() {
        let mut app = library();
        assert_eq!(
            (app.selected_name(), app.selected_meta()),
            ("A", "2 episodes")
        );

        handle_all(&mut app, &[Action::Right]);

        assert_eq!(
            (app.selected_name(), app.selected_meta()),
            ("B", "2 seasons · 2 episodes")
        );
    }

    #[test]
    fn no_zone_shows_no_tiles_pills_cards_or_name() {
        for app in [App::new(Path::new("/media"), None), scanned(&[])] {
            assert_eq!(app.tiles(), Vec::new());
            assert_eq!(app.pills(), Vec::new());
            assert_eq!(app.cards(), Vec::new());
            assert_eq!(app.selected_name(), "");
            assert_eq!(app.selected_meta(), "");
        }
    }
}
