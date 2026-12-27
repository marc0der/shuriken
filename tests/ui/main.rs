//! Layer A of the UI test harness: Slint windows drawn off screen at the display profiles
//! (`specs/003-ui-test-harness.md`).

mod broken;
mod browse;
mod harness;
mod home;
mod layout;
mod playback;
mod progress;
mod reference;
mod rows;
mod screens;
mod seek;
mod skip;
mod steady;
mod tree;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Barrier;
use std::thread;

use layout::{
    Check, FocusGrowth, REFERENCE_HEIGHT, TOLERANCE, Violation, assert_layout, check_layout,
    contains,
};
use shuriken::app::browse::Layout;
use shuriken::app::{Action, App};
use shuriken::library::Video;
use shuriken::platform::{SizeLimits, size_limits};
use shuriken::ui::{self, AppWindow};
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

/// The white square drawn at `tv-720` in a window one pixel wider than the profile's.
fn square_in_a_window_one_pixel_wider() -> reference::Image {
    harness::init();
    let tv_720 = profile("tv-720").unwrap();
    let square = WhiteSquare::new().unwrap();
    harness::show_at(&square, tv_720);
    square
        .window()
        .set_size(slint::PhysicalSize::new(tv_720.width + 1, tv_720.height));
    harness::snapshot(&square)
}

/// Compares `image` with the pixel hash of the `square` state at `tv-720`, after recording the
/// hash of `recorded` there when given. The hash file and the output go to `folder`.
fn compare_square_hash(
    image: &reference::Image,
    recorded: Option<&reference::Image>,
    folder: &Path,
) -> Result<(), reference::HashFailure> {
    let tv_720 = profile("tv-720").unwrap();
    let hashes = xtask::hash_file::path(folder, tv_720.name);
    if let Some(recorded) = recorded {
        reference::compare_hash(recorded, tv_720, "square", &hashes, folder, true)?;
    }
    reference::compare_hash(image, tv_720, "square", &hashes, folder, false)
}

#[test]
fn ht5_a_pixel_off_by_1_fails_and_writes_its_actual_image() {
    let (image, changed) = square_and_changed_copy(1);
    let folder = tempfile::tempdir().unwrap();

    let failure = compare_square_hash(&changed, Some(&image), folder.path()).unwrap_err();

    let message = failure.to_string();
    let reference::HashFailure::Mismatch {
        recorded,
        actual_hash,
        actual,
        ..
    } = &failure
    else {
        panic!("not a mismatch: {message}");
    };
    let recorded_hash = reference::hash_of(&image);
    assert_eq!(
        recorded.as_deref(),
        Some(recorded_hash.as_str()),
        "{message}"
    );
    assert_eq!(*actual_hash, reference::hash_of(&changed), "{message}");
    assert_ne!(*actual_hash, recorded_hash, "{message}");
    assert_eq!(actual, &folder.path().join("tv-720/square.actual.png"));
    let written = xtask::pixel_hash::read_png(actual).unwrap();
    assert_eq!(
        (written.width, written.height),
        (changed.width(), changed.height())
    );
    assert_eq!(written.rgba, changed.as_bytes());
    assert!(message.contains("the square screen at tv-720"), "{message}");
    for named in [
        &recorded_hash,
        actual_hash,
        &actual.display().to_string(),
        "cargo xtask ui-diff",
    ] {
        assert!(message.contains(named), "{message}");
    }
}

#[test]
fn ht5_an_unchanged_window_passes() {
    let (image, _) = square_and_changed_copy(0);
    let folder = tempfile::tempdir().unwrap();
    let (second_draw, _) = square_and_changed_copy(0);

    compare_square_hash(&second_draw, Some(&image), folder.path()).unwrap();

    assert!(!folder.path().join("tv-720").exists());
}

