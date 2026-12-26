//! Slint bindings: the generated `AppWindow`, the code that writes `App` state into it, and the
//! bundled fonts it draws with.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use slint::fontique_012::fontique::{Blob, Collection, CollectionOptions, GenericFamily};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::app::browse::home::{Metrics, RowView};
use crate::app::browse::{CardView, Hint, Layout, PillView, QuitChoice, TileView};
use crate::app::{App, Screen, frame, osd};

#[expect(unreachable_pub, reason = "Slint generates these items as `pub`")]
mod generated {
    slint::include_modules!();
}

pub use generated::*;

const INTER: &[u8] = include_bytes!("../ui/fonts/Inter-Regular.ttf");
const NOTO_SANS_JP: &[u8] = include_bytes!("../ui/fonts/NotoSansJP-Regular.otf");

/// Returns a font collection holding the bundled Inter and Noto Sans JP, which draw all text
/// without a `font-family`, in that order. With `system_fonts`, the system's fonts follow them.
#[must_use]
pub fn font_collection(system_fonts: bool) -> Collection {
    let mut collection = Collection::new(CollectionOptions {
        system_fonts,
        ..CollectionOptions::default()
    });
    let families: Vec<_> = [INTER, NOTO_SANS_JP]
        .into_iter()
        .flat_map(|font| collection.register_fonts(Blob::new(Arc::new(font)), None))
        .map(|(family, _)| family)
        .collect();
    for generic in [
        GenericFamily::SansSerif,
        GenericFamily::SystemUi,
        GenericFamily::UiSansSerif,
    ] {
        collection.set_generic_families(generic, families.iter().copied());
    }
    collection
}

/// Makes Slint draw with `font_collection`, the system's fonts last. Must run before any Slint
/// window or platform exists.
pub fn install_fonts() -> Result<(), slint::PlatformError> {
    slint::fontique_012::set_shared_collection(font_collection(true))
}

impl From<TileView> for TileData {
    fn from(tile: TileView) -> Self {
        Self {
            name: SharedString::from(tile.name),
            meta: SharedString::from(tile.meta),
            tint: i32::try_from(tile.tint).unwrap_or_default(),
            watched: tile.watched,
            film: tile.film,
            has_bar: tile.progress.is_some(),
            progress: tile.progress.unwrap_or_default(),
            focused: tile.focused,
        }
    }
}

impl From<PillView> for PillData {
    fn from(pill: PillView) -> Self {
        Self {
            name: SharedString::from(pill.name),
            selected: pill.selected,
            focused: pill.focused,
        }
    }
}

impl From<CardView> for CardData {
    fn from(card: CardView) -> Self {
        Self {
            overline: SharedString::from(card.overline),
            title: SharedString::from(card.title),
            meta: SharedString::from(card.meta),
            watched: card.watched,
            has_bar: card.progress.is_some(),
            progress: card.progress.unwrap_or_default(),
            focused: card.focused,
        }
    }
}

/// Whether a pill has the focus.
#[must_use]
fn a_pill_has_focus(pills: &[PillData]) -> bool {
    pills.iter().any(|pill| pill.focused)
}

/// The index of the selected pill, or -1 when no pill is selected.
#[must_use]
fn selected_pill(pills: &[PillData]) -> i32 {
    pills
        .iter()
        .position(|pill| pill.selected)
        .and_then(|index| i32::try_from(index).ok())
        .unwrap_or(-1)
}

impl From<Hint> for HintData {
    fn from(hint: Hint) -> Self {
        let rooms: Vec<SharedString> = hint.rooms.iter().copied().map(SharedString::from).collect();
        Self {
            glyph: SharedString::from(hint.glyph),
            label: SharedString::from(hint.label),
            rooms: ModelRc::new(VecModel::from(rooms)),
        }
    }
}

/// `hints` as the model of a hint list.
fn hint_model(hints: &[Hint]) -> ModelRc<HintData> {
    let hints: Vec<HintData> = hints.iter().copied().map(HintData::from).collect();
    ModelRc::new(VecModel::from(hints))
}

