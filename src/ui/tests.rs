use std::path::{Path, PathBuf};

use slint::platform::Key;
use slint::{Model, VecModel};

use super::*;
use crate::app::Action;
use crate::app::browse::home::RowId;
use crate::app::browse::{CardView, Hint, Layout, PillView, TileView};
use crate::input::map_key;
use crate::library::Video;
use crate::shows;

fn mapped(key: Key) -> Option<Action> {
    map_key(&char::from(key).to_string())
}

#[test]
fn slint_keys_map_to_their_keyboard_actions() {
    assert_eq!(mapped(Key::UpArrow), Some(Action::Up));
    assert_eq!(mapped(Key::DownArrow), Some(Action::Down));
    assert_eq!(mapped(Key::LeftArrow), Some(Action::Left));
    assert_eq!(mapped(Key::RightArrow), Some(Action::Right));
    assert_eq!(mapped(Key::PageUp), Some(Action::PageUp));
    assert_eq!(mapped(Key::PageDown), Some(Action::PageDown));
    assert_eq!(mapped(Key::Return), Some(Action::Confirm));
    assert_eq!(mapped(Key::Space), Some(Action::Confirm));
    assert_eq!(mapped(Key::Escape), Some(Action::Back));
    assert_eq!(mapped(Key::Backspace), Some(Action::Back));
}

fn family_names(collection: &mut Collection, generic: GenericFamily) -> Vec<String> {
    let ids: Vec<_> = collection.generic_families(generic).collect();
    ids.into_iter()
        .map(|id| collection.family_name(id).unwrap_or_default().to_owned())
        .collect()
}

#[test]
fn font_collection_without_system_fonts_draws_sans_serif_with_inter_then_noto_sans_jp() {
    let mut collection = font_collection(false);

    for generic in [
        GenericFamily::SansSerif,
        GenericFamily::SystemUi,
        GenericFamily::UiSansSerif,
    ] {
        let names = family_names(&mut collection, generic);
        assert_eq!(names, ["Inter", "Noto Sans JP"], "{generic:?}");
    }
}

struct WindowlessPlatform;

impl slint::platform::Platform for WindowlessPlatform {
    fn create_window_adapter(
        &self,
    ) -> Result<std::rc::Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Err(slint::PlatformError::NoPlatform)
    }
}

// Slint keeps its context per thread, so each case runs on a fresh one.
fn on_fresh_thread<T: Send + 'static>(run: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(run).join().unwrap()
}

#[test]
fn install_fonts_succeeds_before_slint_starts() {
    assert!(on_fresh_thread(|| install_fonts().is_ok()));
}

#[test]
fn install_fonts_makes_slint_draw_sans_serif_with_inter_then_noto_sans_jp() {
    let names = on_fresh_thread(|| {
        install_fonts().unwrap();
        slint::platform::set_platform(Box::new(WindowlessPlatform)).unwrap();
        let mut collection = slint::fontique_012::shared_collection();
        family_names(&mut collection, GenericFamily::SansSerif)
    });

    let leading: Vec<_> = names.iter().take(2).collect();
    assert_eq!(leading, ["Inter", "Noto Sans JP"]);
}

#[test]
fn install_fonts_fails_once_slint_has_started() {
    let installed = on_fresh_thread(|| {
        slint::platform::set_platform(Box::new(WindowlessPlatform)).unwrap();
        install_fonts().is_ok()
    });

    assert!(!installed);
}

fn tile_with(watched: bool, film: bool, progress: Option<f32>) -> TileData {
    TileData::from(TileView {
        name: "Paprika".to_owned(),
        meta: "2006".to_owned(),
        watched,
        film,
        progress,
        tint: 5,
        focused: false,
    })
}

#[test]
fn tile_data_keeps_every_tile_field() {
    let tile = TileData::from(TileView {
        name: "Frieren".to_owned(),
        meta: "Watched".to_owned(),
        watched: true,
        film: true,
        progress: Some(0.25),
        tint: 5,
        focused: true,
    });

    assert_eq!(tile.name, "Frieren");
    assert_eq!(tile.meta, "Watched");
    assert_eq!(tile.tint, 5);
    assert!(tile.watched);
    assert!(tile.film);
    assert!(tile.has_bar);
    assert!((tile.progress - 0.25).abs() < f32::EPSILON);
    assert!(tile.focused);
}

