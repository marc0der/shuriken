//! Where the rows of the home screen and the lines of a wrapping row lie on the page, from the
//! lengths the window measures.

use std::ops::Range;

use super::Row;
use crate::app::browse::scrolled_by;

/// The lengths of the home screen that the window measures, all in the unit it lays out in.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Metrics {
    /// The length from the first line's place to the bottom of the rows area, half a `line_gap`
    /// less than the area's height.
    pub area: f32,
    /// A row's heading with the gap below it.
    pub heading: f32,
    /// A line of tiles.
    pub tile: f32,
    /// The line that stands in place of the tiles of an empty shelf.
    pub message: f32,
    /// The gap between two rows.
    pub row_gap: f32,
    /// The gap between two lines of tiles in the shelf grid.
    pub line_gap: f32,
}

impl Metrics {
    /// A line of `row`: its message when it has no items, else a line of tiles.
    fn line_height(&self, row: &Row) -> f32 {
        if row.items.is_empty() {
            self.message
        } else {
            self.tile
        }
    }

    /// A row's heading, then its lines, `line_gap` apart, with `columns` tiles across.
    fn row_height(&self, row: &Row, columns: usize) -> f32 {
        let lines = row.line_count(columns);
        let gaps = lines.saturating_sub(1);
        self.heading
            + count_as_length(lines) * self.line_height(row)
            + count_as_length(gaps) * self.line_gap
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a count of lines is far below 2^24, where an f32 stops holding every whole number"
)]
fn count_as_length(count: usize) -> f32 {
    count as f32
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "checked finite and not negative; rounds down, saturates at usize::MAX"
)]
fn whole_count(quotient: f32) -> usize {
    if quotient.is_finite() && quotient >= 0.0 {
        quotient as usize
    } else {
        0
    }
}

/// How far below the top of the page each of `rows` starts, the first at 0 and each next one
/// `row_gap` below the row above, with `columns` tiles across a wrapping row
/// (`specs/026-home-screen.md, FR-2`, `FR-4`).
pub(super) fn row_tops(rows: &[Row], metrics: Metrics, columns: usize) -> Vec<f32> {
    rows.iter()
        .scan(0.0, |next, row| {
            let top = *next;
            *next = top + metrics.row_height(row, columns) + metrics.row_gap;
            Some(top)
        })
        .collect()
}

/// How far below the top of the page line `line` of the row that starts at `row_top` starts: below
/// the row's heading, and `tile` plus `line_gap` for each line above it.
fn line_top(row_top: f32, line: usize, metrics: Metrics) -> f32 {
    row_top + metrics.heading + count_as_length(line) * (metrics.tile + metrics.line_gap)
}

/// How many lines a page moves in a wrapping row: the whole lines that fit in the rows area,
/// `line_gap` apart, and at least one (`specs/026-home-screen.md, FR-7`).
pub(super) fn lines_per_page(metrics: Metrics) -> usize {
    let fitting = (metrics.area + metrics.line_gap) / (metrics.tile + metrics.line_gap);
    whole_count(fitting).max(1)
}

/// How far the page scrolls so that the focused line of row `focused` stands at the top of the
/// rows area: the row's own top on its first line, else the line's top, except while empty rows
/// and no other lie above the row and the line ends within the area, when the page stays at 0 so
/// that those rows show (`specs/026-home-screen.md, FR-5`).
pub(super) fn page_scroll(rows: &[Row], focused: usize, metrics: Metrics, columns: usize) -> f32 {
    let tops = row_tops(rows, metrics, columns);
    let (Some(row), Some(&top)) = (rows.get(focused), tops.get(focused)) else {
        return 0.0;
    };
    let line = row.focused_line(columns);
    scroll_to_line(
        row,
        top,
        line,
        only_empty_rows_above(rows, focused),
        metrics,
    )
}

/// A line of tiles of a row that has items.
#[derive(Debug, Clone, Copy)]
pub(super) struct TileLine {
    /// The row's index among the rows.
    pub row: usize,
    /// The line's place in its row.
    pub line: usize,
    /// How far below the top of the page the row starts.
    row_top: f32,
}

