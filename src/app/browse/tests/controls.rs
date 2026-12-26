//! Every cell of the Controls by screen table, walked through `App::handle`
//! (`specs/026-home-screen.md`, Controls by screen).
//!
//! The table's long press on a pill has no action here: no gesture sees a press on a pill, and its
//! touch area reports `Action::TapSeason` on release, so it is `a_tap_on_a_pill_selects_its_season`.

use super::*;
use crate::app::Screen;
use crate::app::browse::home::RowId;

/// The key of `Trek`'s only episode, which the Continue watching row's fixture leaves unfinished.
const TREK_1: &str = "Anime/Trek/Trek - 01.mkv";

/// The second that playing `TREK_1` starts at: its saved position, 300 s, less the rewind
/// (`specs/007-watch-progress.md`, FR-8).
const TREK_RESUMES_AT: Option<u32> = Some(295);

/// The files below `/media`: the series `Show`, of three seasons of six episodes, and `Trek` and
/// `Wave`, of one episode each, in the shelf `Anime`, and the films Akira, Paprika and Perfect
/// Blue in the shelf `Films`.
fn library_files() -> Vec<String> {
    let mut files: Vec<String> = (1..=3)
        .flat_map(|season| {
            (1..=6).map(move |episode| {
                format!("/media/Anime/Show/Season {season}/Show - {episode:02}.mkv")
            })
        })
        .collect();
    files.extend(
        [
            "/media/Anime/Trek/Trek - 01.mkv",
            "/media/Anime/Wave/Wave - 01.mkv",
            "/media/Films/Akira (1988).mkv",
            "/media/Films/Paprika (2006).mkv",
            "/media/Films/Perfect Blue (1997).mkv",
        ]
        .map(String::from),
    );
    files
}

/// The library scanned with two tiles across, two cards across and two card rows, over the
/// progress `entries`.
fn scanned_library(entries: &[(&str, Entry)]) -> App {
    let files = library_files();
    let paths: Vec<&str> = files.iter().map(String::as_str).collect();
    scanned_after_progress(&paths, 2, entries)
}

/// The home screen, focused on the series tile `Show`, the first of the `Anime` row.
fn home() -> App {
    scanned_library(&[])
}

/// The home screen focused on the film tile Akira, the first of the `Films` row.
fn on_a_film() -> App {
    let mut app = home();
    handle_all(&mut app, &[Action::Down]);
    assert_eq!(focused_tile(&app).name, "Akira");
    app
}

/// The home screen focused on `Trek`, the only tile of the Continue watching row.
fn on_continue() -> App {
    let app = scanned_library(&[(TREK_1, unfinished(300, 1_200))]);
    assert_eq!(focused_row(&app), RowId::Continue);
    assert_eq!(focused_name(&app), "Trek");
    app
}

/// The series page of `Show` with its pills focused, on the second of its three seasons, whose
/// first card was the last that the grid focused.
fn pills() -> App {
    let mut app = home();
    handle_all(
        &mut app,
        &[
            Action::Confirm,
            Action::Up,
            Action::Right,
            Action::Down,
            Action::Up,
        ],
    );
    assert_eq!(
        (app.zone(), app.selected_season(), app.card()),
        (Some(Zone::Seasons), Some(1), Some(0))
    );
    app
}

/// The series page of `Show` with its grid focused, on the fourth card of its first season: the
/// second card of the second row.
fn grid() -> App {
    let mut app = home();
    handle_all(
        &mut app,
        &[Action::Confirm, Action::Right, Action::Right, Action::Right],
    );
    assert_eq!((app.zone(), app.card()), (Some(Zone::Grid), Some(3)));
    app
}