#[test]
fn tile_data_is_not_watched_when_the_tile_is_not() {
    assert!(!tile_with(false, false, None).watched);
}

#[test]
fn tile_data_is_a_film_only_when_the_tile_is() {
    assert!(tile_with(false, true, None).film);
    assert!(!tile_with(false, false, None).film);
}

#[test]
fn tile_data_has_a_bar_only_when_the_tile_has_a_progress() {
    let unfinished = tile_with(false, true, Some(0.5));
    let new = tile_with(false, true, None);

    assert!(unfinished.has_bar);
    assert!((unfinished.progress - 0.5).abs() < f32::EPSILON);
    assert!(!new.has_bar);
}

#[test]
fn pill_data_keeps_every_pill_field() {
    let pill = PillData::from(PillView {
        name: "Season 2".to_owned(),
        selected: true,
        focused: false,
    });

    assert_eq!(pill.name, "Season 2");
    assert!(pill.selected);
    assert!(!pill.focused);
}

#[test]
fn card_data_keeps_every_card_field() {
    let card = CardData::from(CardView {
        overline: "EP 05".to_owned(),
        title: "Episode 5".to_owned(),
        meta: "1.5 GB".to_owned(),
        watched: true,
        progress: Some(0.4),
        focused: true,
    });

    assert_eq!(card.overline, "EP 05");
    assert_eq!(card.title, "Episode 5");
    assert_eq!(card.meta, "1.5 GB");
    assert!(card.watched);
    assert!(card.has_bar);
    assert!((card.progress - 0.4).abs() < f32::EPSILON);
    assert!(card.focused);
}

fn card_with(watched: bool, progress: Option<f32>) -> CardData {
    CardData::from(CardView {
        overline: String::new(),
        title: "Episode 5".to_owned(),
        meta: "1.5 GB".to_owned(),
        watched,
        progress,
        focused: false,
    })
}

#[test]
fn a_card_with_no_progress_has_no_bar() {
    let card = card_with(false, None);

    assert!(!card.watched);
    assert!(!card.has_bar);
    assert!(card.progress.abs() < f32::EPSILON);
}

#[test]
fn a_card_with_progress_of_zero_has_a_bar() {
    let card = card_with(false, Some(0.0));

    assert!(card.has_bar);
    assert!(card.progress.abs() < f32::EPSILON);
}

#[test]
fn a_watched_card_with_no_progress_is_watched_with_no_bar() {
    let card = card_with(true, None);

    assert!(card.watched);
    assert!(!card.has_bar);
}

fn pill(name: &str, selected: bool) -> PillData {
    PillData::from(PillView {
        name: name.to_owned(),
        selected,
        focused: false,
    })
}

#[test]
fn selected_pill_is_the_index_of_the_selected_pill() {
    let pills = [
        pill("Season 1", false),
        pill("Season 2", false),
        pill("Season 3", true),
    ];

    assert_eq!(selected_pill(&pills), 2);
}

#[test]
fn a_pill_has_focus_only_while_one_pill_does() {
    let focused = PillData::from(PillView {
        name: "Season 2".to_owned(),
        selected: true,
        focused: true,
    });

    assert!(a_pill_has_focus(&[pill("Season 1", false), focused]));
    assert!(!a_pill_has_focus(&[pill("Season 1", true)]));
    assert!(!a_pill_has_focus(&[]));
}

#[test]
fn selected_pill_is_minus_one_without_a_selected_pill() {
    assert_eq!(selected_pill(&[]), -1);
    assert_eq!(selected_pill(&[pill("Season 1", false)]), -1);
}

fn rooms_of(hint: &HintData) -> Vec<String> {
    hint.rooms.iter().map(|room| room.to_string()).collect()
}

