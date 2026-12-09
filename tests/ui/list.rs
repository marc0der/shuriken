//! The list of `specs/001-steel-thread.md`, drawn from the test library
//! (`specs/003-ui-test-harness.md`, ST-1 and HT-4).

use xtask::profiles::{PROFILES, profile};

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

#[test]
fn st1_the_long_name_is_beyond_the_first_page() {
    let videos = screens::test_library();
    let (long_name_index, long_name) = videos
        .iter()
        .map(|video| &video.name)
        .enumerate()
        .max_by_key(|(_, name)| name.chars().count())
        .expect("the test library holds videos");
    assert!(long_name.chars().count() >= 200, "{long_name}");

    for profile in PROFILES {
        let list = screens::list(videos.clone(), profile);
        let page_rows = usize::try_from(list.get_page_rows()).unwrap();
        assert!(
            long_name_index > page_rows,
            "the long name is row {long_name_index}, within the {page_rows} rows of the first \
             page at {}",
            profile.name
        );
    }
}

#[test]
fn ht4_every_profile_draws_the_list() {
    let videos = screens::test_library();
    for profile in PROFILES {
        let list = screens::list(videos.clone(), profile);
        let image = harness::snapshot(&list);
        assert_eq!(
            (image.width(), image.height()),
            (profile.width, profile.height),
            "the list's snapshot at {}",
            profile.name
        );
    }
}