#[test]
fn ht5_a_window_one_pixel_wider_fails() {
    let (image, _) = square_and_changed_copy(0);
    let wider = square_in_a_window_one_pixel_wider();
    assert_eq!(
        (wider.width(), wider.height()),
        (image.width() + 1, image.height())
    );
    let row = image.width() as usize;
    for (narrow, wide) in image
        .as_slice()
        .chunks(row)
        .zip(wider.as_slice().chunks(row + 1))
    {
        assert_eq!(narrow, &wide[..row], "the wider window draws other pixels");
    }
    let folder = tempfile::tempdir().unwrap();

    let failure = compare_square_hash(&wider, Some(&image), folder.path()).unwrap_err();

    let reference::HashFailure::Mismatch { actual, .. } = &failure else {
        panic!("not a mismatch: {failure}");
    };
    assert_eq!(
        xtask::pixel_hash::read_png(actual).unwrap().width,
        image.width() + 1
    );
}

#[test]
fn ht6_a_render_keeps_its_hash_through_a_png_and_a_second_draw() {
    let (image, _) = square_and_changed_copy(0);
    let folder = tempfile::tempdir().unwrap();
    let png = folder.path().join("square.png");
    xtask::pixel_hash::write_png(image.width(), image.height(), image.as_bytes(), &png).unwrap();
    let (second_draw, _) = square_and_changed_copy(0);

    let through_a_png = xtask::pixel_hash::read_png(&png).unwrap().hash();

    assert_eq!(through_a_png, reference::hash_of(&image));
    assert_eq!(reference::hash_of(&second_draw), reference::hash_of(&image));
}

#[test]
fn a_requested_render_replaces_the_comparison() {
    let renders = tempfile::tempdir().unwrap();

    let output = std::process::Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--ignored", "--exact", SQUARE_FOR_ITS_PARENT_TEST])
        .env(xtask::ui_diff::RENDERS_VARIABLE, renders.path())
        .env_remove("SHURIKEN_UPDATE_SNAPSHOTS")
        .output()
        .expect("the test executable runs");

    assert!(output.status.success(), "{output:?}");
    let render = renders.path().join("tv-720/no-recorded-line.png");
    assert!(render.is_file(), "{output:?}");
    let (square, _) = square_and_changed_copy(0);
    assert_eq!(
        xtask::pixel_hash::read_png(&render).unwrap().hash(),
        reference::hash_of(&square)
    );
}

const SQUARE_FOR_ITS_PARENT_TEST: &str = "a_square_for_its_parent_test";

/// Checks the white square at `tv-720` as a state that no hash file holds, so it fails unless
/// `SHURIKEN_UI_RENDERS` replaces the comparison. Only the test before it runs it.
#[test]
#[ignore = "run by a_requested_render_replaces_the_comparison, in a process of its own"]
fn a_square_for_its_parent_test() {
    let (square, _) = square_and_changed_copy(0);

    reference::assert_matches_reference(&square, profile("tv-720").unwrap(), "no-recorded-line");
}

const RECORDED_HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// A 2x1 image whose pixels no other `shade` shares.
fn image_of_shade(shade: u8) -> reference::Image {
    let mut image = reference::Image::new(2, 1);
    image
        .make_mut_slice()
        .fill(Rgba8Pixel::new(shade, 0, 0, 255));
    image
}

fn eight_states() -> Vec<(String, reference::Image)> {
    (0..8)
        .map(|shade| (format!("state-{shade}"), image_of_shade(shade)))
        .collect()
}

/// Writes `text` as the hash file of `tv-720` under `root`, and gives its path.
fn write_hash_file(root: &Path, text: &str) -> PathBuf {
    let hashes = xtask::hash_file::path(root, "tv-720");
    fs::create_dir_all(hashes.parent().unwrap()).unwrap();
    fs::write(&hashes, text).unwrap();
    hashes
}

fn update_state(root: &Path, state: &str, image: &reference::Image) {
    let tv_720 = profile("tv-720").unwrap();
    let hashes = xtask::hash_file::path(root, tv_720.name);
    reference::compare_hash(image, tv_720, state, &hashes, root, true).unwrap();
}

fn hash_file_text(root: &Path) -> String {
    fs::read_to_string(xtask::hash_file::path(root, "tv-720")).unwrap()
}

