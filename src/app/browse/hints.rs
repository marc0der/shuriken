//! The hint bar's controls on the browse screen.

use super::Zone;
use crate::app::App;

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

pub(super) const EPISODES: Hint = Hint {
    glyph: "A",
    label: "Episodes",
    rooms: &[],
};
pub(super) const OPEN: Hint = Hint {
    glyph: "A",
    label: "Open",
    rooms: &[],
};
pub(super) const PLAY: Hint = Hint {
    glyph: "A",
    label: "Play",
    rooms: &[],
};
pub(super) const PAGE: Hint = Hint {
    glyph: "LB RB",
    label: "Page",
    rooms: &[],
};
pub(super) const WATCHED: Hint = Hint {
    glyph: "X",
    label: "Watched",
    rooms: X_LABELS,
};
pub(super) const UNWATCHED: Hint = Hint {
    glyph: "X",
    label: "Unwatched",
    rooms: X_LABELS,
};
pub(super) const BACK: Hint = Hint {
    glyph: "B",
    label: "Back",
    rooms: &[],
};
pub(super) const QUIT: Hint = Hint {
    glyph: "B",
    label: "Quit",
    rooms: &[],
};
pub(super) const SELECT: Hint = Hint {
    glyph: "A",
    label: "Select",
    rooms: &[],
};
pub(super) const CANCEL: Hint = Hint {
    glyph: "B",
    label: "Cancel",
    rooms: &[],
};

/// The hints on a series tile of a shelf row, which A opens
/// (`specs/026-home-screen.md`, FR-12).
pub(super) const SHELF_SERIES_HINTS: &[Hint] = &[OPEN, PAGE, QUIT];
/// The hints on a series tile of Continue watching, which A plays (`specs/026-home-screen.md`,
/// FR-12).
pub(super) const CONTINUE_SERIES_HINTS: &[Hint] = &[PLAY, PAGE, QUIT];
/// The hints on an unwatched film tile (`specs/026-home-screen.md`, FR-12).
pub(super) const FILM_HINTS: &[Hint] = &[PLAY, PAGE, WATCHED, QUIT];
/// The hints on a watched film tile: with [`FILM_HINTS`], the film tile's steady row
/// (`specs/026-home-screen.md`, FR-12).
pub(super) const FILM_HINTS_ON_WATCHED: &[Hint] = &[PLAY, PAGE, UNWATCHED, QUIT];

/// The grid's hints on an unwatched card (`specs/007-watch-progress.md`, FR-18).
pub(super) const GRID_HINTS: &[Hint] = &[PLAY, PAGE, WATCHED, BACK];
/// The grid's hints on a watched card: with [`GRID_HINTS`], the grid's steady row
/// (`specs/018-steady-hints.md`, FR-5).
pub(super) const GRID_HINTS_ON_WATCHED: &[Hint] = &[PLAY, PAGE, UNWATCHED, BACK];

impl App {
    /// The hint bar's controls: the quit dialog's while it shows, else the focused zone's, and
    /// B Quit alone without a zone. On the home screen the focused tile's kind picks them.
    #[must_use]
    pub fn hints(&self) -> &'static [Hint] {
        if self.quit_dialog.is_some() {
            return &[SELECT, CANCEL];
        }
        match self.browse.zone {
            None => &[QUIT],
            Some(Zone::Series) => self.home_hints(),
            Some(Zone::Seasons) => &[EPISODES, BACK],
            Some(Zone::Grid) if self.focused_is_watched() => GRID_HINTS_ON_WATCHED,
            Some(Zone::Grid) => GRID_HINTS,
        }
    }

    fn home_hints(&self) -> &'static [Hint] {
        if self.on_film_tile() {
            if self.focused_is_watched() {
                FILM_HINTS_ON_WATCHED
            } else {
                FILM_HINTS
            }
        } else if self.on_continue_row() {
            CONTINUE_SERIES_HINTS
        } else {
            SHELF_SERIES_HINTS
        }
    }

    /// Whether the focused card, or the focused film tile's film, is marked watched.
    pub(super) fn focused_is_watched(&self) -> bool {
        self.focused_video()
            .and_then(|video| self.progress_of(video))
            .is_some_and(|entry| entry.watched)
    }
}

/// Panics unless `rows` form a steady row (`specs/018-steady-hints.md`, Terms): each slot holds
/// one glyph in every row, and each hint keeps room for every label its slot shows, and for no
/// label it never shows.
#[cfg(test)]
pub(in crate::app) fn assert_steady(rows: &[&[Hint]]) {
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
