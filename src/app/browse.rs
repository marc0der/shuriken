//! Focus and selection on the browse screen: the series row, the season pills and the episode
//! grid.

use super::{Action, App, Command};
use crate::shows::{Episode, Season, Shows};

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

    /// Selects `series` with its first season, and no card focused yet.
    fn select_series(&mut self, series: usize) {
        self.series = series;
        self.season = 0;
        self.card = None;
    }

    /// Focuses the card last focused in the selected season, or its first card.
    fn enter_grid(&mut self) {
        self.zone = Some(Zone::Grid);
        self.card = Some(self.card.unwrap_or(0));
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

    pub(super) fn handle_browse(&mut self, action: Action) -> Vec<Command> {
        match (self.browse.zone, action) {
            (Some(Zone::Series), Action::Left) => {
                if let Some(previous) = self.browse.series.checked_sub(1) {
                    self.browse.select_series(previous);
                }
            }
            (Some(Zone::Series), Action::Right) => {
                let next = self.browse.series + 1;
                if next < self.series_count() {
                    self.browse.select_series(next);
                }
            }
            (Some(Zone::Series), Action::Down) => {
                if self.selected_seasons().len() > 1 {
                    self.browse.zone = Some(Zone::Seasons);
                } else {
                    self.browse.enter_grid();
                }
            }
            (Some(Zone::Grid), Action::Confirm) => return self.play_focused_card(),
            _ => {}
        }
        Vec::new()
    }

    /// Moves the focus from the played card to the next one, or keeps it on the season's last.
    pub(super) fn focus_next_card(&mut self) {
        let Some(last) = self.selected_episodes().len().checked_sub(1) else {
            return;
        };
        if let Some(card) = self.browse.card {
            self.browse.card = Some((card + 1).min(last));
        }
    }

    fn play_focused_card(&mut self) -> Vec<Command> {
        let Some(video) = self
            .browse
            .card
            .and_then(|card| self.selected_episodes().get(card))
            .map(|episode| episode.video)
        else {
            return Vec::new();
        };
        self.start_playback(video)
    }

    fn series_count(&self) -> usize {
        self.shows.as_ref().map_or(0, |shows| shows.series.len())
    }

    fn selected_seasons(&self) -> &[Season] {
        self.shows
            .as_ref()
            .and_then(|shows| shows.series.get(self.browse.series))
            .map_or(&[], |series| series.seasons.as_slice())
    }

    fn selected_episodes(&self) -> &[Episode] {
        self.selected_seasons()
            .get(self.browse.season)
            .map_or(&[], |season| season.episodes.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::app::Screen;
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
            vec![Command::Play(PathBuf::from("/media/A/A - 01.mkv"))]
        );
        assert_eq!(app.screen(), Screen::Playing);
        assert_eq!(app.zone(), Some(Zone::Grid));
        assert_eq!(app.card(), Some(0));
    }

    #[test]
    fn moves_without_a_zone_have_no_effect() {
        for mut app in [App::new(Path::new("/media")), scanned(&[])] {
            handle_all(
                &mut app,
                &[Action::Left, Action::Right, Action::Down, Action::Confirm],
            );

            assert_eq!(app.zone(), None);
            assert_eq!(app.card(), None);
            assert_eq!(app.screen(), Screen::Browse);
        }
    }
}