fn updated_one_at_a_time(root: &Path, states: &[(String, reference::Image)]) -> String {
    for (state, image) in states {
        update_state(root, state, image);
    }
    hash_file_text(root)
}

fn updated_at_the_same_moment(root: &Path, states: &[(String, reference::Image)]) -> String {
    let start = Barrier::new(states.len());
    thread::scope(|scope| {
        for (state, image) in states {
            scope.spawn(|| {
                start.wait();
                update_state(root, state, image);
            });
        }
    });
    hash_file_text(root)
}

#[test]
fn ht7_threads_updating_give_the_file_of_one_thread() {
    let states = eight_states();
    for round in 0..40 {
        let folder = tempfile::tempdir().unwrap();
        let one_thread = updated_one_at_a_time(&folder.path().join("one"), &states);

        let eight_threads = updated_at_the_same_moment(&folder.path().join("eight"), &states);

        assert_eq!(eight_threads, one_thread, "round {round}");
        assert_eq!(eight_threads.lines().count(), 8, "round {round}");
    }
}

#[test]
fn ht7_updating_one_state_leaves_the_other_lines_unchanged() {
    let folder = tempfile::tempdir().unwrap();
    let (before, after) = (image_of_shade(1), image_of_shade(2));
    let (before_hash, after_hash) = (reference::hash_of(&before), reference::hash_of(&after));
    assert_ne!(before_hash, after_hash);
    let hashes = write_hash_file(
        folder.path(),
        &format!("library {RECORDED_HASH}\nseasons {before_hash}\nsettings {RECORDED_HASH}\n"),
    );

    update_state(folder.path(), "seasons", &after);

    assert_eq!(
        fs::read_to_string(hashes).unwrap(),
        format!("library {RECORDED_HASH}\nseasons {after_hash}\nsettings {RECORDED_HASH}\n")
    );
}

/// Asserts that comparing with, and updating, the hash file holding `text` fails naming the file
/// and `line`, and leaves the file as it was.
fn assert_hash_file_fails_at_line(text: &str, line: usize) {
    let folder = tempfile::tempdir().unwrap();
    let hashes = write_hash_file(folder.path(), text);
    let tv_720 = profile("tv-720").unwrap();
    let image = image_of_shade(1);
    for update in [false, true] {
        let failure =
            reference::compare_hash(&image, tv_720, "library", &hashes, folder.path(), update)
                .unwrap_err();

        let message = failure.to_string();
        assert!(
            matches!(
                failure,
                reference::HashFailure::File(xtask::hash_file::HashFileError::Line { .. })
            ),
            "update {update}: {message}"
        );
        assert!(
            message.contains(&format!("{}, line {line}:", hashes.display())),
            "update {update}: {message}"
        );
        assert_eq!(
            fs::read_to_string(&hashes).unwrap(),
            text,
            "update {update}"
        );
    }
}

#[test]
fn ht8_a_line_out_of_order_fails_naming_the_file_and_line() {
    assert_hash_file_fails_at_line(
        &format!("library {RECORDED_HASH}\nseasons {RECORDED_HASH}\nepisodes {RECORDED_HASH}\n"),
        3,
    );
}

#[test]
fn ht8_a_hash_of_the_wrong_length_fails_naming_the_file_and_line() {
    assert_hash_file_fails_at_line(
        &format!(
            "library {RECORDED_HASH}\nseasons {}\n",
            &RECORDED_HASH[..63]
        ),
        2,
    );
}

#[test]
fn ht8_a_line_with_other_content_fails_naming_the_file_and_line() {
    assert_hash_file_fails_at_line(
        &format!("library {RECORDED_HASH}\nseasons {RECORDED_HASH} and more\n"),
        2,
    );
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "debt: a named helper that turns a count or index into f32 and says how it rounds"
)]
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

