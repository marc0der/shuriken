//! Layer A of the UI test harness: Slint windows drawn off screen at the display profiles
//! (`specs/003-ui-test-harness.md`).

mod broken;
mod browse;
mod harness;
mod layout;
mod playback;
mod progress;
mod reference;
mod screens;
mod skip;
mod steady;
mod tree;

use std::path::Path;

use layout::{
    Check, FocusGrowth, REFERENCE_HEIGHT, TOLERANCE, Violation, assert_layout, check_layout,
    contains,
};
use shuriken::app::App;
use shuriken::library::Video;
use shuriken::ui::AppWindow;
use slint::{ComponentHandle, Rgba8Pixel, SharedPixelBuffer};
use tree::{ElementTree, Node, Rect};
use xtask::profiles::{Profile, profile};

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

/// The element tree of `window` after drawing it at `profile`.
fn rendered_at(window: &impl ComponentHandle, profile: &Profile) -> ElementTree {
    harness::show_at(window, profile);
    harness::snapshot(window);
    ElementTree::read(window)
}

/// The element tree of `window` after drawing it at `tv-720`.
fn rendered_at_tv_720(window: &impl ComponentHandle) -> ElementTree {
    rendered_at(window, profile("tv-720").unwrap())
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
        check_layout(
            &rendered_at_tv_720(&window),
            &[],
            &[],
            FocusGrowth::NO_SHADOW
        ),
        [violation(
            Check::Clipped,
            &["ClippedText::label", "ClippedText::card"],
            None
        )]
    );

    window.set_fixed(true);
    let tree = rendered_at_tv_720(&window);
    assert_layout(
        &tree,
        profile("tv-720").unwrap(),
        "clipped",
        &[],
        &[],
        FocusGrowth::NO_SHADOW,
    );
}

#[test]
fn ht2_the_overlap_check_fails_on_overlapping_layout_siblings_and_passes_them_fixed() {
    harness::init();
    let window = broken::OverlappingSiblings::new().unwrap();

    assert_eq!(
        check_layout(
            &rendered_at_tv_720(&window),
            &[],
            &[],
            FocusGrowth::NO_SHADOW
        ),
        [violation(
            Check::Overlap,
            &["OverlappingSiblings::first", "OverlappingSiblings::second"],
            None
        )]
    );

    window.set_fixed(true);
    let tree = rendered_at_tv_720(&window);
    assert_layout(
        &tree,
        profile("tv-720").unwrap(),
        "overlap",
        &[],
        &[],
        FocusGrowth::NO_SHADOW,
    );
}

#[test]
fn ht2_the_elided_check_fails_on_a_must_fit_text_too_long_for_its_box_and_passes_it_fixed() {
    harness::init();
    let window = broken::ElidedLabel::new().unwrap();
    let label_text = window.get_label_text();
    assert_eq!(label_text.chars().count(), 30);
    let must_fit = [label_text.as_str()];

    assert_eq!(
        check_layout(
            &rendered_at_tv_720(&window),
            &must_fit,
            &[],
            FocusGrowth::NO_SHADOW
        ),
        [violation(
            Check::Elided,
            &["ElidedLabel::label"],
            Some(&label_text)
        )]
    );

    window.set_fixed(true);
    let tree = rendered_at_tv_720(&window);
    assert_layout(
        &tree,
        profile("tv-720").unwrap(),
        "elided",
        &must_fit,
        &[],
        FocusGrowth::NO_SHADOW,
    );
}

#[test]
fn ht2_the_touch_target_check_fails_on_a_small_tap_area_and_passes_it_fixed() {
    harness::init();
    let window = broken::SmallTapArea::new().unwrap();

    assert_eq!(
        check_layout(
            &rendered_at_tv_720(&window),
            &[],
            &[],
            FocusGrowth::NO_SHADOW
        ),
        [violation(
            Check::TouchTarget,
            &["SmallTapArea::tap-area"],
            None
        )]
    );

    window.set_fixed(true);
    let tree = rendered_at_tv_720(&window);
    assert_layout(
        &tree,
        profile("tv-720").unwrap(),
        "touch target",
        &[],
        &[],
        FocusGrowth::NO_SHADOW,
    );
}