impl TileLine {
    /// How far below the top of the page the line's tiles start.
    fn start(self, metrics: Metrics) -> f32 {
        line_top(self.row_top, self.line, metrics)
    }
}

/// Every line of tiles of `rows` in page order, with `columns` tiles across a wrapping row. An
/// empty row has none.
fn tile_lines(
    rows: &[Row],
    metrics: Metrics,
    columns: usize,
) -> impl Iterator<Item = TileLine> + '_ {
    row_tops(rows, metrics, columns)
        .into_iter()
        .enumerate()
        .filter(|&(row, _)| !rows[row].items.is_empty())
        .flat_map(move |(row, row_top)| {
            (0..rows[row].line_count(columns)).map(move |line| TileLine { row, line, row_top })
        })
}

/// Every place the page rests in: the scroll that `page_scroll` gives for each line of each row
/// with items, in page order, each place once. An empty row has no line to rest on
/// (`specs/026-home-screen.md, FR-11`).
pub(super) fn stops(rows: &[Row], metrics: Metrics, columns: usize) -> Vec<f32> {
    let mut stops: Vec<f32> = tile_lines(rows, metrics, columns)
        .map(|at| {
            let after_empty_rows = only_empty_rows_above(rows, at.row);
            let row = &rows[at.row];
            scroll_to_line(row, at.row_top, at.line, after_empty_rows, metrics)
        })
        .collect();
    stops.dedup();
    stops
}

/// The line of tiles that the focus moves to when a drag leaves the page at `scroll` with the
/// focused line of row `focused` not whole inside the rows area: the first line from the top that
/// shows whole, or else the line with most of its height inside the area, the upper of two with
/// as much. `None` when the focused line shows whole, so the focus stays
/// (`specs/026-home-screen.md, FR-11`).
pub(super) fn line_to_focus(
    rows: &[Row],
    focused: usize,
    scroll: f32,
    metrics: Metrics,
    columns: usize,
) -> Option<TileLine> {
    let area_end = scroll + metrics.area;
    let shows_whole = |at: &TileLine| {
        let start = at.start(metrics);
        scroll <= start && start + metrics.tile <= area_end
    };
    let height_inside = |at: &TileLine| {
        let start = at.start(metrics);
        ((start + metrics.tile).min(area_end) - start.max(scroll)).max(0.0)
    };
    let focused_line = rows.get(focused)?.focused_line(columns);
    let lines: Vec<TileLine> = tile_lines(rows, metrics, columns).collect();
    let focused_at = lines
        .iter()
        .find(|at| at.row == focused && at.line == focused_line)?;
    if shows_whole(focused_at) {
        return None;
    }
    let most_inside = || {
        lines.iter().copied().reduce(|best, next| {
            if height_inside(&next) > height_inside(&best) {
                next
            } else {
                best
            }
        })
    };
    lines.iter().copied().find(shows_whole).or_else(most_inside)
}

/// The place `by` stops after the one of `stops` nearest `scroll`, the earlier of two equally
/// near, stopping on the first and on the last stop. `None` without stops.
pub(super) fn stop_after(stops: &[f32], scroll: f32, by: i32) -> Option<f32> {
    let (nearest, _) = stops
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (*a - scroll).abs().total_cmp(&(*b - scroll).abs()))?;
    stops.get(scrolled_by(nearest, by, 1, stops.len())).copied()
}

/// Whether row `index` has rows above it and every one of them is empty.
fn only_empty_rows_above(rows: &[Row], index: usize) -> bool {
    index > 0 && rows[..index].iter().all(|above| above.items.is_empty())
}

/// How far the page scrolls so that line `line` of `row`, which starts `top` below the top of the
/// page, stands at the top of the rows area.
fn scroll_to_line(
    row: &Row,
    top: f32,
    line: usize,
    after_empty_rows: bool,
    metrics: Metrics,
) -> f32 {
    let line_start = line_top(top, line, metrics);
    let ends_within_area = line_start + metrics.line_height(row) <= metrics.area;
    if after_empty_rows && ends_within_area {
        0.0
    } else if line == 0 {
        top
    } else {
        line_start
    }
}