/// The home screen, the pills and the grid, each with its name.
fn each_screen() -> [(&'static str, App); 3] {
    [
        ("the home screen", home()),
        ("the pills", pills()),
        ("the grid", grid()),
    ]
}

/// The row of the home screen that holds the focused tile.
fn focused_row(app: &App) -> RowId {
    app.home()
        .rows
        .into_iter()
        .find(|row| row.tiles.iter().any(|tile| tile.focused))
        .map(|row| row.id)
        .expect("the home screen focuses a tile")
}

/// The focused tile of the home screen.
fn focused_tile(app: &App) -> TileView {
    app.home()
        .rows
        .into_iter()
        .flat_map(|row| row.tiles)
        .find(|tile| tile.focused)
        .expect("the home screen focuses a tile")
}

fn focused_name(app: &App) -> String {
    focused_tile(app).name
}

fn zone_and_season(app: &App) -> (Option<Zone>, Option<usize>) {
    (app.zone(), app.selected_season())
}

fn zone_and_card(app: &App) -> (Option<Zone>, Option<usize>) {
    (app.zone(), app.card())
}

fn focused_card(app: &App) -> CardView {
    app.cards()
        .into_iter()
        .find(|card| card.focused)
        .expect("the grid focuses a card")
}

/// What `seen` shows after each of `actions` in turn, none of which gives a player command.
fn trail<T>(app: &mut App, actions: &[Action], seen: impl Fn(&App) -> T) -> Vec<T> {
    actions
        .iter()
        .map(|&action| {
            handle_all(app, &[action]);
            seen(app)
        })
        .collect()
}

/// What a control with no effect leaves as it was: the focus, the page, the dialog, the screen,
/// the progress and the player's state.
fn state_of(app: &App) -> String {
    format!(
        "{:?} {:?} {:?} {:?} {} {} {} {} {:?}",
        focus(app),
        app.screen(),
        app.quit_dialog(),
        app.error(),
        app.page_key(),
        app.home_key(),
        app.volume(),
        app.info_visible(),
        app.progress_snapshot(),
    )
}

/// Plays `file` below `/media` from `start`.
fn play(file: &str, start: Option<u32>) -> Vec<Command> {
    vec![Command::Play(Path::new("/media").join(file), start)]
}

fn marks(mark: Mark) -> Vec<Command> {
    vec![Command::SaveProgress, Command::ProgressMarked(mark)]
}

mod home_screen {
    use super::*;

    #[test]
    fn left_and_right_move_one_tile_along_a_row() {
        let names = trail(
            &mut home(),
            &[
                Action::Right,
                Action::Right,
                Action::Right,
                Action::Left,
                Action::Left,
                Action::Left,
            ],
            focused_name,
        );

        assert_eq!(names, ["Trek", "Wave", "Wave", "Trek", "Show", "Show"]);
    }

    #[test]
    fn up_and_down_move_to_the_row_below_and_above() {
        let names = trail(
            &mut home(),
            &[Action::Down, Action::Down, Action::Up, Action::Up],
            focused_name,
        );

        assert_eq!(names, ["Akira", "Akira", "Show", "Show"]);
    }

    #[test]
    fn the_left_stick_moves_as_the_d_pad_does() {
        let names = trail(
            &mut home(),
            &[
                Action::MoveRight,
                Action::MoveDown,
                Action::MoveRight,
                Action::MoveLeft,
                Action::MoveUp,
            ],
            focused_name,
        );

        assert_eq!(names, ["Trek", "Akira", "Paprika", "Akira", "Trek"]);
    }

    #[test]
    fn the_page_keys_move_a_page_of_tiles_along_a_row() {
        let names = trail(
            &mut home(),
            &[
                Action::PageDown,
                Action::PageDown,
                Action::PageUp,
                Action::PageUp,
            ],
            focused_name,
        );

        assert_eq!(names, ["Wave", "Wave", "Show", "Show"]);
    }

    #[test]
    fn a_opens_the_page_of_a_series_tile_of_a_shelf_row() {
        let mut app = home();

        assert_eq!(app.handle(Action::Confirm), Vec::new());

        assert_eq!(zone_and_card(&app), (Some(Zone::Grid), Some(0)));
        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.selected_series(), Some(0));
    }

    #[test]
    fn a_plays_a_film_tile_and_opens_no_page() {
        let mut app = on_a_film();

        assert_eq!(
            app.handle(Action::Confirm),
            play("Films/Akira (1988).mkv", None)
        );

        assert_eq!(app.screen(), Screen::Playing);
        assert!(!app.page_open());
    }

    #[test]
    fn a_plays_the_next_up_of_a_series_tile_in_continue_watching_and_opens_no_page() {
        let mut app = on_continue();

        assert_eq!(app.handle(Action::Confirm), play(TREK_1, TREK_RESUMES_AT));

        assert_eq!(app.screen(), Screen::Playing);
        assert!(!app.page_open());
    }

    #[test]
    fn b_asks_to_quit_on_a_series_tile_a_film_tile_and_a_tile_in_continue_watching() {
        for (mut app, tile) in [
            (home(), "Show"),
            (on_a_film(), "Akira"),
            (on_continue(), "Trek"),
        ] {
            let focus_before = focus(&app);

            assert_eq!(app.handle(Action::Back), Vec::new(), "{tile}");

            assert_eq!(app.quit_dialog(), Some(QuitChoice::Cancel), "{tile}");
            assert_eq!(app.screen(), Screen::Browse, "{tile}");
            assert_eq!(focus(&app), focus_before, "{tile}");
        }
    }

    #[test]
    fn x_marks_a_film_tile_watched_and_then_unwatched_and_keeps_the_focus() {
        let mut app = on_a_film();

        assert_eq!(app.handle(Action::ToggleWatched), marks(Mark::Watched));
        assert!(focused_tile(&app).watched);
        assert_eq!(focused_name(&app), "Akira");

        assert_eq!(app.handle(Action::ToggleWatched), marks(Mark::Unwatched));
        assert!(!focused_tile(&app).watched);
        assert_eq!(focused_name(&app), "Akira");
    }

    #[test]
    fn x_has_no_effect_on_a_series_tile_of_a_shelf_row_or_of_continue_watching() {
        for (mut app, tile) in [(home(), "Show"), (on_continue(), "Trek")] {
            let before = state_of(&app);

            assert_eq!(app.handle(Action::ToggleWatched), Vec::new(), "{tile}");

            assert_eq!(state_of(&app), before, "{tile}");
            assert_eq!(focused_name(&app), tile);
        }
    }

    #[test]
    fn a_tap_on_a_series_tile_of_a_shelf_row_acts_as_a() {
        let mut app = home();

        assert_eq!(app.handle(Action::TapHomeTile(0, 1)), Vec::new());

        assert_eq!(zone_and_card(&app), (Some(Zone::Grid), Some(0)));
        assert_eq!(app.selected_series(), Some(1));
    }

    #[test]
    fn a_tap_on_a_film_tile_acts_as_a() {
        let mut app = home();

        assert_eq!(
            app.handle(Action::TapHomeTile(1, 1)),
            play("Films/Paprika (2006).mkv", None)
        );

        assert_eq!(app.screen(), Screen::Playing);
        assert!(!app.page_open());
    }

    #[test]
    fn a_tap_on_a_series_tile_in_continue_watching_acts_as_a() {
        let mut app = scanned_library(&[(TREK_1, unfinished(300, 1_200))]);
        handle_all(&mut app, &[Action::Down]);
        assert_eq!(focused_row(&app), RowId::Shelf(0));

        assert_eq!(
            app.handle(Action::TapHomeTile(0, 0)),
            play(TREK_1, TREK_RESUMES_AT)
        );

        assert!(!app.page_open());
    }

    #[test]
    fn a_long_press_on_a_film_tile_toggles_it_and_focuses_it() {
        let mut app = home();

        assert_eq!(
            app.handle(Action::LongPressTile(1, 1)),
            marks(Mark::Watched)
        );

        assert_eq!(app.screen(), Screen::Browse);
        assert!(!app.page_open());
        assert_eq!(focused_name(&app), "Paprika");
        assert!(focused_tile(&app).watched);
    }

    #[test]
    fn a_long_press_on_a_series_tile_changes_nothing_and_its_release_taps() {
        let mut app = home();
        let before = state_of(&app);

        assert_eq!(app.handle(Action::LongPressTile(0, 1)), Vec::new());
        assert_eq!(state_of(&app), before);

        assert_eq!(app.handle(Action::TapHomeTile(0, 1)), Vec::new());
        assert_eq!(app.selected_series(), Some(1));
        assert!(app.page_open());
    }

    #[test]
    fn a_second_tap_is_ignored_when_the_first_opened_a_series_page() {
        let mut app = home();
        handle_all(&mut app, &[Action::TapHomeTile(0, 0)]);
        let page = state_of(&app);

        assert_eq!(app.handle(Action::TapCard(0, 1)), Vec::new());
        assert_eq!(app.handle(Action::TapSeason(2)), Vec::new());

        assert_eq!(state_of(&app), page);
        assert_eq!(app.card(), Some(0));
        assert_eq!(app.selected_season(), Some(0));
    }

    #[test]
    fn a_second_tap_is_ignored_when_the_first_left_a_series_page() {
        let mut app = grid();
        handle_all(&mut app, &[Action::TapSeriesName]);
        assert!(!app.page_open());
        let on_the_home_screen = state_of(&app);

        assert_eq!(app.handle(Action::TapHomeTile(0, 1)), Vec::new());

        assert_eq!(state_of(&app), on_the_home_screen);
        assert_eq!(focused_name(&app), "Show");
    }

    #[test]
    fn a_tap_after_the_double_tap_window_acts() {
        let mut app = home();
        handle_all(&mut app, &[Action::TapHomeTile(0, 0)]);
        let_a_second_pass(&mut app);

        assert_eq!(app.handle(Action::TapSeason(2)), Vec::new());

        assert_eq!(zone_and_season(&app), (Some(Zone::Seasons), Some(2)));
    }

    /// The home screen focused on `Show` after B left its page from the grid, as when B comes
    /// while a card is held.
    fn left_the_grid() -> App {
        let mut app = grid();
        handle_all(&mut app, &[Action::Back]);
        assert!(!app.page_open());
        app
    }

    /// Asserts that a pill tap, a card tap and a long press on a card, each on a new `fixture`,
    /// change nothing and give no command.
    fn assert_pill_and_card_touches_change_nothing(fixture: fn() -> App, on: &str) {
        for action in [
            Action::TapSeason(1),
            Action::TapCard(0, 0),
            Action::LongPressCard(0, 0),
        ] {
            let mut app = fixture();
            let before = (state_of(&app), app.home());

            assert_eq!(app.handle(action), Vec::new(), "{action:?} on {on}");

            assert_eq!((state_of(&app), app.home()), before, "{action:?} on {on}");
        }
    }

    #[test]
    fn pill_and_card_touches_change_nothing_on_a_series_tile() {
        assert_pill_and_card_touches_change_nothing(home, "Show after the scan");
        assert_pill_and_card_touches_change_nothing(left_the_grid, "Show after Back");
    }

    #[test]
    fn pill_and_card_touches_change_nothing_on_a_film_tile_and_give_no_command() {
        assert_pill_and_card_touches_change_nothing(on_a_film, "Akira");
    }

    #[test]
    fn a_tap_on_the_series_name_keeps_the_home_screen_as_it_shows() {
        let mut app = home();
        let key = app.home_key();
        let before = state_of(&app);

        assert_eq!(app.handle(Action::TapSeriesName), Vec::new());

        assert_eq!(app.home_key(), key);
        assert_eq!(state_of(&app), before);
    }
}

