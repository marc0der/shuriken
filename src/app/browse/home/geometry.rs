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
}