impl From<&(&str, String)> for InfoRow {
    fn from((label, value): &(&str, String)) -> Self {
        Self {
            label: SharedString::from(*label),
            value: SharedString::from(value.as_str()),
        }
    }
}

/// Writes `rows`, label and value pairs in order, into `window` as the info panel's rows.
pub fn show_info_rows(window: &AppWindow, rows: &[(&str, String)]) {
    let rows: Vec<InfoRow> = rows.iter().map(InfoRow::from).collect();
    window.set_info_rows(ModelRc::new(VecModel::from(rows)));
}

/// The width the skip hint is drawn at in `window`, in logical pixels: `skip-hint-width` at
/// `focus-scale` (`specs/022-skip-countdown.md`, FR-6).
#[must_use]
pub fn hint_drawn_width(window: &AppWindow) -> f32 {
    let theme = window.global::<Theme>();
    theme.get_skip_hint_width() * theme.get_focus_scale()
}

/// A page key as a Slint `int`, saturating at `i32::MAX`.
fn slint_key(key: u32) -> i32 {
    i32::try_from(key).unwrap_or(i32::MAX)
}

/// `index` as a Slint `int`, saturating at `i32::MAX`.
fn slint_index(index: usize) -> i32 {
    i32::try_from(index).unwrap_or(i32::MAX)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "exact up to 2^24; past it rounds to the nearest f32"
)]
fn scroll_rows(rows: i32) -> f32 {
    rows as f32
}

/// A count that `AppWindow` measures, a negative one read as 0.
fn measured_count(value: i32) -> usize {
    usize::try_from(value).unwrap_or_default()
}

impl From<BrowseLayout> for Layout {
    /// Reads a negative count as 0.
    fn from(layout: BrowseLayout) -> Self {
        Self {
            tiles: measured_count(layout.tiles),
            columns: measured_count(layout.columns),
            rows: measured_count(layout.rows),
        }
    }
}

impl From<HomeMetrics> for Metrics {
    fn from(metrics: HomeMetrics) -> Self {
        Self {
            area: metrics.area,
            heading: metrics.heading,
            tile: metrics.tile,
            message: metrics.message,
            row_gap: metrics.row_gap,
            line_gap: metrics.line_gap,
        }
    }
}

/// Gives `app` the browse layout, the card rows below a pill line and the home screen's lengths
/// that `AppWindow` measures.
pub fn take_layout(app: &mut App, layout: BrowseLayout) {
    app.set_home_metrics(layout.home.clone().into());
    app.set_rows_with_pills(measured_count(layout.rows_with_pills));
    app.set_layout(layout.into());
}

/// The subtitle lift from the `subtitle-position` that `AppWindow` measures, a negative one read
/// as 0.
#[must_use]
pub fn subtitle_lift(position: i32) -> u32 {
    u32::try_from(position).unwrap_or_default()
}

impl From<OverlaySizes> for frame::Sizes {
    fn from(sizes: OverlaySizes) -> Self {
        Self {
            window_width: sizes.window_width,
            window_height: sizes.window_height,
            overlay_inset: sizes.overlay_inset,
            picture_inset: sizes.picture_inset,
            info_gap: sizes.info_gap,
            panel_padding_x: sizes.panel_padding_x,
            back_width: sizes.back_width,
            back_height: sizes.back_height,
            info_width: sizes.info_width,
            info_stack_height: sizes.info_stack_height,
            bottom_panel_height: sizes.bottom_panel_height,
            hints_width: sizes.hints_width,
        }
    }
}

/// The pill, card and home row models the browse screen shows for its whole life, and the
/// grid `sync` showed last. `sync` changes their rows in place, so Slint keeps each tile and card
/// and animates its focus instead of re-creating it. A new `pill-line-key` makes Slint create the
/// pill line and its pills again, and a new `home-key` the home rows.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[derive(Default)]
pub struct BrowseModels {
    pills: Rc<VecModel<PillData>>,
    cards: Rc<VecModel<CardData>>,
    rows: Rc<VecModel<RowData>>,
    /// The model of each row's tiles, kept at the row's position among the rows.
    row_tiles: RefCell<Vec<Rc<VecModel<TileData>>>>,
    /// The grid last written to the window's `grid-scroll`, `None` before the first `sync`.
    grid: Cell<Option<GridShown>>,
}

