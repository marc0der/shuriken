//! What the browse screen draws: the series tiles, the season pills, the episode cards and the
//! selected series' name and meta.

use std::ops::Range;

use super::home::Row;
use super::{Layout, Zone};
use crate::app::next_up::tile_label;
use crate::app::{App, osd};
use crate::progress::Entry;
use crate::shows::Series;

/// A series or film tile as the series row draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct TileView {
    pub name: String,
    /// The tile's label: a series' short meta or where its progress stands, and a film's year or
    /// file size.
    pub meta: String,
    /// Whether a check icon goes before `meta`: a series' `Watched` label, or a watched film.
    pub watched: bool,
    /// Whether the tile stands for a film.
    pub film: bool,
    /// How far a film's bar fills, as `CardView::progress` says for a card; `None` for a series
    /// and for a film that is new.
    pub progress: Option<f32>,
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

impl App {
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

    /// The focused row's visible tiles, from `first_tile`; none without a zone, and none focused
    /// while the quit dialog shows.
    #[must_use]
    pub fn tiles(&self) -> Vec<TileView> {
        if self.browse.zone.is_none() {
            return Vec::new();
        }
        self.browse
            .home
            .focused_row()
            .map_or_else(Vec::new, |row| self.row_tiles(row, self.tiles_hold_focus()))
    }

    /// Whether the focus is on the home screen's tiles, with no quit dialog over it.
    pub(super) fn tiles_hold_focus(&self) -> bool {
        self.browse.zone == Some(Zone::Series) && self.quit_dialog.is_none()
    }

    /// The tiles of `row` that show from its first tile, with its current tile focused when
    /// `focused`.
    pub(super) fn row_tiles(&self, row: &Row, focused: bool) -> Vec<TileView> {
        let first = row.first_shown(self.layout.tiles);
        self.tiles_at(row, first..first.saturating_add(self.layout.tiles), focused)
    }

    /// The tiles of `row` at `positions` among its items, with its current tile focused when
    /// `focused`.
    pub(super) fn tiles_at(
        &self,
        row: &Row,
        positions: Range<usize>,
        focused: bool,
    ) -> Vec<TileView> {
        let Some(shows) = &self.shows else {
            return Vec::new();
        };
        row.items
            .iter()
            .enumerate()
            .skip(positions.start)
            .take(positions.len())
            .filter_map(|(position, &index)| Some((position, shows.series.get(index)?)))
            .map(|(position, series)| {
                let label = tile_label(series, |video| self.progress_of(video));
                let film_entry = self.film_entry(series);
                TileView {
                    name: series.name.clone(),
                    meta: label.text,
                    watched: label.check || film_entry.is_some_and(|entry| entry.watched),
                    film: series.film,
                    progress: film_entry.and_then(card_bar),
                    tint: series.tint,
                    focused: focused && position == row.current,
                }
            })
            .collect()
    }

    /// What the store holds for the video of `series`, when it stands for a film.
    pub(super) fn film_entry(&self, series: &Series) -> Option<&Entry> {
        if !series.film {
            return None;
        }
        let episode = series.seasons.first()?.episodes.first()?;
        self.progress_of(episode.video)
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
}

/// How far the card's bar fills, from 0 to 1: full for a watched episode with no position, else
/// the share its saved position has watched; `None` without a position or a duration above 0.
fn card_bar(entry: &Entry) -> Option<f32> {
    let Some(position) = entry.position else {
        return entry.watched.then_some(1.0);
    };
    let duration = entry.duration.filter(|&seconds| seconds > 0)?;
    Some(osd::narrowed_share(
        (f64::from(position) / f64::from(duration)).clamp(0.0, 1.0),
    ))
}