mod pills {
    use super::*;

    #[test]
    fn left_and_right_select_the_previous_and_next_season() {
        let seen = trail(
            &mut pills(),
            &[
                Action::Left,
                Action::Left,
                Action::Right,
                Action::Right,
                Action::Right,
            ],
            zone_and_season,
        );

        let seasons = [0, 0, 1, 2, 2].map(|season| (Some(Zone::Seasons), Some(season)));
        assert_eq!(seen, seasons);
    }

    #[test]
    fn up_has_no_effect() {
        let mut app = pills();
        let before = state_of(&app);

        assert_eq!(app.handle(Action::Up), Vec::new());

        assert_eq!(state_of(&app), before);
    }

    #[test]
    fn down_enters_the_grid() {
        let mut app = pills();

        assert_eq!(app.handle(Action::Down), Vec::new());

        assert_eq!(zone_and_card(&app), (Some(Zone::Grid), Some(0)));
        assert_eq!(app.selected_season(), Some(1));
    }

    #[test]
    fn the_left_stick_moves_as_the_d_pad_does() {
        let seen = trail(
            &mut pills(),
            &[
                Action::MoveLeft,
                Action::MoveRight,
                Action::MoveRight,
                Action::MoveUp,
                Action::MoveDown,
            ],
            zone_and_season,
        );

        assert_eq!(
            seen,
            [
                (Some(Zone::Seasons), Some(0)),
                (Some(Zone::Seasons), Some(1)),
                (Some(Zone::Seasons), Some(2)),
                (Some(Zone::Seasons), Some(2)),
                (Some(Zone::Grid), Some(2)),
            ]
        );
    }

