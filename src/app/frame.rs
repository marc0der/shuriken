//! Where the picture is and the frame the playback overlays sit on
//! (`specs/006-playback-overlays.md`, FR-17 to FR-21), and where the skip hint sits on it
//! (`specs/019-skip-hints.md`, FR-10).

/// The picture's place as mpv's `osd-dimensions` reports it, in mpv's pixels: the size mpv draws
/// into and the margins around the picture inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Margins {
    pub width: i64,
    pub height: i64,
    pub top: i64,
    pub bottom: i64,
    pub left: i64,
    pub right: i64,
}

/// A rectangle in the window's lengths, given by its edges.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    fn width(self) -> f32 {
        self.right - self.left
    }

    fn height(self) -> f32 {
        self.bottom - self.top
    }
}

/// The window and the overlays, measured by the UI, in the window's lengths.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sizes {
    pub window_width: f32,
    pub window_height: f32,
    pub overlay_inset: f32,
    pub picture_inset: f32,
    pub info_gap: f32,
    pub panel_padding_x: f32,
    pub back_width: f32,
    pub back_height: f32,
    pub info_width: f32,
    /// The info panel, with its heading.
    pub info_stack_height: f32,
    pub bottom_panel_height: f32,
    /// The widest of the bottom panel's four hint rows, paused and playing.
    pub hints_width: f32,
}

impl Sizes {
    fn window(&self) -> Rect {
        Rect {
            left: 0.0,
            top: 0.0,
            right: self.window_width,
            bottom: self.window_height,
        }
    }

    fn inside_window(&self) -> Rect {
        Rect {
            left: self.overlay_inset,
            top: self.overlay_inset,
            right: self.window_width - self.overlay_inset,
            bottom: self.window_height - self.overlay_inset,
        }
    }
}

/// The overlay frame of FR-18 to FR-20.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub rect: Rect,
    /// FR-19 placed the top and bottom by the window, as the info stack and the bottom panel do
    /// not fit inside the picture.
    pub window_top_bottom: bool,
    /// FR-20 placed the left and right by the window, as the hints do not fit inside the picture.
    pub window_left_right: bool,
}

/// The picture in the window's lengths. It is the window while mpv has reported no picture or a
/// size of nothing, and never reaches beyond the window.
#[must_use]
pub fn picture(margins: Option<Margins>, sizes: &Sizes) -> Rect {
    let window = sizes.window();
    let Some(margins) = margins.filter(|margins| margins.width > 0 && margins.height > 0) else {
        return window;
    };
    let across = sizes.window_width / pixel_length(margins.width);
    let down = sizes.window_height / pixel_length(margins.height);
    let left = between(pixel_length(margins.left) * across, 0.0, window.right);
    let top = between(pixel_length(margins.top) * down, 0.0, window.bottom);
    Rect {
        left,
        top,
        right: between(
            window.right - pixel_length(margins.right) * across,
            left,
            window.right,
        ),
        bottom: between(
            window.bottom - pixel_length(margins.bottom) * down,
            top,
            window.bottom,
        ),
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "rounds to the nearest f32, so pixels beyond 2^24 lose their low bits"
)]
fn pixel_length(pixels: i64) -> f32 {
    pixels as f32
}

/// `f32::clamp` panics when `low` exceeds `high`; this one gives `high`.
fn between(value: f32, low: f32, high: f32) -> f32 {
    value.max(low).min(high)
}

/// The frame for `picture`, as FR-18 places it and FR-19 and FR-20 move it.
#[must_use]
pub fn frame(picture: Rect, sizes: &Sizes) -> Frame {
    let window = sizes.inside_window();
    let by_picture = Rect {
        left: window.left.max(picture.left + sizes.picture_inset),
        top: window.top.max(picture.top + sizes.picture_inset),
        right: window.right.min(picture.right - sizes.picture_inset),
        bottom: window.bottom.min(picture.bottom - sizes.picture_inset),
    };
    let stacks_height = sizes.info_stack_height + sizes.info_gap + sizes.bottom_panel_height;
    let window_top_bottom = stacks_height > by_picture.height();
    let hints_room = by_picture.width() - 2.0 * sizes.panel_padding_x;
    let window_left_right = sizes.hints_width > hints_room;
    let (top, bottom) = if window_top_bottom {
        (window.top, window.bottom)
    } else {
        (by_picture.top, by_picture.bottom)
    };
    let (left, right) = if window_left_right {
        (window.left, window.right)
    } else {
        (by_picture.left, by_picture.right)
    };
    Frame {
        rect: Rect {
            left,
            top,
            right,
            bottom,
        },
        window_top_bottom,
        window_left_right,
    }
}