/// The series page of 12 episodes at `tv-1080`, its grid focused, and its element tree.
fn page_of_12_episodes_at_tv_1080() -> (AppWindow, ElementTree) {
    let mut app = App::new(Path::new("/media"), None);
    app.finish_scan(episodes(12));
    let window = screens::browse(&mut app, profile("tv-1080").unwrap(), |app| {
        screens::press(app, &[Action::Confirm]);
    });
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
#[expect(
    clippy::cast_precision_loss,
    reason = "debt: a named helper that turns a profile's u32 pixels into f32 and says how it rounds"
)]
fn element_tree_links_each_child_to_its_parent_below_a_window_sized_root() {
    let tv_1080 = profile("tv-1080").unwrap();
    let (_, tree) = page_of_12_episodes_at_tv_1080();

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
#[expect(
    clippy::cast_precision_loss,
    reason = "debt: a named helper that turns a count or index into f32 and says how it rounds"
)]
fn element_tree_reads_each_card_title_with_its_text_place_and_natural_size() {
    let (window, tree) = page_of_12_episodes_at_tv_1080();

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
fn element_tree_marks_the_card_rows_that_fit_visible_and_the_rows_below_them_hidden() {
    let mut app = App::new(Path::new("/media"), None);
    let (window, models) =
        screens::browse_with_models(&mut app, profile("tv-1080").unwrap(), |app| {
            app.finish_scan(episodes(20));
            screens::press(app, &[Action::Confirm]);
        });
    let columns = usize::try_from(window.get_grid_columns()).unwrap();
    let rows = usize::try_from(window.get_grid_rows()).unwrap();
    // The core hands the window two more card rows than fit, as it does until it takes the
    // layout the window measures.
    app.set_layout(Layout {
        tiles: 1,
        columns,
        rows: rows + 2,
    });
    ui::sync(&window, &app, &models);
    harness::finish_animations();
    let tree = ElementTree::read(&window);

    let fitting = columns * rows;
    let titles = card_titles(&tree);
    assert_eq!(titles.len(), fitting + 2 * columns, "{tree:#?}");
    assert!(
        titles[..fitting].iter().all(|title| title.visible),
        "the titles of the rows that fit are visible: {titles:#?}"
    );
    assert!(
        titles[fitting..].iter().all(|title| !title.visible),
        "the titles below the rows that fit are hidden: {titles:#?}"
    );
}

#[test]
fn element_tree_flags_layouts_taps_clips_and_wraps_and_sizes_only_texts() {
    let (_, tree) = page_of_12_episodes_at_tv_1080();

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

#[test]
fn ut33_size_limits_reads_a_limiting_measure() {
    harness::init();
    let limiting = broken::LimitingMeasure::new().unwrap();
    let placed = broken::PlacedMeasure::new().unwrap();
    let tv_720 = profile("tv-720").unwrap();
    harness::show_at(&limiting, tv_720);
    harness::show_at(&placed, tv_720);

    let limits = size_limits(limiting.window());

    assert_eq!(limits.min.map(|size| size.height), Some(6.0), "{limits:?}");
    assert_eq!(limits.max.map(|size| size.height), Some(6.0), "{limits:?}");
    assert_eq!(limits.min.map(|size| size.width), Some(16.0), "{limits:?}");
    assert_eq!(limits.max.map(|size| size.width), Some(16.0), "{limits:?}");
    assert_eq!(size_limits(placed.window()), SizeLimits::default());
}

#[test]
fn ut33_a_limiting_window_fails_naming_its_limits() {
    harness::init();
    let limiting = broken::LimitingMeasure::new().unwrap();
    let placed = broken::PlacedMeasure::new().unwrap();
    let tv_720 = profile("tv-720").unwrap();
    harness::show_at(&limiting, tv_720);
    harness::show_at(&placed, tv_720);

    let failure = harness::size_limit_failure(&limiting, tv_720, "paused")
        .expect("a window that limits its height fails the check");

    assert!(failure.contains("tv-720"), "{failure}");
    assert!(failure.contains("paused"), "{failure}");
    assert!(failure.contains("height: 6.0"), "{failure}");
    assert!(failure.contains("min Some("), "{failure}");
    assert!(failure.contains("max Some("), "{failure}");
    assert_eq!(harness::size_limit_failure(&placed, tv_720, "paused"), None);
}