    #[test]
    fn the_page_keys_have_no_effect() {
        let mut app = pills();
        let before = state_of(&app);

        assert_eq!(app.handle(Action::PageUp), Vec::new());
        assert_eq!(app.handle(Action::PageDown), Vec::new());

        assert_eq!(state_of(&app), before);
    }

    #[test]
    fn a_enters_the_grid() {
        let mut app = pills();

        assert_eq!(app.handle(Action::Confirm), Vec::new());

        assert_eq!(zone_and_card(&app), (Some(Zone::Grid), Some(0)));
        assert_eq!(app.selected_season(), Some(1));
    }

    #[test]
    fn b_goes_to_the_home_screen() {
        let mut app = pills();

        assert_eq!(app.handle(Action::Back), Vec::new());

        assert_eq!(app.zone(), Some(Zone::Series));
        assert!(!app.page_open());
        assert_eq!(app.quit_dialog(), None);
        assert_eq!(focused_name(&app), "Show");
    }

    #[test]
    fn x_has_no_effect() {
        let mut app = pills();
        let before = state_of(&app);

        assert_eq!(app.handle(Action::ToggleWatched), Vec::new());

        assert_eq!(state_of(&app), before);
    }

    #[test]
    fn a_tap_on_a_pill_selects_its_season() {
        let mut app = pills();

        assert_eq!(app.handle(Action::TapSeason(2)), Vec::new());

        assert_eq!(zone_and_season(&app), (Some(Zone::Seasons), Some(2)));
    }