#[test]
fn hint_data_keeps_glyph_label_and_rooms() {
    let hint = HintData::from(Hint {
        glyph: "X",
        label: "Watched",
        rooms: &["Watched", "Unwatched"],
    });

    assert_eq!(hint.glyph, "X");
    assert_eq!(hint.label, "Watched");
    assert_eq!(rooms_of(&hint), ["Watched", "Unwatched"]);
}

#[test]
fn hint_model_holds_each_hint_in_order() {
    let model = hint_model(&[
        Hint {
            glyph: "Y",
            label: "Hide",
            rooms: &["Info", "Hide"],
        },
        Hint {
            glyph: "View",
            label: "Snapshot",
            rooms: &[],
        },
    ]);

    let hints: Vec<_> = model
        .iter()
        .map(|hint| {
            (
                hint.glyph.to_string(),
                hint.label.to_string(),
                rooms_of(&hint),
            )
        })
        .collect();
    assert_eq!(
        hints,
        [
            (
                "Y".to_owned(),
                "Hide".to_owned(),
                vec!["Info".to_owned(), "Hide".to_owned()]
            ),
            ("View".to_owned(), "Snapshot".to_owned(), Vec::new())
        ]
    );
}

#[test]
fn info_row_keeps_label_and_value() {
    let row = InfoRow::from(&("Frame rate", "23.98 fps".to_owned()));

    assert_eq!(row.label, "Frame rate");
    assert_eq!(row.value, "23.98 fps");
}

#[test]
fn the_info_rows_are_due_when_the_panel_appears() {
    let now = Duration::from_secs(5);
    assert!(info_rows_due(None, now, false));
    assert!(info_rows_due(None, now, true));
}

#[test]
fn the_info_rows_are_due_every_second_while_the_panel_shows() {
    let written_at = Some(Duration::from_secs(5));
    assert!(!info_rows_due(
        written_at,
        Duration::from_millis(5_999),
        false
    ));
    assert!(info_rows_due(written_at, Duration::from_secs(6), false));
    assert!(info_rows_due(written_at, Duration::from_secs(60), false));
}

#[test]
fn with_the_test_redraw_hook_on_the_info_rows_are_never_due_again_while_the_panel_shows() {
    let written_at = Some(Duration::from_secs(5));
    assert!(!info_rows_due(written_at, Duration::from_secs(6), true));
    assert!(!info_rows_due(written_at, Duration::from_secs(60), true));
}

#[test]
fn layout_keeps_each_measured_count_in_its_field() {
    assert_eq!(
        Layout::from(BrowseLayout {
            tiles: 6,
            columns: 4,
            rows: 3,
            rows_with_pills: 2,
            home: HomeMetrics::default(),
        }),
        Layout {
            tiles: 6,
            columns: 4,
            rows: 3,
        }
    );
}

#[test]
fn layout_reads_a_negative_count_as_zero() {
    assert_eq!(
        Layout::from(BrowseLayout {
            tiles: -1,
            columns: 4,
            rows: -2,
            rows_with_pills: 2,
            home: HomeMetrics::default(),
        }),
        Layout {
            tiles: 0,
            columns: 4,
            rows: 0,
        }
    );
}

#[test]
fn take_layout_gives_the_app_the_tiles_that_show() {
    let mut app = app_of_two_shelves();
    let across = |tiles| BrowseLayout {
        tiles,
        columns: 1,
        rows: 1,
        rows_with_pills: 1,
        home: HomeMetrics::default(),
    };
    let shown_in_the_first_row = |app: &App| app.home().rows[0].tiles.len();

    take_layout(&mut app, across(1));
    assert_eq!(shown_in_the_first_row(&app), 1);

    take_layout(&mut app, across(2));
    assert_eq!(shown_in_the_first_row(&app), 2);
}

