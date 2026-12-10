//! The browse screen of `specs/005-browse-screen.md`, drawn from the test library.

use shuriken::app::App;
use xtask::profiles::profile;

use crate::harness;
use crate::layout::assert_layout;
use crate::reference::assert_matches_reference;
use crate::screens;
use crate::tree::ElementTree;

#[test]
fn the_series_row_draws_correctly_at_tv_1080() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    app.finish_scan(library.videos);
    let window = screens::browse(&mut app, tv_1080, |_| {});
    let image = harness::snapshot(&window);
    let tree = ElementTree::read(&window);

    let hints: Vec<_> = app
        .hints()
        .iter()
        .flat_map(|hint| [hint.glyph, hint.label])
        .collect();
    assert!(!hints.is_empty(), "the series row shows no hints");
    assert_layout(&tree, tv_1080, "series", &hints, &[]);
    assert_matches_reference(&image, tv_1080, "series");
}