    #[test]
    fn a_tap_on_the_series_name_goes_to_the_home_screen() {
        let mut app = pills();

        assert_eq!(app.handle(Action::TapSeriesName), Vec::new());

        assert_eq!(app.zone(), Some(Zone::Series));
        assert!(!app.page_open());
        assert_eq!(focused_name(&app), "Show");
    }

    #[test]
    fn two_taps_on_pills_both_select() {
        let mut app = pills();

        assert_eq!(app.handle(Action::TapSeason(2)), Vec::new());
        assert_eq!(app.handle(Action::TapSeason(0)), Vec::new());

        assert_eq!(zone_and_season(&app), (Some(Zone::Seasons), Some(0)));
    }
}

mod grid {
    use super::*;

    #[test]
    fn left_and_right_move_one_card_across_rows() {
        let seen = trail(
            &mut grid(),
            &[
                Action::Right,
                Action::Right,
                Action::Right,
                Action::Left,
                Action::Left,
            ],
            zone_and_card,
        );

        let cards = [4, 5, 5, 4, 3].map(|card| (Some(Zone::Grid), Some(card)));
        assert_eq!(seen, cards);
    }

    #[test]
    fn up_and_down_move_one_row() {
        let seen = trail(
            &mut grid(),
            &[Action::Down, Action::Down, Action::Up, Action::Up],
            zone_and_card,
        );

        let cards = [5, 5, 3, 1].map(|card| (Some(Zone::Grid), Some(card)));
        assert_eq!(seen, cards);
    }

    #[test]
    fn up_from_the_top_row_goes_to_the_pills() {
        let seen = trail(&mut grid(), &[Action::Up, Action::Up], zone_and_card);

        assert_eq!(
            seen,
            [(Some(Zone::Grid), Some(1)), (Some(Zone::Seasons), Some(1))]
        );
    }

    #[test]
    fn the_left_stick_moves_as_the_d_pad_does() {
        let seen = trail(
            &mut grid(),
            &[
                Action::MoveRight,
                Action::MoveLeft,
                Action::MoveDown,
                Action::MoveUp,
                Action::MoveUp,
                Action::MoveUp,
            ],
            zone_and_card,
        );

        assert_eq!(
            seen,
            [
                (Some(Zone::Grid), Some(4)),
                (Some(Zone::Grid), Some(3)),
                (Some(Zone::Grid), Some(5)),
                (Some(Zone::Grid), Some(3)),
                (Some(Zone::Grid), Some(1)),
                (Some(Zone::Seasons), Some(1)),
            ]
        );
    }