/// An app that scanned the series `P`, of two seasons, the first of three episodes, and `Q`,
/// of one season of three episodes, with `layout` taken first.
fn app_of_a_series_with_pills_and_one_without(layout: BrowseLayout) -> App {
    let mut app = App::new(Path::new("/media"), None);
    take_layout(&mut app, layout);
    let paths = [
        "/media/P/Season 1/P - 01.mkv",
        "/media/P/Season 1/P - 02.mkv",
        "/media/P/Season 1/P - 03.mkv",
        "/media/P/Season 2/P - 01.mkv",
        "/media/Q/Q - 01.mkv",
        "/media/Q/Q - 02.mkv",
        "/media/Q/Q - 03.mkv",
    ];
    app.finish_scan(
        paths
            .map(|path| Video::new(Path::new("/media"), PathBuf::from(path), 0))
            .to_vec(),
    );
    app
}

/// How many cards the page that A opens on the focused tile hands, before Back closes it.
fn cards_of_the_focused_series_page(app: &mut App) -> usize {
    let _ = app.handle(Action::Confirm);
    assert!(app.page_open());
    let cards = app.cards().len();
    let _ = app.handle(Action::Back);
    cards
}

#[test]
fn take_layout_gives_a_page_with_pills_its_own_card_rows_and_at_least_one() {
    let layout = |rows_with_pills| BrowseLayout {
        tiles: 2,
        columns: 1,
        rows: 3,
        rows_with_pills,
        home: HomeMetrics::default(),
    };
    let mut app = app_of_a_series_with_pills_and_one_without(layout(2));

    assert_eq!(cards_of_the_focused_series_page(&mut app), 2, "P");
    let _ = app.handle(Action::Right);
    assert_eq!(cards_of_the_focused_series_page(&mut app), 3, "Q");

    let _ = app.handle(Action::Left);
    take_layout(&mut app, layout(-1));
    assert_eq!(cards_of_the_focused_series_page(&mut app), 1, "P");
}

#[test]
fn home_metrics_keep_each_measured_length_in_its_field() {
    assert_eq!(
        Metrics::from(HomeMetrics {
            area: 1.0,
            heading: 2.0,
            tile: 3.0,
            message: 4.0,
            row_gap: 5.0,
            line_gap: 6.0,
        }),
        Metrics {
            area: 1.0,
            heading: 2.0,
            tile: 3.0,
            message: 4.0,
            row_gap: 5.0,
            line_gap: 6.0,
        }
    );
}

fn rows_laid_out_by(home: HomeMetrics) -> BrowseLayout {
    BrowseLayout {
        tiles: 2,
        columns: 1,
        rows: 1,
        rows_with_pills: 1,
        home,
    }
}

/// An app that scanned two shelves: `Anime` of the series A and B, and `Films` of two films.
fn app_of_two_shelves() -> App {
    let mut app = App::new(Path::new("/media"), None);
    app.finish_scan(
        [
            "/media/Anime/A/A - 01.mkv",
            "/media/Anime/A/A - 02.mkv",
            "/media/Anime/B/B - 01.mkv",
            "/media/Anime/B/B - 02.mkv",
            "/media/Films/Akira (1988).mkv",
            "/media/Films/Totoro (1988).mkv",
        ]
        .map(|path| Video::new(Path::new("/media"), PathBuf::from(path), 0))
        .to_vec(),
    );
    app
}

#[test]
fn take_layout_places_the_home_rows_by_the_lengths_the_window_measured() {
    let mut app = app_of_two_shelves();
    let home = HomeMetrics {
        area: 900.0,
        heading: 10.0,
        tile: 100.0,
        message: 20.0,
        row_gap: 3.0,
        line_gap: 7.0,
    };
    let row_tops = |app: &App| {
        app.home()
            .rows
            .iter()
            .map(|row| row.top)
            .collect::<Vec<_>>()
    };

    take_layout(&mut app, rows_laid_out_by(home.clone()));
    assert_eq!(row_tops(&app), [0.0, 113.0]);

    take_layout(
        &mut app,
        rows_laid_out_by(HomeMetrics { tile: 50.0, ..home }),
    );
    assert_eq!(row_tops(&app), [0.0, 63.0]);
}

fn tile_names(tiles: &ModelRc<TileData>) -> Vec<String> {
    tiles.iter().map(|tile| tile.name.to_string()).collect()
}

