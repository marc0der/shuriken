//! Layer A of the UI test harness: Slint windows drawn off screen at the display profiles
//! (`specs/003-ui-test-harness.md`).

mod broken;
mod harness;
mod layout;
mod list;
mod reference;
mod screens;
mod tree;

use std::path::Path;

use layout::{Check, Violation, assert_layout, check_layout};
use shuriken::library::Video;
use shuriken::ui::AppWindow;
use slint::{ComponentHandle, Rgba8Pixel, SharedPixelBuffer};
use tree::{ElementTree, Rect};
use xtask::profiles::profile;

slint::slint! {
    #[edition = "1.19"]
    export component WhiteSquare inherits Window {
        background: black;

        Rectangle {
            x: 10px;
            y: 10px;
            width: 30px;
            height: 30px;
            background: white;
        }
    }

    export component SlidingSquare inherits Window {
        in property <bool> moved;
        out property <length> square-x: square.x;

        square := Rectangle {
            x: root.moved ? 100px : 0px;
            width: 30px;
            height: 30px;
            animate x { duration: 100ms; }
        }
    }
}

/// The width of the bounding box of the image's light pixels, in physical pixels.
fn light_width(image: &SharedPixelBuffer<Rgba8Pixel>) -> u32 {
    let width = image.width() as usize;
    let light_columns = image
        .as_slice()
        .iter()
        .enumerate()
        .filter(|(_, pixel)| pixel.r >= 128)
        .map(|(index, _)| index % width);
    let (min, max) = light_columns.fold((usize::MAX, 0), |(min, max), column| {
        (min.min(column), max.max(column))
    });
    assert!(min <= max, "the image holds no light pixel");
    u32::try_from(max - min + 1).unwrap()
}

fn square_width_at(profile_name: &str) -> u32 {
    let profile = profile(profile_name).unwrap();
    let square = WhiteSquare::new().unwrap();
    harness::show_at(&square, profile);
    let image = harness::snapshot(&square);
    assert_eq!(
        (image.width(), image.height()),
        (profile.width, profile.height),
        "{profile_name}"
    );
    light_width(&image)
}

/// The white square drawn at `tv-720`, and a copy whose top-left pixel's red channel is raised by
/// `change`.
fn square_and_changed_copy(change: u8) -> (reference::Image, reference::Image) {
    harness::init();
    let square = WhiteSquare::new().unwrap();
    harness::show_at(&square, profile("tv-720").unwrap());
    let image = harness::snapshot(&square);
    let mut changed = image.clone();
    changed.make_mut_slice()[0].r += change;
    (image, changed)
}

/// Compares `image` with the reference `square.png` in `folder`, after writing `reference_image`
/// there when given. The output goes to `folder` too.
fn compare_square(
    image: &reference::Image,
    reference_image: Option<&reference::Image>,
    folder: &Path,
) -> Result<(), reference::Mismatch> {
    let tv_720 = profile("tv-720").unwrap();
    let reference_path = folder.join("square.png");
    if let Some(reference_image) = reference_image {
        reference::compare(
            reference_image,
            tv_720,
            "square",
            &reference_path,
            folder,
            true,
        )?;
    }
    reference::compare(image, tv_720, "square", &reference_path, folder, false)
}

#[test]
fn ht1_a_pixel_off_by_3_fails_the_reference_comparison() {
    let (image, changed) = square_and_changed_copy(3);
    let folder = tempfile::tempdir().unwrap();

    let mismatch = compare_square(&changed, Some(&image), folder.path()).unwrap_err();

    let message = mismatch.to_string();
    assert!(message.contains("the square screen at tv-720"), "{message}");
    assert!(message.contains("differs by 3"), "{message}");
    for written in [&mismatch.actual, &mismatch.diff] {
        assert!(written.is_file(), "{message}");
        assert!(
            message.contains(&written.display().to_string()),
            "{message}"
        );
    }
    assert_eq!(
        mismatch.actual,
        folder.path().join("tv-720/square.actual.png")
    );
    assert_eq!(mismatch.diff, folder.path().join("tv-720/square.diff.png"));
}

#[test]
fn ht1_a_pixel_off_by_1_passes_and_writes_a_difference_image() {
    let (image, changed) = square_and_changed_copy(1);
    let folder = tempfile::tempdir().unwrap();

    compare_square(&changed, Some(&image), folder.path()).unwrap();

    assert!(folder.path().join("tv-720/square.diff.png").is_file());
    assert!(folder.path().join("tv-720/square.actual.png").is_file());
}