/// Where the Back button, the info panel, the bottom panel and the volume pill sit, in the
/// window's lengths: the Back button by its left and top, the info panel by its right and top, the
/// bottom panel by its left, right and bottom, and the volume pill by its centre, with the Back
/// button's top (`specs/012-natural-controls.md`, FR-17).
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Places {
    pub back_x: f32,
    pub back_y: f32,
    pub volume_centre: f32,
    pub info_right: f32,
    pub info_top: f32,
    pub panel_left: f32,
    pub panel_right: f32,
    pub panel_bottom: f32,
    /// The widest the seek pill may be: half the frame's width (`specs/027-chapter-seeks.md`,
    /// FR-13).
    pub pill_widest: f32,
}

/// The overlays on the frame of `picture`, moved clear of the picture's edges as FR-21 requires.
#[must_use]
pub fn places(picture: Rect, sizes: &Sizes) -> Places {
    let Frame {
        rect,
        window_top_bottom,
        window_left_right,
    } = frame(picture, sizes);
    let mut places = Places {
        back_x: rect.left,
        back_y: rect.top,
        volume_centre: (rect.left + rect.right) / 2.0,
        info_right: rect.right,
        info_top: rect.top,
        panel_left: rect.left,
        panel_right: rect.right,
        panel_bottom: rect.bottom,
        pill_widest: rect.width() / 2.0,
    };
    let inset = sizes.picture_inset;
    if window_top_bottom && picture.top > 0.0 {
        let top = picture.top;
        places.back_y = cleared(places.back_y, sizes.back_height, Toward::Lower, top, inset);
        places.info_top = cleared(places.info_top, 0.0, Toward::Lower, top, inset);
    }
    places.panel_bottom = bottom_cleared(
        places.panel_bottom,
        sizes.bottom_panel_height,
        window_top_bottom,
        picture,
        sizes,
    );
    if window_left_right {
        if picture.left > 0.0 {
            let left = picture.left;
            places.back_x = cleared(places.back_x, sizes.back_width, Toward::Lower, left, inset);
            places.panel_left = cleared(places.panel_left, 0.0, Toward::Lower, left, inset);
        }
        if picture.right < sizes.window_width {
            let right = picture.right;
            places.info_right = cleared(
                places.info_right,
                sizes.info_width,
                Toward::Higher,
                right,
                inset,
            );
            places.panel_right = cleared(places.panel_right, 0.0, Toward::Higher, right, inset);
        }
    }
    places
}

/// Where the skip hint sits, by its right and bottom edges, in the window's lengths.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HintPlace {
    pub right: f32,
    pub bottom: f32,
}

/// The skip hint on the frame of `picture` (`specs/019-skip-hints.md`, FR-10): its right edge on
/// the frame's, and its bottom `info_gap` above the bottom panel while that shows
/// (`above_panel`), else on the frame's bottom, moved clear of the picture's bottom edge as the
/// bottom panel is.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[must_use]
pub fn hint_place(picture: Rect, sizes: &Sizes, above_panel: bool) -> HintPlace {
    let places = places(picture, sizes);
    let bottom = if above_panel {
        places.panel_bottom - sizes.bottom_panel_height - sizes.info_gap
    } else {
        let Frame {
            rect,
            window_top_bottom,
            ..
        } = frame(picture, sizes);
        bottom_cleared(
            rect.bottom,
            sizes.back_height,
            window_top_bottom,
            picture,
            sizes,
        )
    };
    HintPlace {
        right: places.panel_right,
        bottom,
    }
}

/// The way an overlay moves to clear a picture edge: towards the window's top or left, or towards
/// its bottom or right.
#[derive(Debug, Clone, Copy)]
enum Toward {
    Lower,
    Higher,
}

impl Toward {
    fn sign(self) -> f32 {
        match self {
            Self::Lower => -1.0,
            Self::Higher => 1.0,
        }
    }
}

/// The bottom edge `outer` of an overlay `depth` tall, moved clear of the picture's bottom edge
/// as FR-21 requires. FR-21 applies only where FR-19 placed the frame by the window and the
/// picture's bottom is not the window's.
fn bottom_cleared(
    outer: f32,
    depth: f32,
    window_top_bottom: bool,
    picture: Rect,
    sizes: &Sizes,
) -> f32 {
    if window_top_bottom && picture.bottom < sizes.window_height {
        cleared(
            outer,
            depth,
            Toward::Higher,
            picture.bottom,
            sizes.picture_inset,
        )
    } else {
        outer
    }
}

