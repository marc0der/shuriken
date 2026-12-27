//! Slint bindings: the generated `AppWindow`, the code that writes `App` state into it, and the
//! bundled fonts it draws with.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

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
const INFO_REFRESH_INTERVAL: Duration = Duration::from_secs(1);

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

/// Whether the visible info panel's rows, last written at `written_at`, are due a write at `now`.
///
/// While the test redraw hook is on, only a panel that has just appeared is due: a write every
/// second would keep Xwayland from freeing its buffers (`rules/ui-testing.md`, RULE-008).
#[must_use]
pub fn info_rows_due(written_at: Option<Duration>, now: Duration, test_redraw: bool) -> bool {
    written_at.is_none_or(|at| !test_redraw && now.saturating_sub(at) >= INFO_REFRESH_INTERVAL)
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

/// Writes the volume pill's level and the seek pill from `app` into `window`, with the place
/// they share and the seek pill's widest width from `places`.
fn sync_pills(window: &AppWindow, app: &App, places: &frame::Places) {
    window.set_volume_centre(places.volume_centre);
    window.set_volume_level(SharedString::from(app.volume_pill().unwrap_or_default()));
    let (text, room, subtitles) = app
        .seek_pill()
        .map(|pill| (pill.text, pill.room, pill.subtitles))
        .unwrap_or_default();
    window.set_seek_pill_text(SharedString::from(text));
    window.set_seek_pill_room(SharedString::from(room));
    window.set_seek_pill_subtitles(subtitles);
    window.set_pill_widest(places.pill_widest);
}

/// Writes the browse screen's header, message, home rows, their scroll and key, selected
/// series, pills, cards, scroll positions, hints, position, error banner text and layout, the quit
/// dialog and its focus, and the playback layer's visibility, the heading, track chips, scrubber
/// and hints, the volume pill's level, the seek pill, the skip hint's label and time left, what
/// `AppWindow` measures the overlays with, and where the overlays, the skip hint and the picture
/// lie, from `app` into `window`, with the pills, cards and rows going into `models`.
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
    sync_pills(window, app, &places);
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
mod tests;