    #[test]
    fn the_page_keys_move_a_page_of_rows() {
        let seen = trail(
            &mut grid(),
            &[Action::PageUp, Action::PageDown],
            zone_and_card,
        );

        assert_eq!(
            seen,
            [(Some(Zone::Grid), Some(1)), (Some(Zone::Grid), Some(5))]
        );
    }

    #[test]
    fn a_plays_the_focused_card() {
        let mut app = grid();

        assert_eq!(
            app.handle(Action::Confirm),
            play("Anime/Show/Season 1/Show - 04.mkv", None)
        );

        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn b_goes_to_the_home_screen() {
        let mut app = grid();

        assert_eq!(app.handle(Action::Back), Vec::new());

        assert_eq!(app.zone(), Some(Zone::Series));
        assert!(!app.page_open());
        assert_eq!(app.quit_dialog(), None);
        assert_eq!(focused_name(&app), "Show");
    }

    #[test]
    fn x_toggles_the_focused_card_and_keeps_the_focus() {
        let mut app = grid();

        assert_eq!(app.handle(Action::ToggleWatched), marks(Mark::Watched));
        assert!(focused_card(&app).watched);
        assert_eq!(app.card(), Some(3));

        assert_eq!(app.handle(Action::ToggleWatched), marks(Mark::Unwatched));
        assert!(!focused_card(&app).watched);
        assert_eq!(app.card(), Some(3));
    }

    #[test]
    fn a_tap_on_a_card_plays_it() {
        let mut app = grid();

        assert_eq!(
            app.handle(Action::TapCard(1, 0)),
            play("Anime/Show/Season 1/Show - 03.mkv", None)
        );

        assert_eq!(app.screen(), Screen::Playing);
    }

    #[test]
    fn a_tap_on_the_series_name_goes_to_the_home_screen() {
        let mut app = grid();

        assert_eq!(app.handle(Action::TapSeriesName), Vec::new());

        assert_eq!(app.zone(), Some(Zone::Series));
        assert!(!app.page_open());
        assert_eq!(focused_name(&app), "Show");
    }

    #[test]
    fn a_long_press_on_a_card_toggles_it_and_plays_nothing() {
        let mut app = grid();

        assert_eq!(
            app.handle(Action::LongPressCard(1, 0)),
            marks(Mark::Watched)
        );

        assert_eq!(app.screen(), Screen::Browse);
        assert_eq!(app.card(), Some(2));
        assert!(focused_card(&app).watched);
    }

    #[test]
    fn two_taps_on_a_card_play_it_once() {
        let mut app = grid();

        assert_eq!(
            app.handle(Action::TapCard(1, 0)),
            play("Anime/Show/Season 1/Show - 03.mkv", None)
        );
        assert_eq!(app.handle(Action::TapCard(1, 0)), Vec::new());

        assert_eq!(app.screen(), Screen::Playing);
    }
}

mod every_screen {
    use super::*;

    #[test]
    fn y_and_the_volume_keys_change_nothing() {
        for (screen, mut app) in each_screen() {
            for action in [Action::ToggleInfo, Action::VolumeDown, Action::VolumeUp] {
                let before = state_of(&app);

                assert_eq!(app.handle(action), Vec::new(), "{action:?} on {screen}");

                assert_eq!(state_of(&app), before, "{action:?} on {screen}");
            }
        }
    }

    #[test]
    fn view_gives_a_snapshot_and_changes_nothing() {
        for (screen, mut app) in each_screen() {
            let before = state_of(&app);

            assert_eq!(
                app.handle(Action::Snapshot),
                vec![Command::Snapshot],
                "{screen}"
            );

            assert_eq!(state_of(&app), before, "{screen}");
        }
    }

    #[test]
    fn q_quits_and_changes_nothing() {
        for (screen, mut app) in each_screen() {
            let before = state_of(&app);

            assert_eq!(app.handle(Action::Quit), vec![Command::Quit], "{screen}");

            assert_eq!(state_of(&app), before, "{screen}");
        }
    }
}
