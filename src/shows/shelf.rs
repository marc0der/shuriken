//! The shelves of a library: named groups of series or films, read from its folders.

use std::ops::Range;

use super::Film;

/// A named group of items, read from one folder of the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shelf {
    pub name: String,
    /// The indexes in `Shows::series` of the series the shelf's items show as, one after another.
    pub items: Range<usize>,
    pub kind: ShelfKind,
}

/// What a shelf holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShelfKind {
    Series,
    /// The shelf's films, in the order of its items.
    Films(Vec<Film>),
}
