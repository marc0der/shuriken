//! Layer A of the UI test harness: Slint windows drawn off screen at the display profiles
//! (`specs/003-ui-test-harness.md`).

mod harness;

use slint::{Rgba8Pixel, SharedPixelBuffer};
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
