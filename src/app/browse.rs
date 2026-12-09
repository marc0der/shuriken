//! Focus and selection on the browse screen: the series row, the season pills and the episode
//! grid.

use super::App;
use crate::shows::Shows;

/// A part of the browse screen that can hold the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Series,
    Seasons,
    Grid,
}

/// Which zone has the focus, and the series, season and card it selected.
#[derive(Debug, Default)]
pub(super) struct Browse {
    /// `None` while scanning and for an empty library.
    zone: Option<Zone>,
    series: usize,
    season: usize,
    /// The card last focused in the selected season, if any.
    card: Option<usize>,
}

impl Browse {
    /// The focus on the first series tile, or on nothing when `shows` has no series.
    pub(super) fn after_scan(shows: &Shows) -> Self {
        Self {
            zone: (!shows.series.is_empty()).then_some(Zone::Series),
            ..Self::default()
        }
    }
}

impl App {
    #[must_use]
    pub fn zone(&self) -> Option<Zone> {
        self.browse.zone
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
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::library::Video;

    fn scanned(paths: &[&str]) -> App {
        let mut app = App::new(Path::new("/media"));
        app.finish_scan(
            paths
                .iter()
                .map(|path| Video::new(Path::new("/media"), PathBuf::from(path), 0))
                .collect(),
        );
        app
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
    fn finished_scan_of_an_empty_folder_focuses_nothing() {
        let app = scanned(&[]);

        assert_eq!(app.zone(), None);
        assert_eq!(app.selected_series(), None);
        assert_eq!(app.selected_season(), None);
        assert_eq!(app.card(), None);
    }

    #[test]
    fn scanning_focuses_nothing() {
        let app = App::new(Path::new("/media"));

        assert_eq!(app.zone(), None);
        assert_eq!(app.selected_series(), None);
        assert_eq!(app.selected_season(), None);
        assert_eq!(app.card(), None);
    }
}