fn row_view(id: RowId, heading: &str, tiles: Vec<TileView>) -> RowView {
    RowView {
        id,
        heading: heading.to_owned(),
        message: String::new(),
        tiles,
        first: 0,
        top: 0.0,
        wraps: false,
    }
}

#[test]
fn row_data_keeps_every_row_field() {
    let models = BrowseModels::default();
    let paprika = TileView {
        name: "Paprika".to_owned(),
        meta: "2006".to_owned(),
        watched: true,
        film: true,
        progress: Some(0.5),
        tint: 5,
        focused: true,
    };
    let mut sd_card = row_view(RowId::Shelf(2), "SD Card", Vec::new());
    sd_card.message = "/sd: No such file".to_owned();
    sd_card.first = 3;
    sd_card.top = 41.5;
    sd_card.wraps = true;

    models.write_rows(vec![
        row_view(RowId::Continue, "Continue watching", vec![paprika.clone()]),
        sd_card,
    ]);

    assert_eq!(models.rows.row_count(), 2);
    let first = models.rows.row_data(0).unwrap();
    assert_eq!(first.heading, "Continue watching");
    assert_eq!(first.message, "");
    assert_eq!(first.first, 0);
    assert!(first.top.abs() < f32::EPSILON);
    assert!(!first.wraps);
    assert_eq!(first.tiles.row_count(), 1);
    assert_eq!(first.tiles.row_data(0), Some(TileData::from(paprika)));
    let second = models.rows.row_data(1).unwrap();
    assert_eq!(second.heading, "SD Card");
    assert_eq!(second.message, "/sd: No such file");
    assert_eq!(second.first, 3);
    assert!((second.top - 41.5).abs() < f32::EPSILON);
    assert!(second.wraps);
    assert_eq!(second.tiles.row_count(), 0);
}

#[test]
fn a_second_write_of_the_same_rows_keeps_each_row_s_tile_model() {
    let mut app = app_of_two_shelves();
    take_layout(&mut app, rows_laid_out_by(HomeMetrics::default()));
    let models = BrowseModels::default();
    models.write_rows(app.home().rows);
    let kept: Vec<_> = models.rows.iter().map(|row| row.tiles).collect();
    assert_eq!(kept.len(), 2);

    let _ = app.handle(Action::Right);
    models.write_rows(app.home().rows);

    let rows: Vec<_> = models.rows.iter().collect();
    assert_eq!(rows.len(), 2);
    for (row, kept) in rows.iter().zip(&kept) {
        assert_eq!(
            &row.tiles, kept,
            "the row {} has a new tile model",
            row.heading
        );
    }
    assert_eq!(tile_names(&rows[0].tiles), ["A", "B"]);
    let focused: Vec<bool> = rows[0].tiles.iter().map(|tile| tile.focused).collect();
    assert_eq!(focused, [false, true]);
}

#[test]
fn a_row_that_goes_takes_its_tile_model_with_it() {
    let mut app = app_of_two_shelves();
    take_layout(&mut app, rows_laid_out_by(HomeMetrics::default()));
    let models = BrowseModels::default();
    models.write_rows(app.home().rows);
    let first = models.rows.row_data(0).unwrap().tiles;

    models.write_rows(app.home().rows.into_iter().take(1).collect());

    assert_eq!(models.rows.row_count(), 1);
    assert_eq!(models.row_tiles.borrow().len(), 1);
    assert_eq!(models.rows.row_data(0).unwrap().tiles, first);

    models.write_rows(Vec::new());

    assert_eq!(models.rows.row_count(), 0);
    assert!(models.row_tiles.borrow().is_empty());
}

#[test]
fn subtitle_lift_keeps_the_measured_position_and_reads_a_negative_one_as_zero() {
    assert_eq!(subtitle_lift(69), 69);
    assert_eq!(subtitle_lift(100), 100);
    assert_eq!(subtitle_lift(0), 0);
    assert_eq!(subtitle_lift(-3), 0);
}