/// Asserts that the tap area of a `SmallTapArea` tree is `side` reference pixels wide and tall.
fn assert_tap_area_side(tree: &ElementTree, side: f32, profile: &Profile) {
    let window = tree.nodes.first().expect("the tree has a root");
    let tap_areas: Vec<_> = tree.named("SmallTapArea::tap-area").collect();
    assert_eq!(tap_areas.len(), 1, "{tree:#?}");
    let rect = tap_areas[0].rect;
    let logical_side = side * window.rect.height / REFERENCE_HEIGHT;
    assert!(
        [rect.width, rect.height]
            .iter()
            .all(|length| (length - logical_side).abs() < TOLERANCE),
        "at {}, the tap area is {rect:?}, not {logical_side} logical pixels ({side} reference \
         pixels) both ways",
        profile.name
    );
}

#[test]
fn ut3_the_touch_target_check_fails_at_47_and_passes_at_48_reference_pixels() {
    harness::init();
    for profile_name in ["tv-1080", "deck-lcd"] {
        let profile = profile(profile_name).unwrap();
        let window = broken::SmallTapArea::new().unwrap();

        let tree = rendered_at(&window, profile);
        assert_tap_area_side(&tree, 47.0, profile);
        assert_eq!(
            check_layout(&tree, &[], &[], FocusGrowth::NO_SHADOW),
            [violation(
                Check::TouchTarget,
                &["SmallTapArea::tap-area"],
                None
            )],
            "{profile_name}"
        );

        window.set_fixed(true);
        let tree = rendered_at(&window, profile);
        assert_tap_area_side(&tree, 48.0, profile);
        assert_layout(
            &tree,
            profile,
            "touch target",
            &[],
            &[],
            FocusGrowth::NO_SHADOW,
        );
    }
}

#[test]
fn ut2_the_split_word_check_fails_on_a_word_broken_mid_word_and_passes_it_elided() {
    harness::init();
    let window = broken::SplitWord::new().unwrap();
    let word = window.get_word();
    let label = |tree: &ElementTree| -> Node {
        let labels: Vec<_> = tree.named("SplitWord::label").collect();
        assert_eq!(labels.len(), 1, "{tree:#?}");
        labels[0].clone()
    };

    let tree = rendered_at_tv_720(&window);
    let broken = label(&tree);
    assert_eq!(
        check_layout(&tree, &[], &[], FocusGrowth::NO_SHADOW),
        [violation(
            Check::SplitWord,
            &["SplitWord::label"],
            Some(&word)
        )]
    );

    window.set_fixed(true);
    let tree = rendered_at_tv_720(&window);
    let elided = label(&tree);
    assert_layout(
        &tree,
        profile("tv-720").unwrap(),
        "split word",
        &[],
        &[],
        FocusGrowth::NO_SHADOW,
    );

    let broken_height = broken.natural_size.unwrap().height;
    let line_height = elided.natural_size.unwrap().height;
    assert!(
        broken_height >= 2.0 * line_height,
        "the wrapped word takes {broken_height} px, not two lines of {line_height} px"
    );
    assert!(
        elided.natural_size.unwrap().width > elided.rect.width,
        "the word fits whole, so nothing ends in \"…\": {elided:?}"
    );
}

