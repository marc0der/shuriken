//! The list of `specs/001-steel-thread.md`, drawn from the test library
//! (`specs/003-ui-test-harness.md`, ST-1).

use xtask::profiles::profile;

use crate::harness;
use crate::layout::{assert_layout, contains};
use crate::reference::assert_matches_reference;
use crate::screens;
use crate::tree::ElementTree;

#[test]
fn st1_the_list_draws_correctly_at_tv_1080() {
    let tv_1080 = profile("tv-1080").unwrap();
    let videos = screens::test_library();
    let list = screens::list(videos.clone(), tv_1080);
    let image = harness::snapshot(&list);
    let tree = ElementTree::read(&list);
    let page_rows = usize::try_from(list.get_page_rows()).unwrap();
    assert!(page_rows > 0, "the list shows no full row at tv-1080");

    let must_fit: Vec<_> = videos[..page_rows]
        .iter()
        .map(|video| video.name.as_str())
        .collect();
    assert_layout(&tree, tv_1080, "list", &must_fit, &["::list-row"]);

    let window = tree.nodes[0].rect;
    let names_in_window = tree
        .named("::name-text")
        .filter(|name| contains(window, name.rect))
        .count();
    assert_eq!(names_in_window, page_rows, "{tree:#?}");
    assert_matches_reference(&image, tv_1080, "list");
}