#[test]
fn ht1_a_missing_reference_fails_the_comparison() {
    let (image, _) = square_and_changed_copy(0);
    let folder = tempfile::tempdir().unwrap();

    let mismatch = compare_square(&image, None, folder.path()).unwrap_err();

    let message = mismatch.to_string();
    assert!(message.contains("no reference image at"), "{message}");
    assert!(message.contains("tv-720"), "{message}");
    assert!(mismatch.actual.is_file(), "{message}");
}

#[test]
fn ht3_the_scale_reaches_the_render() {
    harness::init();
    let ratio = profile("legion-go-2").unwrap().scale() / profile("tv-1080").unwrap().scale();

    let at_tv_1080 = square_width_at("tv-1080");
    let at_legion_go_2 = square_width_at("legion-go-2");

    let expected = at_tv_1080 as f32 * ratio;
    assert!(
        (at_legion_go_2 as f32 - expected).abs() <= 1.0,
        "the square is {at_legion_go_2} px wide at legion-go-2 and {at_tv_1080} px at tv-1080; \
         expected {expected} px at legion-go-2"
    );
}

#[test]
fn finish_animations_ends_a_running_animation() {
    harness::init();
    let window = SlidingSquare::new().unwrap();
    harness::show_at(&window, profile("tv-720").unwrap());
    assert_eq!(window.get_square_x(), 0.0);
    harness::finish_animations();

    window.set_moved(true);
    let at_start = window.get_square_x();
    harness::finish_animations();

    assert_eq!(at_start, 0.0, "the square slides instead of jumping");
    assert_eq!(window.get_square_x(), 100.0);
}

/// The element tree of `window` after drawing it at `tv-720`.
fn rendered_at_tv_720(window: &impl ComponentHandle) -> ElementTree {
    harness::show_at(window, profile("tv-720").unwrap());
    harness::snapshot(window);
    ElementTree::read(window)
}

fn violation(check: Check, elements: &[&str], text: Option<&str>) -> Violation {
    Violation {
        check,
        elements: elements.iter().map(|&element| element.into()).collect(),
        text: text.map(Into::into),
    }
}

#[test]
fn ht2_the_clipped_check_fails_on_a_text_outside_its_parent_and_passes_it_fixed() {
    harness::init();
    let window = broken::ClippedText::new().unwrap();

    assert_eq!(
        check_layout(&rendered_at_tv_720(&window), &[], &[]),
        [violation(
            Check::Clipped,
            &["ClippedText::label", "ClippedText::card"],
            None
        )]
    );

    window.set_fixed(true);
    let tree = rendered_at_tv_720(&window);
    assert_layout(&tree, profile("tv-720").unwrap(), "clipped", &[], &[]);
}

#[test]
fn ht2_the_overlap_check_fails_on_overlapping_layout_siblings_and_passes_them_fixed() {
    harness::init();
    let window = broken::OverlappingSiblings::new().unwrap();

    assert_eq!(
        check_layout(&rendered_at_tv_720(&window), &[], &[]),
        [violation(
            Check::Overlap,
            &["OverlappingSiblings::first", "OverlappingSiblings::second"],
            None
        )]
    );

    window.set_fixed(true);
    let tree = rendered_at_tv_720(&window);
    assert_layout(&tree, profile("tv-720").unwrap(), "overlap", &[], &[]);
}

#[test]
fn ht2_the_elided_check_fails_on_a_must_fit_text_too_long_for_its_box_and_passes_it_fixed() {
    harness::init();
    let window = broken::ElidedLabel::new().unwrap();
    let label_text = window.get_label_text();
    assert_eq!(label_text.chars().count(), 30);
    let must_fit = [label_text.as_str()];

    assert_eq!(
        check_layout(&rendered_at_tv_720(&window), &must_fit, &[]),
        [violation(
            Check::Elided,
            &["ElidedLabel::label"],
            Some(&label_text)
        )]
    );

    window.set_fixed(true);
    let tree = rendered_at_tv_720(&window);
    assert_layout(&tree, profile("tv-720").unwrap(), "elided", &must_fit, &[]);
}

#[test]
fn ht2_the_touch_target_check_fails_on_a_small_tap_area_and_passes_it_fixed() {
    harness::init();
    let window = broken::SmallTapArea::new().unwrap();

    assert_eq!(
        check_layout(&rendered_at_tv_720(&window), &[], &[]),
        [violation(
            Check::TouchTarget,
            &["SmallTapArea::tap-area"],
            None
        )]
    );

    window.set_fixed(true);
    let tree = rendered_at_tv_720(&window);
    assert_layout(&tree, profile("tv-720").unwrap(), "touch target", &[], &[]);
}

