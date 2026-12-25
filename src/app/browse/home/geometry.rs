//! Where the rows of the home screen lie on the page, from the lengths the window measures.

use super::Row;

/// The lengths of the home screen that the window measures, all in the unit it lays out in.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Metrics {
    /// The height of the rows area.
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
    /// A row's heading, then its tiles, or its message when it has none.
    fn row_height(&self, row: &Row) -> f32 {
        let body = if row.items.is_empty() {
            self.message
        } else {
            self.tile
        };
        self.heading + body
    }
}

/// How far below the top of the page each of `rows` starts, the first at 0 and each next one
/// `row_gap` below the row above (`specs/026-home-screen.md, FR-2`).
pub(super) fn row_tops(rows: &[Row], metrics: Metrics) -> Vec<f32> {
    rows.iter()
        .scan(0.0, |next, row| {
            let top = *next;
            *next = top + metrics.row_height(row) + metrics.row_gap;
            Some(top)
        })
        .collect()
}

/// How far the page scrolls so that row `focused` stands at the top of the rows area: its own top,
/// except while only empty rows lie above it and its tiles end within the area, when the page
/// stays at 0 so that those rows show (`specs/026-home-screen.md, FR-5`).
pub(super) fn page_scroll(rows: &[Row], focused: usize, metrics: Metrics) -> f32 {
    let (Some(row), Some(&top)) = (rows.get(focused), row_tops(rows, metrics).get(focused)) else {
        return 0.0;
    };
    let only_empty_rows_above = rows[..focused].iter().all(|above| above.items.is_empty());
    let ends_within_area = top + metrics.row_height(row) <= metrics.area;
    if only_empty_rows_above && ends_within_area {
        0.0
    } else {
        top
    }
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

        assert_eq!(row_tops(&rows, METRICS), [0.0, 113.0, 226.0]);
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

        assert_eq!(row_tops(&rows, METRICS), [0.0, 113.0, 146.0, 259.0, 292.0]);
    }

    #[test]
    fn rows_of_no_height_still_lie_a_gap_apart() {
        let metrics = Metrics {
            row_gap: 4.0,
            ..Metrics::default()
        };
        let rows = [row_of(&[0]), row_of(&[1]), row_of(&[2])];

        assert_eq!(row_tops(&rows, metrics), [0.0, 4.0, 8.0]);
    }

    #[test]
    fn no_rows_have_no_tops() {
        assert_eq!(row_tops(&[], METRICS), Vec::<f32>::new());
    }

    #[test]
    fn rows_lie_on_the_top_of_the_page_while_no_length_is_measured() {
        let rows = [row_of(&[0]), row_of(&[]), row_of(&[1])];

        assert_eq!(row_tops(&rows, Metrics::default()), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn the_page_scrolls_to_the_top_of_the_focused_row_and_to_that_of_the_last_row_too() {
        let rows = [row_of(&[0, 1]), row_of(&[2]), row_of(&[3, 4, 5])];

        let scrolls: Vec<f32> = (0..3).map(|row| page_scroll(&rows, row, METRICS)).collect();

        assert_eq!(scrolls, [0.0, 113.0, 226.0]);
    }

    #[test]
    fn the_page_stays_at_0_for_the_first_row_with_tiles_below_empty_rows_while_its_tiles_end_within_the_area()
     {
        let rows = [row_of(&[]), row_of(&[]), row_of(&[0, 1]), row_of(&[2])];
        let tiles_end = 30.0 + 3.0 + 30.0 + 3.0 + 110.0;

        let area_to = |area| page_scroll(&rows, 2, Metrics { area, ..METRICS });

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
        );

        assert_eq!(scroll, 66.0);
    }

    #[test]
    fn the_page_scrolls_to_a_row_that_a_row_with_tiles_lies_above_even_when_it_fits_the_area() {
        let rows = [row_of(&[]), row_of(&[0]), row_of(&[]), row_of(&[1])];

        assert_eq!(page_scroll(&rows, 3, METRICS), 33.0 + 113.0 + 33.0);
    }

    #[test]
    fn the_page_stays_at_0_without_a_focused_row() {
        let rows = [row_of(&[0]), row_of(&[1])];

        assert_eq!(page_scroll(&rows, 2, METRICS), 0.0);
        assert_eq!(page_scroll(&[], 0, METRICS), 0.0);
    }
}