/// The overlay's edge `outer`, the one nearest the window's edge on its side, moved `toward` that
/// edge when it or the edge `depth` further in lies less than `inset` from `picture_edge`. The
/// edge that was near then lies `inset` outside `picture_edge`.
fn cleared(outer: f32, depth: f32, toward: Toward, picture_edge: f32, inset: f32) -> f32 {
    let sign = toward.sign();
    let near = |edge: f32| (edge - picture_edge).abs() < inset;
    let beyond = picture_edge + sign * inset;
    let outer = if near(outer) { beyond } else { outer };
    if near(outer - sign * depth) {
        beyond + sign * depth
    } else {
        outer
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const REFERENCE_HEIGHT: f32 = 800.0;
    const EDGE_TOLERANCE: f32 = 0.01;

    #[test]
    fn pixel_length_pins_every_input() {
        assert_eq!(pixel_length(1280), 1280.0);
        assert_eq!(pixel_length(16_777_217), 16_777_216.0);
        assert_eq!(pixel_length(-1), -1.0);
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "rounds toward zero, gives 0 for NaN and saturates at the i64 bounds"
    )]
    fn whole_pixels(length: f32) -> i64 {
        length as i64
    }

    #[test]
    fn whole_pixels_pins_every_input() {
        assert_eq!(whole_pixels(2.9), 2);
        assert_eq!(whole_pixels(-2.9), -2);
        assert_eq!(whole_pixels(f32::NAN), 0);
        assert_eq!(whole_pixels(f32::INFINITY), i64::MAX);
    }

    /// The tokens of `Theme` and the overlays' sizes at the reference, scaled by the window's
    /// height as `Theme.scale` does.
    fn sizes_of(width: f32, height: f32) -> Sizes {
        let scale = height / REFERENCE_HEIGHT;
        Sizes {
            window_width: width,
            window_height: height,
            overlay_inset: 40.0 * scale,
            picture_inset: 20.0 * scale,
            info_gap: 15.0 * scale,
            panel_padding_x: 32.0 * scale,
            back_width: 110.0 * scale,
            back_height: 48.0 * scale,
            info_width: 0.34 * width,
            info_stack_height: 401.0 * scale,
            bottom_panel_height: 204.0 * scale,
            hints_width: 560.0 * scale,
        }
    }

    pub(in crate::app) fn sizes_1280_by_800() -> Sizes {
        sizes_of(1280.0, 800.0)
    }

    fn sizes_1280_by_720() -> Sizes {
        sizes_of(1280.0, 720.0)
    }

    /// What mpv reports for a picture of `aspect` (width over height), centred and as large as
    /// the window allows, in the window's pixels.
    fn centred(sizes: &Sizes, aspect: f32) -> Margins {
        let window_aspect = sizes.window_width / sizes.window_height;
        let (width, height) = if aspect >= window_aspect {
            (sizes.window_width, sizes.window_width / aspect)
        } else {
            (sizes.window_height * aspect, sizes.window_height)
        };
        let across = whole_pixels(((sizes.window_width - width) / 2.0).round());
        let down = whole_pixels(((sizes.window_height - height) / 2.0).round());
        Margins {
            width: whole_pixels(sizes.window_width),
            height: whole_pixels(sizes.window_height),
            top: down,
            bottom: down,
            left: across,
            right: across,
        }
    }

    fn frame_of(sizes: &Sizes, aspect: f32) -> Frame {
        frame(picture(Some(centred(sizes, aspect)), sizes), sizes)
    }

    fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    #[track_caller]
    fn assert_rect(actual: Rect, expected: Rect) {
        let close = |a: f32, b: f32| (a - b).abs() <= EDGE_TOLERANCE;
        assert!(
            close(actual.left, expected.left)
                && close(actual.top, expected.top)
                && close(actual.right, expected.right)
                && close(actual.bottom, expected.bottom),
            "{actual:?} is not {expected:?}"
        );
    }

    #[track_caller]
    fn assert_flags(frame: &Frame, window_top_bottom: bool, window_left_right: bool) {
        assert_eq!(
            (frame.window_top_bottom, frame.window_left_right),
            (window_top_bottom, window_left_right),
            "window_top_bottom and window_left_right of {frame:?}"
        );
    }

    #[test]
    fn an_unreported_picture_is_the_window() {
        let sizes = sizes_1280_by_800();
        assert_rect(picture(None, &sizes), rect(0.0, 0.0, 1280.0, 800.0));
    }

    #[test]
    fn a_report_of_no_size_is_the_window() {
        let sizes = sizes_1280_by_800();
        let nothing = Margins {
            width: 0,
            height: 0,
            top: 0,
            bottom: 0,
            left: 0,
            right: 0,
        };
        let no_height = Margins {
            width: 1280,
            top: 40,
            bottom: 40,
            ..nothing
        };
        let no_width = Margins {
            height: 800,
            left: 40,
            right: 40,
            ..nothing
        };
        for margins in [nothing, no_height, no_width] {
            assert_rect(
                picture(Some(margins), &sizes),
                rect(0.0, 0.0, 1280.0, 800.0),
            );
        }
    }

    #[test]
    fn margins_in_mpvs_pixels_scale_to_the_window() {
        let sizes = sizes_1280_by_800();
        let in_double_pixels = Margins {
            width: 2560,
            height: 1600,
            top: 80,
            bottom: 120,
            left: 200,
            right: 400,
        };
        assert_rect(
            picture(Some(in_double_pixels), &sizes),
            rect(100.0, 40.0, 1080.0, 740.0),
        );
    }

    #[test]
    fn a_picture_beyond_the_window_stops_at_its_edges() {
        let sizes = sizes_1280_by_800();
        let zoomed_in = Margins {
            width: 1280,
            height: 800,
            top: -50,
            bottom: -50,
            left: -100,
            right: -100,
        };
        assert_rect(
            picture(Some(zoomed_in), &sizes),
            rect(0.0, 0.0, 1280.0, 800.0),
        );
    }

    #[test]
    fn margins_that_overlap_leave_a_picture_of_nothing() {
        let sizes = sizes_1280_by_800();
        let overlapping = Margins {
            width: 1280,
            height: 800,
            top: 500,
            bottom: 500,
            left: 900,
            right: 900,
        };
        assert_rect(
            picture(Some(overlapping), &sizes),
            rect(900.0, 500.0, 900.0, 500.0),
        );
    }

    #[test]
    fn a_picture_that_fills_the_window_frames_overlay_inset_inside_it() {
        for sizes in [sizes_1280_by_800(), sizes_1280_by_720()] {
            let filling = centred(&sizes, sizes.window_width / sizes.window_height);
            for margins in [None, Some(filling)] {
                let frame = frame(picture(margins, &sizes), &sizes);
                let inset = sizes.overlay_inset;
                assert_rect(
                    frame.rect,
                    rect(
                        inset,
                        inset,
                        sizes.window_width - inset,
                        sizes.window_height - inset,
                    ),
                );
                assert_flags(&frame, false, false);
            }
        }
    }

    #[test]
    fn a_16_9_picture_on_a_16_10_window_frames_by_the_picture_top_and_bottom() {
        let sizes = sizes_1280_by_800();
        let frame = frame_of(&sizes, 16.0 / 9.0);
        assert_rect(frame.rect, rect(40.0, 60.0, 1240.0, 740.0));
        assert_flags(&frame, false, false);
    }

    #[test]
    fn a_16_9_picture_on_a_16_9_window_frames_overlay_inset_inside_the_window() {
        let sizes = sizes_1280_by_720();
        let frame = frame_of(&sizes, 16.0 / 9.0);
        assert_rect(frame.rect, rect(36.0, 36.0, 1244.0, 684.0));
        assert_flags(&frame, false, false);
    }

    #[test]
    fn a_1_85_film_on_a_16_10_window_still_fits_both_panels_inside_the_picture() {
        let sizes = sizes_1280_by_800();
        let frame = frame_of(&sizes, 1.85);
        assert_rect(frame.rect, rect(40.0, 74.0, 1240.0, 726.0));
        assert_flags(&frame, false, false);
    }

    #[test]
    fn a_1_85_film_on_a_16_9_window_frames_overlay_inset_inside_the_window() {
        let sizes = sizes_1280_by_720();
        let frame = frame_of(&sizes, 1.85);
        assert_rect(frame.rect, rect(36.0, 36.0, 1244.0, 684.0));
        assert_flags(&frame, false, false);
    }

    #[test]
    fn a_2_39_film_frames_the_top_and_bottom_by_the_window() {
        for (sizes, inset) in [(sizes_1280_by_800(), 40.0), (sizes_1280_by_720(), 36.0)] {
            let frame = frame_of(&sizes, 2.39);
            assert_rect(
                frame.rect,
                rect(inset, inset, 1280.0 - inset, sizes.window_height - inset),
            );
            assert_flags(&frame, true, false);
        }
    }

    #[test]
    fn a_4_3_picture_frames_the_left_and_right_by_the_picture() {
        let sizes = sizes_1280_by_800();
        let frame = frame_of(&sizes, 4.0 / 3.0);
        assert_rect(frame.rect, rect(127.0, 40.0, 1153.0, 760.0));
        assert_flags(&frame, false, false);

        let sizes = sizes_1280_by_720();
        let frame = frame_of(&sizes, 4.0 / 3.0);
        assert_rect(frame.rect, rect(178.0, 36.0, 1102.0, 684.0));
        assert_flags(&frame, false, false);
    }

    #[test]
    fn a_portrait_picture_frames_the_left_and_right_by_the_window() {
        for (sizes, inset) in [(sizes_1280_by_800(), 40.0), (sizes_1280_by_720(), 36.0)] {
            let frame = frame_of(&sizes, 9.0 / 16.0);
            assert_rect(
                frame.rect,
                rect(inset, inset, 1280.0 - inset, sizes.window_height - inset),
            );
            assert_flags(&frame, false, true);
        }
    }

    #[test]
    fn the_stacks_fit_when_they_just_fill_the_height_between_the_frame_edges() {
        let sizes = sizes_1280_by_800();
        let stacks_height = sizes.info_stack_height + sizes.info_gap + sizes.bottom_panel_height;
        let bar = (sizes.window_height - 2.0 * sizes.picture_inset - stacks_height) / 2.0;
        let with_bars = |bar: f32| Margins {
            top: whole_pixels(bar),
            bottom: whole_pixels(bar),
            ..centred(&sizes, 16.0 / 9.0)
        };

        let fits = frame(picture(Some(with_bars(bar)), &sizes), &sizes);
        assert_rect(fits.rect, rect(40.0, bar + 20.0, 1240.0, 780.0 - bar));
        assert_flags(&fits, false, false);

        let too_short = frame(picture(Some(with_bars(bar + 1.0)), &sizes), &sizes);
        assert_flags(&too_short, true, false);
    }

    #[test]
    fn the_hints_fit_when_they_just_fill_the_width_between_the_padding() {
        let sizes = sizes_1280_by_800();
        let bar = (sizes.window_width
            - 2.0 * sizes.picture_inset
            - 2.0 * sizes.panel_padding_x
            - sizes.hints_width)
            / 2.0;
        let with_bars = |bar: f32| Margins {
            left: whole_pixels(bar),
            right: whole_pixels(bar),
            ..centred(&sizes, 4.0 / 3.0)
        };

        let fits = frame(picture(Some(with_bars(bar)), &sizes), &sizes);
        assert_rect(fits.rect, rect(bar + 20.0, 40.0, 1260.0 - bar, 760.0));
        assert_flags(&fits, false, false);

        let too_narrow = frame(picture(Some(with_bars(bar + 1.0)), &sizes), &sizes);
        assert_flags(&too_narrow, false, true);
    }

    fn places_of(sizes: &Sizes, aspect: f32) -> Places {
        places(picture(Some(centred(sizes, aspect)), sizes), sizes)
    }

    fn on_frame(frame: Rect) -> Places {
        Places {
            back_x: frame.left,
            back_y: frame.top,
            volume_centre: (frame.left + frame.right) / 2.0,
            info_right: frame.right,
            info_top: frame.top,
            panel_left: frame.left,
            panel_right: frame.right,
            panel_bottom: frame.bottom,
            pill_widest: frame.width() / 2.0,
        }
    }

    #[track_caller]
    fn assert_places(actual: Places, expected: Places) {
        let close = |a: f32, b: f32| (a - b).abs() <= EDGE_TOLERANCE;
        assert!(
            close(actual.back_x, expected.back_x)
                && close(actual.back_y, expected.back_y)
                && close(actual.volume_centre, expected.volume_centre)
                && close(actual.info_right, expected.info_right)
                && close(actual.info_top, expected.info_top)
                && close(actual.panel_left, expected.panel_left)
                && close(actual.panel_right, expected.panel_right)
                && close(actual.panel_bottom, expected.panel_bottom)
                && close(actual.pill_widest, expected.pill_widest),
            "{actual:?} is not {expected:?}"
        );
    }

    #[test]
    fn clearance_is_not_needed_where_the_frame_follows_the_picture() {
        for sizes in [sizes_1280_by_800(), sizes_1280_by_720()] {
            let window_aspect = sizes.window_width / sizes.window_height;
            for aspect in [window_aspect, 16.0 / 9.0, 1.85, 4.0 / 3.0] {
                let frame = frame_of(&sizes, aspect);
                assert_places(places_of(&sizes, aspect), on_frame(frame.rect));
            }
            let unreported = picture(None, &sizes);
            assert_places(
                places(unreported, &sizes),
                on_frame(frame(unreported, &sizes).rect),
            );
        }
    }

    #[test]
    fn clearance_is_not_needed_for_a_portrait_picture_far_from_the_frame() {
        for sizes in [sizes_1280_by_800(), sizes_1280_by_720()] {
            let frame = frame_of(&sizes, 9.0 / 16.0);
            assert_flags(&frame, false, true);
            assert_places(places_of(&sizes, 9.0 / 16.0), on_frame(frame.rect));
        }
    }

    #[test]
    fn clearance_2_to_1_at_1280_by_800_moves_only_back() {
        let sizes = sizes_1280_by_800();
        let frame = frame_of(&sizes, 2.0);
        assert_flags(&frame, true, false);
        assert_places(
            places_of(&sizes, 2.0),
            Places {
                back_y: 12.0,
                ..on_frame(frame.rect)
            },
        );
    }

    #[test]
    fn clearance_2_39_to_1_at_1280_by_720_moves_only_back() {
        let sizes = sizes_1280_by_720();
        let frame = frame_of(&sizes, 2.39);
        assert_flags(&frame, true, false);
        assert_places(
            places_of(&sizes, 2.39),
            Places {
                back_y: 30.8,
                ..on_frame(frame.rect)
            },
        );
    }

    #[test]
    fn clearance_moves_the_bottom_panel_down_from_a_picture_bottom_near_its_edge() {
        let sizes = sizes_1280_by_800();
        let near_the_panel_bottom = Margins {
            width: 1280,
            height: 800,
            top: 150,
            bottom: 50,
            left: 0,
            right: 0,
        };
        let picture = picture(Some(near_the_panel_bottom), &sizes);
        let frame = frame(picture, &sizes);
        assert_flags(&frame, true, false);
        assert_places(
            places(picture, &sizes),
            Places {
                panel_bottom: 770.0,
                ..on_frame(frame.rect)
            },
        );
    }

    #[test]
    fn clearance_moves_the_bottom_panel_down_from_a_picture_bottom_near_its_top() {
        let sizes = sizes_1280_by_800();
        let near_the_panel_top = Margins {
            width: 1280,
            height: 800,
            top: 258,
            bottom: 258,
            left: 0,
            right: 0,
        };
        let picture = picture(Some(near_the_panel_top), &sizes);
        let frame = frame(picture, &sizes);
        assert_flags(&frame, true, false);
        assert_places(
            places(picture, &sizes),
            Places {
                panel_bottom: 766.0,
                ..on_frame(frame.rect)
            },
        );
    }

    #[test]
    fn clearance_moves_the_left_and_right_overlays_out_from_a_picture_edge_near_them() {
        let sizes = Sizes {
            hints_width: 1100.0,
            ..sizes_1280_by_800()
        };
        let near_the_frame_sides = Margins {
            width: 1280,
            height: 800,
            top: 0,
            bottom: 0,
            left: 50,
            right: 50,
        };
        let picture = picture(Some(near_the_frame_sides), &sizes);
        let frame = frame(picture, &sizes);
        assert_flags(&frame, false, true);
        assert_places(
            places(picture, &sizes),
            Places {
                back_x: 30.0,
                info_right: 1250.0,
                panel_left: 30.0,
                panel_right: 1250.0,
                ..on_frame(frame.rect)
            },
        );
    }

    #[test]
    fn clearance_moves_back_left_from_a_picture_left_near_its_right_edge() {
        let sizes = Sizes {
            hints_width: 1100.0,
            ..sizes_1280_by_800()
        };
        let near_back_right = Margins {
            width: 1280,
            height: 800,
            top: 0,
            bottom: 0,
            left: 140,
            right: 140,
        };
        let picture = picture(Some(near_back_right), &sizes);
        let frame = frame(picture, &sizes);
        assert_flags(&frame, false, true);
        assert_places(
            places(picture, &sizes),
            Places {
                back_x: 10.0,
                ..on_frame(frame.rect)
            },
        );
    }

    #[test]
    fn clearance_moves_the_info_panel_right_of_a_portrait_picture() {
        let sizes = sizes_1280_by_720();
        let picture = picture(Some(centred(&sizes, 9.0 / 19.5)), &sizes);
        let frame = frame(picture, &sizes);
        assert_flags(&frame, false, true);
        let info_left_on_frame = frame.rect.right - sizes.info_width;
        assert!(
            (info_left_on_frame - picture.right).abs() < sizes.picture_inset,
            "on the frame, the info panel's left edge lies near the picture's right edge"
        );
        assert_places(
            places(picture, &sizes),
            Places {
                info_right: picture.right + sizes.picture_inset + sizes.info_width,
                ..on_frame(frame.rect)
            },
        );
    }

    #[test]
    fn clearance_leaves_the_overlays_beside_a_picture_edge_that_is_a_window_edge() {
        let sizes = Sizes {
            overlay_inset: 5.0,
            info_stack_height: 600.0,
            hints_width: 1300.0,
            ..sizes_of(1280.0, 600.0)
        };
        let window = picture(None, &sizes);
        let frame = frame(window, &sizes);
        assert_flags(&frame, true, true);
        assert_places(places(window, &sizes), on_frame(frame.rect));
    }

    #[track_caller]
    fn assert_hint_place(actual: HintPlace, right: f32, bottom: f32) {
        let close = |a: f32, b: f32| (a - b).abs() <= EDGE_TOLERANCE;
        assert!(
            close(actual.right, right) && close(actual.bottom, bottom),
            "{actual:?} is not right {right} and bottom {bottom}"
        );
    }

    #[test]
    fn hint_place_of_a_picture_that_fills_the_window_is_the_frames_bottom_right_corner() {
        let sizes = sizes_1280_by_800();
        assert_hint_place(
            hint_place(picture(None, &sizes), &sizes, false),
            1240.0,
            760.0,
        );
    }

    #[test]
    fn hint_place_of_a_16_9_picture_is_the_frames_bottom_right_corner() {
        let sizes = sizes_1280_by_800();
        let picture = picture(Some(centred(&sizes, 16.0 / 9.0)), &sizes);
        assert_hint_place(hint_place(picture, &sizes, false), 1240.0, 740.0);
    }

    #[test]
    fn hint_place_of_a_2_to_1_picture_moves_down_from_a_picture_bottom_near_its_top() {
        let sizes = sizes_1280_by_800();
        let picture = picture(Some(centred(&sizes, 2.0)), &sizes);
        assert_flags(&frame(picture, &sizes), true, false);
        assert_hint_place(hint_place(picture, &sizes, false), 1240.0, 788.0);
    }

    #[test]
    fn hint_place_moves_down_from_a_picture_bottom_near_its_own_bottom() {
        let sizes = sizes_1280_by_800();
        let near_the_hint_bottom = Margins {
            width: 1280,
            height: 800,
            top: 150,
            bottom: 50,
            left: 0,
            right: 0,
        };
        let picture = picture(Some(near_the_hint_bottom), &sizes);
        assert_flags(&frame(picture, &sizes), true, false);
        assert_hint_place(hint_place(picture, &sizes, false), 1240.0, 770.0);
    }

    #[test]
    fn hint_place_keeps_the_frames_bottom_beside_a_picture_bottom_that_is_the_window_bottom() {
        let sizes = Sizes {
            overlay_inset: 5.0,
            info_stack_height: 600.0,
            hints_width: 1300.0,
            ..sizes_of(1280.0, 600.0)
        };
        let window = picture(None, &sizes);
        assert_flags(&frame(window, &sizes), true, true);
        assert_hint_place(hint_place(window, &sizes, false), 1275.0, 595.0);
    }

    #[test]
    fn hint_place_above_the_panel_lies_info_gap_over_the_panels_top() {
        let sizes = sizes_1280_by_800();
        for (aspect, bottom) in [(None, 541.0), (Some(2.0), 541.0), (Some(16.0 / 9.0), 521.0)] {
            let picture = picture(aspect.map(|aspect| centred(&sizes, aspect)), &sizes);
            assert_hint_place(hint_place(picture, &sizes, true), 1240.0, bottom);
        }
    }

    #[test]
    fn hint_place_above_the_panel_follows_a_panel_moved_clear_of_the_picture() {
        let sizes = sizes_1280_by_800();
        let near_the_panel_bottom = Margins {
            width: 1280,
            height: 800,
            top: 150,
            bottom: 50,
            left: 0,
            right: 0,
        };
        let picture = picture(Some(near_the_panel_bottom), &sizes);
        assert_hint_place(hint_place(picture, &sizes, true), 1240.0, 551.0);
    }

    #[test]
    fn hint_place_above_the_panel_stays_info_gap_over_it_near_the_pictures_bottom() {
        let sizes = sizes_1280_by_800();
        let across_the_hint = Margins {
            width: 1280,
            height: 800,
            top: 270,
            bottom: 270,
            left: 0,
            right: 0,
        };
        let picture = picture(Some(across_the_hint), &sizes);
        assert_hint_place(hint_place(picture, &sizes, true), 1240.0, 541.0);
    }

    #[test]
    fn hint_place_right_follows_the_panels_right_clearance() {
        let sizes = Sizes {
            hints_width: 1100.0,
            ..sizes_1280_by_800()
        };
        let near_the_frame_sides = Margins {
            width: 1280,
            height: 800,
            top: 0,
            bottom: 0,
            left: 50,
            right: 50,
        };
        let picture = picture(Some(near_the_frame_sides), &sizes);
        assert_eq!(places(picture, &sizes).panel_right, 1250.0);
        for above_panel in [false, true] {
            assert_eq!(hint_place(picture, &sizes, above_panel).right, 1250.0);
        }
    }

    #[test]
    fn hint_place_right_is_the_frames_right_beside_a_picture_inside_it() {
        let sizes = sizes_1280_by_800();
        let picture = picture(Some(centred(&sizes, 4.0 / 3.0)), &sizes);
        for above_panel in [false, true] {
            assert_eq!(hint_place(picture, &sizes, above_panel).right, 1153.0);
        }
    }

    #[track_caller]
    fn assert_volume_centre(picture: Rect, sizes: &Sizes, expected: f32) {
        let centre = places(picture, sizes).volume_centre;
        assert!(
            (centre - expected).abs() <= EDGE_TOLERANCE,
            "volume_centre {centre} is not {expected}"
        );
    }

    #[test]
    fn volume_centre_of_a_filling_picture_is_the_middle_of_the_window() {
        for sizes in [sizes_1280_by_800(), sizes_of(1920.0, 1080.0)] {
            let filling = centred(&sizes, sizes.window_width / sizes.window_height);
            let picture = picture(Some(filling), &sizes);
            assert_volume_centre(picture, &sizes, sizes.window_width / 2.0);
        }
    }

    #[test]
    fn volume_centre_of_a_4_3_picture_is_the_middle_of_the_frame_it_sets() {
        let sizes = sizes_1280_by_800();
        let off_centre = Margins {
            width: 1280,
            height: 800,
            top: 0,
            bottom: 0,
            left: 100,
            right: 113,
        };
        let picture = picture(Some(off_centre), &sizes);
        let frame = frame(picture, &sizes);
        assert_flags(&frame, false, false);
        assert_rect(frame.rect, rect(120.0, 40.0, 1147.0, 760.0));
        assert_volume_centre(picture, &sizes, 633.5);
    }

    #[test]
    fn volume_centre_of_a_2_39_picture_is_the_middle_of_the_window_frame() {
        for sizes in [sizes_1280_by_800(), sizes_1280_by_720()] {
            let picture = picture(Some(centred(&sizes, 2.39)), &sizes);
            assert_flags(&frame(picture, &sizes), true, false);
            assert_volume_centre(picture, &sizes, 640.0);
        }
    }

    #[test]
    fn volume_centre_stays_on_the_frame_when_clearance_moves_the_side_overlays() {
        let sizes = Sizes {
            hints_width: 1100.0,
            ..sizes_1280_by_800()
        };
        let off_centre = Margins {
            width: 1280,
            height: 800,
            top: 0,
            bottom: 0,
            left: 50,
            right: 150,
        };
        let picture = picture(Some(off_centre), &sizes);
        assert_flags(&frame(picture, &sizes), false, true);
        assert_volume_centre(picture, &sizes, 640.0);
    }

    #[track_caller]
    fn assert_pill_widest(picture: Rect, sizes: &Sizes, expected: f32) {
        let widest = places(picture, sizes).pill_widest;
        assert!(
            (widest - expected).abs() <= EDGE_TOLERANCE,
            "pill_widest {widest} is not {expected}"
        );
    }

    #[test]
    fn pill_widest_of_a_filling_picture_is_half_the_window_frame() {
        for sizes in [sizes_1280_by_800(), sizes_of(1920.0, 1080.0)] {
            let filling = centred(&sizes, sizes.window_width / sizes.window_height);
            let picture = picture(Some(filling), &sizes);
            let half_frame = (sizes.window_width - 2.0 * sizes.overlay_inset) / 2.0;
            assert_pill_widest(picture, &sizes, half_frame);
        }
    }

    #[test]
    fn pill_widest_of_a_4_3_picture_is_half_the_frame_it_sets() {
        let sizes = sizes_1280_by_800();
        let picture = picture(Some(centred(&sizes, 4.0 / 3.0)), &sizes);
        assert_rect(
            frame(picture, &sizes).rect,
            rect(127.0, 40.0, 1153.0, 760.0),
        );
        assert_pill_widest(picture, &sizes, 513.0);
    }

    #[test]
    fn pill_widest_of_a_2_39_picture_is_half_the_window_frame() {
        for (sizes, widest) in [(sizes_1280_by_800(), 600.0), (sizes_1280_by_720(), 604.0)] {
            let picture = picture(Some(centred(&sizes, 2.39)), &sizes);
            assert_flags(&frame(picture, &sizes), true, false);
            assert_pill_widest(picture, &sizes, widest);
        }
    }
}