/// `count` videos named `Episode 01.mkv` and up, in `/media/Series`.
fn episodes(count: usize) -> Vec<Video> {
    let root = Path::new("/media");
    (1..=count)
        .map(|number| {
            let path = root.join(format!("Series/Episode {number:02}.mkv"));
            Video::new(root, path, 1_400_000_000)
        })
        .collect()
}

/// The list of 12 episodes at `tv-1080`, and its element tree.
fn list_of_12_episodes_at_tv_1080() -> (AppWindow, ElementTree) {
    let list = screens::list(episodes(12), profile("tv-1080").unwrap());
    let tree = ElementTree::read(&list);
    (list, tree)
}

#[test]
fn element_tree_links_each_child_to_its_parent_below_a_window_sized_root() {
    let tv_1080 = profile("tv-1080").unwrap();
    let (_, tree) = list_of_12_episodes_at_tv_1080();

    let root = tree
        .nodes
        .first()
        .expect("the list's element tree has a root");
    assert_eq!(root.parent, None);
    assert_eq!(
        root.rect,
        Rect {
            x: 0.0,
            y: 0.0,
            width: tv_1080.width as f32 / tv_1080.scale(),
            height: tv_1080.height as f32 / tv_1080.scale(),
        }
    );
    for (index, node) in tree.nodes.iter().enumerate() {
        for &child in &node.children {
            assert_eq!(tree.nodes[child].parent, Some(index), "{node:?}");
        }
    }
}

#[test]
fn element_tree_reads_each_row_name_with_its_text_place_and_natural_size() {
    let (list, tree) = list_of_12_episodes_at_tv_1080();

    let row_height = list.get_row_height();
    let names: Vec<_> = tree.named("::name-text").collect();
    assert_eq!(names.len(), 11, "{tree:#?}");
    for (row, name) in names.iter().enumerate() {
        let list_row = tree
            .ancestors(name)
            .find(|ancestor| ancestor.name.ends_with("::list-row"))
            .unwrap_or_else(|| panic!("name text {row} lies in no list row"));
        assert!(
            (list_row.rect.y - row_height * row as f32).abs() < 0.01,
            "list row {row} is at {:?}",
            list_row.rect
        );
        assert_eq!(
            name.text.as_deref(),
            Some(format!("Episode {:02}.mkv", row + 1).as_str()),
            "{name:?}"
        );
        let natural_size = name.natural_size.expect("a name text has a natural size");
        assert!(natural_size.width > 0.0, "{name:?}");
        assert!(natural_size.height > 0.0, "{name:?}");
    }
}

#[test]
fn element_tree_marks_the_first_page_visible_and_the_11th_row_hidden() {
    let (_, tree) = list_of_12_episodes_at_tv_1080();

    let names: Vec<_> = tree.named("::name-text").collect();
    assert!(
        names[..10].iter().all(|name| name.visible),
        "the first page's names are visible: {names:#?}"
    );
    assert!(!names[10].visible, "{:?}", names[10]);
}

#[test]
fn element_tree_flags_layouts_taps_and_clips_and_sizes_only_texts() {
    let (_, tree) = list_of_12_episodes_at_tv_1080();

    assert!(tree.nodes.iter().any(|node| node.layout), "{tree:#?}");
    assert!(tree.nodes.iter().any(|node| node.taps), "{tree:#?}");
    assert!(tree.nodes.iter().any(|node| node.clips), "{tree:#?}");
    assert!(
        tree.nodes
            .iter()
            .filter(|node| node.text.is_none())
            .all(|node| node.natural_size.is_none()),
        "{tree:#?}"
    );
}

#[test]
fn a_test_window_tree_names_an_element_without_id_by_its_type() {
    harness::init();
    let square = WhiteSquare::new().unwrap();
    harness::show_at(&square, profile("tv-720").unwrap());

    let tree = ElementTree::read(&square);

    let rectangles: Vec<_> = tree.named("Rectangle").collect();
    assert_eq!(rectangles.len(), 1, "{tree:#?}");
    assert_eq!(
        rectangles[0].rect,
        Rect {
            x: 10.0,
            y: 10.0,
            width: 30.0,
            height: 30.0,
        }
    );
}