#[test]
fn frame_sizes_keep_every_overlay_size_in_its_field() {
    let sizes = frame::Sizes::from(OverlaySizes {
        window_width: 1.0,
        window_height: 2.0,
        overlay_inset: 3.0,
        picture_inset: 4.0,
        info_gap: 5.0,
        panel_padding_x: 6.0,
        back_width: 7.0,
        back_height: 8.0,
        info_width: 9.0,
        info_stack_height: 10.0,
        bottom_panel_height: 11.0,
        hints_width: 12.0,
    });

    assert_eq!(
        sizes,
        frame::Sizes {
            window_width: 1.0,
            window_height: 2.0,
            overlay_inset: 3.0,
            picture_inset: 4.0,
            info_gap: 5.0,
            panel_padding_x: 6.0,
            back_width: 7.0,
            back_height: 8.0,
            info_width: 9.0,
            info_stack_height: 10.0,
            bottom_panel_height: 11.0,
            hints_width: 12.0,
        }
    );
}

#[test]
fn slint_index_keeps_an_index_and_saturates_past_i32() {
    assert_eq!(slint_index(0), 0);
    assert_eq!(slint_index(7), 7);
    assert_eq!(slint_index(usize::MAX), i32::MAX);
}

#[test]
fn scroll_rows_pins_every_input() {
    assert_eq!(scroll_rows(7), 7.0);
    assert_eq!(scroll_rows(-1), -1.0);
    assert_eq!(scroll_rows(i32::MAX), 2_147_483_648.0);
}

#[test]
fn slint_key_keeps_a_key_and_saturates_past_i32() {
    assert_eq!(slint_key(0), 0);
    assert_eq!(slint_key(7), 7);
    assert_eq!(slint_key(u32::MAX), i32::MAX);
}

fn shown(series: usize, season: usize, first_row: usize) -> GridShown {
    GridShown {
        season: Some((series, season)),
        first_row,
        page_key: 1,
    }
}

#[test]
fn grid_slides_keeps_the_scroll_for_the_grid_shown_last() {
    assert_eq!(grid_slides(Some(shown(1, 0, 2)), shown(1, 0, 2)), None);
}

#[test]
fn grid_slides_to_a_new_row_of_the_same_season() {
    assert_eq!(
        grid_slides(Some(shown(1, 0, 2)), shown(1, 0, 3)),
        Some(true)
    );
}

#[test]
fn grid_slides_not_to_a_new_season() {
    assert_eq!(
        grid_slides(Some(shown(1, 0, 2)), shown(1, 1, 2)),
        Some(false)
    );
    assert_eq!(
        grid_slides(Some(shown(1, 0, 2)), shown(2, 0, 0)),
        Some(false)
    );
}

#[test]
fn grid_slides_not_to_a_newly_opened_page_of_the_same_season() {
    let reopened = GridShown {
        page_key: 2,
        ..shown(1, 0, 3)
    };

    assert_eq!(grid_slides(Some(shown(1, 0, 2)), reopened), Some(false));
}

#[test]
fn grid_slides_not_without_a_last_grid() {
    assert_eq!(grid_slides(None, shown(1, 0, 2)), Some(false));
}

fn rows(model: &VecModel<i32>) -> Vec<i32> {
    model.iter().collect()
}

#[test]
fn update_rows_matches_the_new_rows() {
    let model = VecModel::from(vec![1, 2]);

    update_rows(&model, vec![1, 5, 6, 7]);
    assert_eq!(rows(&model), [1, 5, 6, 7]);

    update_rows(&model, vec![8, 6]);
    assert_eq!(rows(&model), [8, 6]);

    update_rows(&model, Vec::new());
    assert_eq!(rows(&model), [0; 0]);
}

#[test]
fn series_tint_count_matches_theme() {
    let theme = include_str!("../../ui/theme.slint");
    let tints_line = theme
        .lines()
        .find(|line| line.contains("series-tints:"))
        .expect("theme.slint declares series-tints");

    assert_eq!(tints_line.matches('#').count(), shows::TINT_COUNT);
}