impl fmt::Debug for BrowseModels {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BrowseModels")
            .field("pills", &self.pills.row_count())
            .field("cards", &self.cards.row_count())
            .field("rows", &self.rows.row_count())
            .field("grid", &self.grid.get())
            .finish()
    }
}

impl BrowseModels {
    /// Gives `window` these models as its `pills`, `cards` and `rows`.
    pub fn show_in(&self, window: &AppWindow) {
        window.set_pills(ModelRc::from(Rc::clone(&self.pills)));
        window.set_cards(ModelRc::from(Rc::clone(&self.cards)));
        window.set_rows(ModelRc::from(Rc::clone(&self.rows)));
    }

    /// Makes the rows model hold `rows`, each row's tiles written into the model kept at its
    /// position, so a row at the same position keeps its tile model.
    fn write_rows(&self, rows: Vec<RowView>) {
        let mut row_tiles = self.row_tiles.borrow_mut();
        row_tiles.resize_with(rows.len(), Rc::default);
        let rows = rows
            .into_iter()
            .zip(row_tiles.iter())
            .map(|(row, tiles)| {
                update_rows(tiles, row.tiles.into_iter().map(TileData::from).collect());
                RowData {
                    heading: SharedString::from(row.heading),
                    message: SharedString::from(row.message),
                    tiles: ModelRc::from(Rc::clone(tiles)),
                    first: slint_index(row.first),
                    top: row.top,
                    wraps: row.wraps,
                }
            })
            .collect();
        update_rows(&self.rows, rows);
    }
}

/// The season the grid shows, as series and season index, its first card row and the key of the
/// page it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GridShown {
    season: Option<(usize, usize)>,
    first_row: usize,
    page_key: u32,
}

/// Whether the grid's row scroll slides to `now`, a scroll within the season and page `last`
/// showed; `None` when `now` is what `last` showed, so the scroll stays as it is.
#[must_use]
fn grid_slides(last: Option<GridShown>, now: GridShown) -> Option<bool> {
    match last {
        Some(last) if last == now => None,
        last => Some(
            last.is_some_and(|last| last.season == now.season && last.page_key == now.page_key),
        ),
    }
}

/// Makes `model` hold `rows`, writing only the rows that differ and then pushing or removing at the end.
fn update_rows<T: Clone + PartialEq + 'static>(model: &VecModel<T>, rows: Vec<T>) {
    let target = rows.len();
    let kept = model.row_count().min(target);
    let mut rows = rows.into_iter();
    for (index, row) in rows.by_ref().take(kept).enumerate() {
        if model.row_data(index).as_ref() != Some(&row) {
            model.set_row_data(index, row);
        }
    }
    for row in rows {
        model.push(row);
    }
    while model.row_count() > target {
        model.remove(model.row_count() - 1);
    }
}

/// Writes the home screen's rows, how far its page scrolls and its key from `app` into `window`,
/// the rows going into `models`.
fn sync_home(window: &AppWindow, app: &App, models: &BrowseModels) {
    let home = app.home();
    models.write_rows(home.rows);
    window.set_home_scroll(home.scroll);
    window.set_home_key(slint_key(app.home_key()));
}