#[test]
fn fit_rules_the_clipped_check_fails_on_a_cut_focused_item_and_passes_it_fixed() {
    harness::init();
    let window = broken::CutFocus::new().unwrap();
    let focus_growth = FocusGrowth {
        blur: window.get_shadow_blur(),
        y: window.get_shadow_y(),
        shadow_cut_by: None,
    };

    let tree = rendered_at_tv_720(&window);
    let scaled: Vec<_> = tree.nodes.iter().filter(|node| node.scale != 1.0).collect();
    assert_eq!(scaled.len(), 1, "{tree:#?}");
    let focused = scaled[0];
    assert_eq!(
        (focused.name.as_str(), focused.scale),
        ("CutFocus::focused", window.get_focus_scale())
    );
    let clip_box = tree
        .named("CutFocus::clip-box")
        .find(|node| node.clips)
        .expect("the clip box clips");
    assert!(
        contains(clip_box.rect, focused.rect),
        "the focused item, unscaled, does not lie in its clip: {tree:#?}"
    );
    assert_eq!(
        check_layout(&tree, &[], &[], focus_growth),
        [violation(
            Check::Clipped,
            &["CutFocus::focused", "CutFocus::clip-box"],
            None
        )]
    );

    window.set_fixed(true);
    let tree = rendered_at_tv_720(&window);
    assert_layout(
        &tree,
        profile("tv-720").unwrap(),
        "cut focus",
        &[],
        &[],
        focus_growth,
    );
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

/// The browse screen of 12 episodes at `tv-1080`, the series row focused, and its element tree.
fn browse_of_12_episodes_at_tv_1080() -> (AppWindow, ElementTree) {
    let mut app = App::new(Path::new("/media"), None);
    app.finish_scan(episodes(12));
    let window = screens::browse(&mut app, profile("tv-1080").unwrap(), |_| {});
    let tree = ElementTree::read(&window);
    (window, tree)
}

/// The card titles of `tree`, in card order, without the hidden texts that measure them.
fn card_titles(tree: &ElementTree) -> Vec<&Node> {
    tree.nodes
        .iter()
        .filter(|node| !node.name.ends_with("::title-measure"))
        .filter(|node| {
            node.text
                .as_deref()
                .is_some_and(|text| text.starts_with("Episode "))
        })
        .collect()
}

#[test]
fn element_tree_links_each_child_to_its_parent_below_a_window_sized_root() {
    let tv_1080 = profile("tv-1080").unwrap();
    let (_, tree) = browse_of_12_episodes_at_tv_1080();

    let root = tree
        .nodes
        .first()
        .expect("the browse screen's element tree has a root");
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
fn element_tree_reads_each_card_title_with_its_text_place_and_natural_size() {
    let (window, tree) = browse_of_12_episodes_at_tv_1080();

    let columns = usize::try_from(window.get_grid_columns()).unwrap();
    let titles = card_titles(&tree);
    assert_eq!(titles.len(), 12, "{tree:#?}");
    let first = titles[0].rect;
    let pitch_x = titles[1].rect.x - first.x;
    let pitch_y = titles[columns].rect.y - first.y;
    assert!(pitch_x >= first.width, "cards are {pitch_x} px apart");
    assert!(pitch_y >= first.height, "card rows are {pitch_y} px apart");
    for (index, title) in titles.iter().enumerate() {
        let (row, column) = (index / columns, index % columns);
        assert!(
            (title.rect.x - (first.x + pitch_x * column as f32)).abs() < 0.01
                && (title.rect.y - (first.y + pitch_y * row as f32)).abs() < 0.01,
            "the title of card {index} is at {:?}, not in row {row} and column {column}",
            title.rect
        );
        assert_eq!(
            title.text.as_deref(),
            Some(format!("Episode {}", index + 1).as_str()),
            "{title:?}"
        );
        let natural_size = title.natural_size.expect("a card title has a natural size");
        assert!(natural_size.width > 0.0, "{title:?}");
        assert!(natural_size.height > 0.0, "{title:?}");
    }
}

#[test]
fn element_tree_marks_the_first_card_row_visible_and_the_rows_below_it_hidden() {
    let (window, tree) = browse_of_12_episodes_at_tv_1080();

    let columns = usize::try_from(window.get_grid_columns()).unwrap();
    let titles = card_titles(&tree);
    assert_eq!(titles.len(), 12, "{tree:#?}");
    assert!(
        titles[..columns].iter().all(|title| title.visible),
        "the first row's titles are visible: {titles:#?}"
    );
    assert!(
        titles[columns..].iter().all(|title| !title.visible),
        "the titles below the first row are hidden: {titles:#?}"
    );
}

#[test]
fn element_tree_flags_layouts_taps_clips_and_wraps_and_sizes_only_texts() {
    let (_, tree) = browse_of_12_episodes_at_tv_1080();

    assert!(tree.nodes.iter().any(|node| node.layout), "{tree:#?}");
    assert!(tree.nodes.iter().any(|node| node.taps), "{tree:#?}");
    assert!(tree.nodes.iter().any(|node| node.clips), "{tree:#?}");
    assert!(tree.nodes.iter().any(|node| node.wraps), "{tree:#?}");
    assert!(
        tree.nodes
            .iter()
            .filter(|node| node.text.is_none())
            .all(|node| node.natural_size.is_none() && node.longest_word.is_none() && !node.wraps),
        "{tree:#?}"
    );
    assert!(
        tree.nodes
            .iter()
            .filter(|node| node.text.is_some())
            .all(|node| node.longest_word.is_some()),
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