/// The lines of a row of `lines` lines, starting at `row_top`, that the rows area shows while the
/// page is scrolled by `scroll`: from the first line that ends below the area's top edge to the
/// last that starts above its bottom edge, so a line that an edge cuts shows. It is `0..0` when no
/// line shows (`specs/026-home-screen.md, FR-5`).
pub(super) fn shown_lines(
    lines: usize,
    row_top: f32,
    scroll: f32,
    metrics: Metrics,
) -> Range<usize> {
    let starts_at = |line| line_top(row_top, line, metrics);
    let first = match (0..lines).rev().find(|&line| starts_at(line) <= scroll) {
        Some(line) if starts_at(line) + metrics.tile > scroll => line,
        Some(line) => line + 1,
        None => 0,
    };
    let end = (0..lines)
        .take_while(|&line| starts_at(line) < scroll + metrics.area)
        .count();
    if end > first { first..end } else { 0..0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::browse::home::RowId;

    const METRICS: Metrics = Metrics {
        area: 1000.0,
        heading: 10.0,
        tile: 100.0,
        message: 20.0,
        row_gap: 3.0,
        line_gap: 7.0,
    };

    const COLUMNS: usize = 3;

    fn row_of(items: &[usize]) -> Row {
        Row {
            id: RowId::Shelf(0),
            items: items.to_vec(),
            current: 0,
            first: 0,
            wraps: false,
        }
    }

    #[test]
    fn a_row_of_tiles_is_its_heading_and_a_line_of_tiles_high_and_the_next_lies_a_gap_below() {
        let rows = [row_of(&[0, 1]), row_of(&[2]), row_of(&[3, 4, 5])];

        assert_eq!(row_tops(&rows, METRICS, COLUMNS), [0.0, 113.0, 226.0]);
    }

    #[test]
    fn an_empty_shelf_is_as_tall_as_its_heading_and_its_message() {
        let rows = [
            row_of(&[0]),
            row_of(&[]),
            row_of(&[1]),
            row_of(&[]),
            row_of(&[2]),
        ];

        assert_eq!(
            row_tops(&rows, METRICS, COLUMNS),
            [0.0, 113.0, 146.0, 259.0, 292.0]
        );
    }

    #[test]
    fn rows_of_no_height_still_lie_a_gap_apart() {
        let metrics = Metrics {
            row_gap: 4.0,
            ..Metrics::default()
        };
        let rows = [row_of(&[0]), row_of(&[1]), row_of(&[2])];

        assert_eq!(row_tops(&rows, metrics, COLUMNS), [0.0, 4.0, 8.0]);
    }

    #[test]
    fn no_rows_have_no_tops() {
        assert_eq!(row_tops(&[], METRICS, COLUMNS), Vec::<f32>::new());
    }

    #[test]
    fn rows_lie_on_the_top_of_the_page_while_no_length_is_measured() {
        let rows = [row_of(&[0]), row_of(&[]), row_of(&[1])];

        assert_eq!(
            row_tops(&rows, Metrics::default(), COLUMNS),
            [0.0, 0.0, 0.0]
        );
    }

    #[test]
    fn a_page_is_the_whole_lines_that_fit_the_area_with_the_gaps_between_them() {
        let area_of = |lines: f32| lines * 100.0 + (lines - 1.0) * 7.0;
        let pages: Vec<usize> = [1.0, 2.0, 3.0, 9.0]
            .iter()
            .map(|&lines| {
                lines_per_page(Metrics {
                    area: area_of(lines),
                    ..METRICS
                })
            })
            .collect();
        let just_short: Vec<usize> = [2.0, 3.0]
            .iter()
            .map(|&lines| {
                lines_per_page(Metrics {
                    area: area_of(lines) - 0.5,
                    ..METRICS
                })
            })
            .collect();

        assert_eq!(pages, [1, 2, 3, 9]);
        assert_eq!(just_short, [1, 2]);
    }

    #[test]
    fn a_page_is_at_least_one_line_whatever_the_lengths() {
        let page_with = |area, tile, line_gap| {
            lines_per_page(Metrics {
                area,
                tile,
                line_gap,
                ..METRICS
            })
        };

        assert_eq!(lines_per_page(Metrics::default()), 1);
        assert_eq!(page_with(50.0, 100.0, 7.0), 1);
        assert_eq!(page_with(-300.0, 100.0, 7.0), 1);
        assert_eq!(page_with(300.0, 0.0, 0.0), 1);
        assert_eq!(page_with(f32::NAN, 100.0, 7.0), 1);
    }

    #[test]
    fn the_page_scrolls_to_the_top_of_the_focused_row_and_to_that_of_the_last_row_too() {
        let rows = [row_of(&[0, 1]), row_of(&[2]), row_of(&[3, 4, 5])];

        let scrolls: Vec<f32> = (0..3)
            .map(|row| page_scroll(&rows, row, METRICS, COLUMNS))
            .collect();

        assert_eq!(scrolls, [0.0, 113.0, 226.0]);
    }

    #[test]
    fn the_page_stays_at_0_for_the_first_row_with_tiles_below_empty_rows_while_its_tiles_end_within_the_area()
     {
        let rows = [row_of(&[]), row_of(&[]), row_of(&[0, 1]), row_of(&[2])];
        let tiles_end = 30.0 + 3.0 + 30.0 + 3.0 + 110.0;

        let area_to = |area| page_scroll(&rows, 2, Metrics { area, ..METRICS }, COLUMNS);

        assert_eq!(area_to(tiles_end + 1.0), 0.0);
        assert_eq!(area_to(tiles_end), 0.0);
    }

    #[test]
    fn the_page_scrolls_to_the_first_row_with_tiles_when_its_tiles_end_below_the_area() {
        let rows = [row_of(&[]), row_of(&[]), row_of(&[0, 1]), row_of(&[2])];
        let tiles_end = 30.0 + 3.0 + 30.0 + 3.0 + 110.0;

        let scroll = page_scroll(
            &rows,
            2,
            Metrics {
                area: tiles_end - 1.0,
                ..METRICS
            },
            COLUMNS,
        );

        assert_eq!(scroll, 66.0);
    }

    #[test]
    fn the_page_scrolls_to_a_row_that_a_row_with_tiles_lies_above_even_when_it_fits_the_area() {
        let rows = [row_of(&[]), row_of(&[0]), row_of(&[]), row_of(&[1])];

        assert_eq!(page_scroll(&rows, 3, METRICS, COLUMNS), 33.0 + 113.0 + 33.0);
    }

    #[test]
    fn the_page_stays_at_0_without_a_focused_row() {
        let rows = [row_of(&[0]), row_of(&[1])];

        assert_eq!(page_scroll(&rows, 2, METRICS, COLUMNS), 0.0);
        assert_eq!(page_scroll(&[], 0, METRICS, COLUMNS), 0.0);
    }

    fn wrapping_row(count: usize, current: usize) -> Row {
        Row {
            id: RowId::Shelf(0),
            items: (0..count).collect(),
            current,
            first: 0,
            wraps: true,
        }
    }

    #[test]
    fn a_wrapping_row_is_its_heading_and_each_of_its_lines_high_with_a_gap_between_lines() {
        let rows = [wrapping_row(7, 0), row_of(&[9])];

        assert_eq!(row_tops(&rows, METRICS, COLUMNS), [0.0, 10.0 + 314.0 + 3.0]);
    }

    #[test]
    fn a_wrapping_row_has_a_line_for_each_started_set_of_columns_and_none_for_a_remainder() {
        let tops = |count| row_tops(&[wrapping_row(count, 0), row_of(&[9])], METRICS, COLUMNS)[1];

        assert_eq!(tops(1), 113.0);
        assert_eq!(tops(3), 113.0);
        assert_eq!(tops(4), 10.0 + 207.0 + 3.0);
        assert_eq!(tops(6), 10.0 + 207.0 + 3.0);
        assert_eq!(tops(7), 10.0 + 314.0 + 3.0);
    }

    #[test]
    fn a_wrapping_row_without_items_is_as_high_as_its_heading_and_its_message() {
        let rows = [wrapping_row(0, 0), row_of(&[9])];

        assert_eq!(row_tops(&rows, METRICS, COLUMNS), [0.0, 33.0]);
    }

    #[test]
    fn a_line_starts_below_the_heading_and_a_tile_and_a_gap_for_each_line_above_it() {
        let tops: Vec<f32> = (0..3).map(|line| line_top(50.0, line, METRICS)).collect();

        assert_eq!(tops, [60.0, 167.0, 274.0]);
    }

    #[test]
    fn the_page_scrolls_to_the_top_of_the_focused_line_and_to_the_top_of_the_row_on_its_first() {
        let scrolls: Vec<f32> = [0, 2, 3, 4, 5, 6]
            .into_iter()
            .map(|current| {
                let rows = [row_of(&[0]), wrapping_row(7, current)];
                page_scroll(&rows, 1, METRICS, COLUMNS)
            })
            .collect();

        let lines = [113.0, 113.0, 230.0, 230.0, 230.0, 337.0];
        assert_eq!(scrolls, lines);
    }

    #[test]
    fn the_page_scrolls_by_the_line_of_the_focused_tile_with_the_columns_it_is_given() {
        let rows = [row_of(&[0]), wrapping_row(7, 4)];

        let scrolls: Vec<f32> = [1, 2, 3, 4]
            .into_iter()
            .map(|columns| page_scroll(&rows, 1, METRICS, columns))
            .collect();

        assert_eq!(scrolls, [113.0 + 10.0 + 4.0 * 107.0, 337.0, 230.0, 230.0]);
    }

    #[test]
    fn the_page_stays_at_0_for_a_line_below_empty_rows_while_that_line_ends_within_the_area() {
        let rows = [row_of(&[]), wrapping_row(7, 3)];
        let line_ends = 33.0 + 10.0 + 107.0 + 100.0;

        let area_to = |area| page_scroll(&rows, 1, Metrics { area, ..METRICS }, COLUMNS);

        assert_eq!(area_to(line_ends), 0.0);
        assert_eq!(area_to(line_ends - 1.0), 150.0);
    }

    #[test]
    fn the_page_rests_at_the_top_of_each_row_with_tiles_and_at_each_line_of_a_wrapping_row() {
        let rows = [row_of(&[0, 1]), row_of(&[2]), wrapping_row(7, 0)];

        assert_eq!(
            stops(&rows, METRICS, COLUMNS),
            [0.0, 113.0, 226.0, 343.0, 450.0]
        );
    }

    #[test]
    fn an_empty_row_gives_the_page_no_place_to_rest() {
        let rows = [row_of(&[0]), row_of(&[]), row_of(&[1]), row_of(&[])];

        assert_eq!(stops(&rows, METRICS, COLUMNS), [0.0, 146.0]);
    }

    #[test]
    fn rows_without_tiles_give_the_page_no_place_to_rest() {
        assert_eq!(stops(&[], METRICS, COLUMNS), Vec::<f32>::new());
        let empty = [row_of(&[]), wrapping_row(0, 0), row_of(&[])];
        assert_eq!(stops(&empty, METRICS, COLUMNS), Vec::<f32>::new());
    }

    #[test]
    fn the_first_row_with_tiles_below_empty_rows_is_a_place_that_shows_them_while_its_tiles_fit() {
        let rows = [row_of(&[]), row_of(&[]), row_of(&[0, 1]), row_of(&[2])];
        let tiles_end = 30.0 + 3.0 + 30.0 + 3.0 + 110.0;
        let stops_with_area = |area| stops(&rows, Metrics { area, ..METRICS }, COLUMNS);

        assert_eq!(stops_with_area(tiles_end), [0.0, 179.0]);
        assert_eq!(stops_with_area(tiles_end - 1.0), [66.0, 179.0]);
    }

    #[test]
    fn lines_that_share_a_place_give_the_page_that_place_once() {
        let rows = [row_of(&[]), wrapping_row(7, 0)];
        let stops_with_area = |area| stops(&rows, Metrics { area, ..METRICS }, COLUMNS);

        assert_eq!(stops_with_area(1000.0), [0.0]);
        assert_eq!(stops_with_area(250.0), [0.0, 257.0]);
        assert_eq!(stops_with_area(249.0), [0.0, 150.0, 257.0]);
        assert_eq!(stops_with_area(142.0), [33.0, 150.0, 257.0]);
    }

    #[test]
    fn the_places_of_the_page_are_those_that_page_scroll_gives_each_line_of_each_row_with_tiles() {
        let mut rows = [
            row_of(&[0, 1]),
            row_of(&[]),
            row_of(&[2]),
            wrapping_row(7, 0),
        ];
        let mut places = Vec::new();
        for (focused, current) in [(0, 0), (2, 0), (3, 0), (3, 3), (3, 6)] {
            rows[focused].current = current;
            places.push(page_scroll(&rows, focused, METRICS, COLUMNS));
        }

        assert_eq!(places, [0.0, 146.0, 259.0, 376.0, 483.0]);
        assert_eq!(stops(&rows, METRICS, COLUMNS), places);
    }

    #[test]
    fn a_stop_after_the_nearest_stop_moves_that_many_stops_and_stops_on_the_first_and_last() {
        let stops = [0.0, 113.0, 226.0];
        let after = |scroll, by| stop_after(&stops, scroll, by);

        assert_eq!(after(113.0, 0), Some(113.0));
        assert_eq!(after(113.0, 1), Some(226.0));
        assert_eq!(after(113.0, -1), Some(0.0));
        assert_eq!(after(0.0, 2), Some(226.0));
        assert_eq!(after(226.0, -2), Some(0.0));
        assert_eq!(after(113.0, 9), Some(226.0));
        assert_eq!(after(113.0, i32::MAX), Some(226.0));
        assert_eq!(after(113.0, -9), Some(0.0));
        assert_eq!(after(113.0, i32::MIN), Some(0.0));
    }

    #[test]
    fn a_scroll_between_two_stops_counts_from_the_nearer_one_and_from_the_earlier_on_a_tie() {
        let stops = [0.0, 100.0, 300.0];
        let after = |scroll, by| stop_after(&stops, scroll, by);

        assert_eq!(after(120.0, 0), Some(100.0));
        assert_eq!(after(120.0, 1), Some(300.0));
        assert_eq!(after(210.0, 0), Some(300.0));
        assert_eq!(after(200.0, 0), Some(100.0));
        assert_eq!(after(50.0, 0), Some(0.0));
        assert_eq!(after(-30.0, 0), Some(0.0));
        assert_eq!(after(900.0, -1), Some(100.0));
    }

    #[test]
    fn without_stops_there_is_no_stop_to_move_to() {
        assert_eq!(stop_after(&[], 0.0, 1), None);
        assert_eq!(stop_after(&[40.0], 0.0, 3), Some(40.0));
        assert_eq!(stop_after(&[40.0], 99.0, -3), Some(40.0));
    }

    fn focus_line_after(
        rows: &[Row],
        focused: usize,
        scroll: f32,
        area: f32,
    ) -> Option<(usize, usize)> {
        let metrics = Metrics { area, ..METRICS };
        line_to_focus(rows, focused, scroll, metrics, COLUMNS).map(|at| (at.row, at.line))
    }

    #[test]
    fn the_focus_stays_while_the_focused_line_lies_whole_in_the_area_edges_included() {
        let rows = [row_of(&[0]), row_of(&[1])];

        assert_eq!(focus_line_after(&rows, 1, 0.0, 1000.0), None);
        assert_eq!(focus_line_after(&rows, 1, 0.0, 223.0), None);
        assert_eq!(focus_line_after(&rows, 1, 123.0, 100.0), None);
        assert_eq!(focus_line_after(&rows, 0, 10.0, 100.0), None);
    }

    #[test]
    fn a_focused_line_that_an_edge_of_the_area_cuts_gives_the_first_line_from_the_top_that_shows() {
        let rows = [row_of(&[0]), row_of(&[1]), row_of(&[2])];

        assert_eq!(focus_line_after(&rows, 1, 0.0, 222.0), Some((0, 0)));
        assert_eq!(focus_line_after(&rows, 0, 11.0, 1000.0), Some((1, 0)));
        assert_eq!(focus_line_after(&rows, 0, 124.0, 1000.0), Some((2, 0)));
        assert_eq!(focus_line_after(&rows, 2, 0.0, 1000.0), None);
    }

    #[test]
    fn without_a_line_that_shows_whole_the_line_with_most_of_its_height_in_the_area_is_the_one() {
        let rows = [row_of(&[0]), row_of(&[1]), row_of(&[2])];

        assert_eq!(focus_line_after(&rows, 0, 113.0, 60.0), Some((1, 0)));
        assert_eq!(focus_line_after(&rows, 2, 113.0, 60.0), Some((1, 0)));
        assert_eq!(focus_line_after(&rows, 1, 113.0, 60.0), Some((1, 0)));
        assert_eq!(focus_line_after(&rows, 1, 60.0, 60.0), Some((0, 0)));
    }

    #[test]
    fn of_two_lines_that_show_equally_the_upper_one_is_the_one() {
        let rows = [row_of(&[0]), row_of(&[1])];

        assert_eq!(focus_line_after(&rows, 1, 66.5, 100.0), Some((0, 0)));
        assert_eq!(focus_line_after(&rows, 0, 66.5, 100.0), Some((0, 0)));
    }

    #[test]
    fn an_empty_row_has_no_line_to_give_even_where_its_message_shows_whole() {
        let rows = [row_of(&[]), row_of(&[0]), row_of(&[1])];

        assert_eq!(focus_line_after(&rows, 2, 0.0, 200.0), Some((1, 0)));
        assert_eq!(focus_line_after(&rows, 0, 0.0, 200.0), None);
    }

    #[test]
    fn a_wrapping_row_gives_its_lines_one_at_a_time() {
        let rows = [wrapping_row(7, 4)];
        let focus_line = |scroll, area| focus_line_after(&rows, 0, scroll, area);

        assert_eq!(focus_line(117.0, 100.0), None);
        assert_eq!(focus_line(224.0, 207.0), Some((0, 2)));
        assert_eq!(focus_line(0.0, 217.0), None);
        assert_eq!(focus_line(0.0, 216.0), Some((0, 0)));
    }

    #[test]
    fn no_line_is_given_without_a_focused_row_or_while_the_focused_row_is_empty() {
        let rows = [row_of(&[0]), row_of(&[])];

        assert_eq!(focus_line_after(&rows, 1, 113.0, 60.0), None);
        assert_eq!(focus_line_after(&rows, 2, 113.0, 60.0), None);
        assert_eq!(focus_line_after(&[], 0, 0.0, 60.0), None);
    }

    #[test]
    fn the_rows_area_shows_the_lines_from_its_top_edge_to_the_one_its_bottom_edge_cuts() {
        let shown = |scroll, area| shown_lines(3, 113.0, scroll, Metrics { area, ..METRICS });

        assert_eq!(shown(113.0, 900.0), 0..3);
        assert_eq!(shown(113.0, 200.0), 0..2);
        assert_eq!(shown(230.0, 100.0), 1..2);
        assert_eq!(shown(230.0, 108.0), 1..3);
        assert_eq!(shown(337.0, 900.0), 2..3);
    }

    #[test]
    fn a_line_that_starts_on_the_bottom_edge_of_the_rows_area_does_not_show() {
        let shown = |area| shown_lines(3, 113.0, 230.0, Metrics { area, ..METRICS });

        assert_eq!(shown(107.0), 1..2);
        assert_eq!(shown(107.5), 1..3);
    }

    #[test]
    fn a_line_that_ends_on_or_above_the_top_edge_of_the_rows_area_does_not_show() {
        let shown = |scroll| shown_lines(3, 113.0, scroll, METRICS);

        assert_eq!(shown(231.0), 1..3);
        assert_eq!(shown(329.5), 1..3);
        assert_eq!(shown(330.0), 2..3);
        assert_eq!(shown(437.0), 0..0);
    }

    #[test]
    fn no_line_shows_while_the_row_lies_below_the_area_or_while_no_length_is_measured() {
        let below = Metrics {
            area: 100.0,
            ..METRICS
        };

        assert_eq!(shown_lines(3, 113.0, 0.0, below), 0..0);
        assert_eq!(shown_lines(3, 0.0, 0.0, Metrics::default()), 0..0);
        assert_eq!(shown_lines(0, 0.0, 0.0, METRICS), 0..0);
    }
}