/// Writes the browse screen's header, message, home rows, their scroll and key, selected
/// series, pills, cards, scroll positions, hints, position, error banner text and layout, the quit
/// dialog and its focus, and the playback layer's visibility, the heading, track chips, scrubber
/// and hints, the volume pill's level, the skip hint's label and time left, what `AppWindow`
/// measures the overlays with, and where the overlays, the skip hint and the picture lie, from
/// `app` into `window`, with the pills, cards and rows going into `models`.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
pub fn sync(window: &AppWindow, app: &App, models: &BrowseModels) {
    window.set_header_folder(SharedString::from(app.header_folder()));
    window.set_header_count(SharedString::from(app.header_count().unwrap_or_default()));
    window.set_message(SharedString::from(app.message().unwrap_or_default()));
    sync_home(window, app, models);
    window.set_selected_name(SharedString::from(app.selected_name()));
    window.set_selected_meta(SharedString::from(app.selected_meta()));
    let pills: Vec<PillData> = app.pills().into_iter().map(PillData::from).collect();
    window.set_selected_pill(selected_pill(&pills));
    window.set_pills_focused(a_pill_has_focus(&pills));
    let first_row = app.first_row();
    let grid = GridShown {
        season: app.selected_series().zip(app.selected_season()),
        first_row,
        page_key: app.page_key(),
    };
    window.set_pill_line_key(slint_key(grid.page_key));
    update_rows(&models.pills, pills);
    update_rows(
        &models.cards,
        app.cards().into_iter().map(CardData::from).collect(),
    );
    window.set_hints(hint_model(app.hints()));
    window.set_position(SharedString::from(app.position().unwrap_or_default()));
    window.set_error_text(SharedString::from(app.error().unwrap_or_default()));
    window.set_page_open(app.page_open());
    window.set_first_row(slint_index(first_row));
    if let Some(slides) = grid_slides(models.grid.get(), grid) {
        window.set_grid_slides(slides);
        window.set_grid_scroll(scroll_rows(slint_index(first_row)));
        models.grid.set(Some(grid));
    }
    window.set_quit_visible(app.quit_dialog().is_some());
    window.set_quit_focused(app.quit_dialog() == Some(QuitChoice::Quit));
    window.set_playing(app.screen() == Screen::Playing);
    window.set_info_visible(app.info_visible());
    window.set_osd_visible(app.osd_visible());
    window.set_paused_osd_visible(app.paused_osd_visible());
    let heading = app.heading();
    window.set_heading_series(SharedString::from(heading.series.unwrap_or_default()));
    window.set_heading_title(SharedString::from(heading.title.unwrap_or_default()));
    let chips = app.chips();
    window.set_audio_chip(SharedString::from(chips.audio.unwrap_or_default()));
    window.set_subtitle_chip(SharedString::from(chips.subtitles.unwrap_or_default()));
    let scrubber = app.scrubber();
    window.set_scrubber_position(SharedString::from(scrubber.position));
    window.set_scrubber_progress(scrubber.progress.unwrap_or_default());
    window.set_scrubber_remaining(SharedString::from(scrubber.remaining.unwrap_or_default()));
    window.set_osd_hints(hint_model(&app.osd_hints()));
    window.set_paused_hints(hint_model(osd::PAUSED_HINTS));
    window.set_paused_hints_with_info(hint_model(osd::PAUSED_HINTS_WITH_INFO));
    window.set_playing_hints(hint_model(osd::PLAYING_HINTS));
    window.set_playing_hints_with_info(hint_model(osd::PLAYING_HINTS_WITH_INFO));
    window.set_info_row_count(slint_index(osd::INFO_ROW_COUNT));
    let places = app.overlay_places();
    window.set_back_x(places.back_x);
    window.set_back_y(places.back_y);
    window.set_info_right(places.info_right);
    window.set_info_top(places.info_top);
    window.set_panel_left(places.panel_left);
    window.set_panel_right(places.panel_right);
    window.set_panel_bottom(places.panel_bottom);
    window.set_volume_centre(places.volume_centre);
    window.set_volume_level(SharedString::from(app.volume_pill().unwrap_or_default()));
    window.set_skip_hint(SharedString::from(app.skip_hint().unwrap_or_default()));
    window.set_skip_hint_time_left(app.hint_time_left().unwrap_or_default());
    let hint = app.hint_place();
    window.set_hint_right(hint.right);
    window.set_hint_bottom(hint.bottom);
    let picture = app.picture();
    window.set_picture_x(picture.left);
    window.set_picture_y(picture.top);
    window.set_picture_width(picture.right - picture.left);
    window.set_picture_height(picture.bottom - picture.top);
}

#[cfg(test)]
mod tests {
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
        let theme = include_str!("../ui/theme.slint");
        let tints_line = theme
            .lines()
            .find(|line| line.contains("series-tints:"))
            .expect("theme.slint declares series-tints");

        assert_eq!(tints_line.matches('#').count(), shows::TINT_COUNT);
    }
}
