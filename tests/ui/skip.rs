//! The skip hint of `specs/019-skip-hints.md`, drawn through the testable core over the video
//! stand-in.

use std::time::Duration;

use shuriken::app::osd;
use shuriken::app::{Action, App, Command};
use shuriken::segments::Chapter;
use shuriken::ui::{self, AppWindow, BrowseModels, Theme};
use slint::{ComponentHandle, LogicalPosition};
use xtask::profiles::{PROFILES, Profile, profile};

use crate::harness;
use crate::layout::{
    Check, FocusGrowth, REFERENCE_HEIGHT, TOLERANCE, assert_layout, check_layout, intersect, near,
    same_rect,
};
use crate::playback::{
    self, EPISODE_SECONDS, FRIEREN, HintRow, OsdState, POSITION_SECONDS, Taps, bottom,
    brightest_pixel, centre, darkest_pixel, draw_driven, drawn_span, is_colour, japanese_tracks,
    must_fit_of, only_visible, picture_aspect, picture_margins, right, same_point, taps_at,
    visible_named,
};
use crate::reference::{Image, assert_matches_reference};
use crate::screens::{self, TestLibrary, press, select_series};
use crate::tree::{ElementTree, Node, Rect};

/// Where the preview starts, so that `IN_PREVIEW` is 0.75 of its count: the count ends 3 s before
/// the episode does, at 1437 s.
const PREVIEW_START: f64 = 1437.0 - 97.0 / 0.75;

/// The chapters of the first episode, which hold a recap, an intro, an inner credits segment and
/// a preview that is the end: a name and a start in seconds each.
const CHAPTERS: [(&str, f64); 7] = [
    ("Recap", 0.0),
    ("Prologue", 40.0),
    ("Opening", 60.0),
    ("Part A", 83.0),
    ("Ending", 1200.0),
    ("Part C", 1290.0),
    ("Preview", PREVIEW_START),
];

/// A position inside the recap, the opening, the ending and the preview.
const IN_RECAP: f64 = 10.0;
const IN_OPENING: f64 = 70.0;
const IN_ENDING: f64 = 1210.0;
const IN_PREVIEW: f64 = 1340.0;

/// A state of the skip hint that Layer A draws (`specs/019-skip-hints.md`, States).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HintState {
    SkipIntro,
    SkipIntroOsd,
    NextEpisode,
    NextEpisodeLetterbox,
    NextEpisodeInfo,
    SkipCreditsScope,
}

impl HintState {
    /// Every state, in the order of the spec's table.
    pub(crate) const ALL: [Self; 6] = [
        Self::SkipIntro,
        Self::SkipIntroOsd,
        Self::NextEpisode,
        Self::NextEpisodeLetterbox,
        Self::NextEpisodeInfo,
        Self::SkipCreditsScope,
    ];

    /// The state's name in the spec's table, such as `skip-intro-osd`.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::SkipIntro => "skip-intro",
            Self::SkipIntroOsd => "skip-intro-osd",
            Self::NextEpisode => "next-episode",
            Self::NextEpisodeLetterbox => "next-episode-letterbox",
            Self::NextEpisodeInfo => "next-episode-info",
            Self::SkipCreditsScope => "skip-credits-scope",
        }
    }

    /// The picture's width over its height; `None` where the picture fills the window.
    fn aspect(self) -> Option<f64> {
        match self {
            Self::NextEpisodeLetterbox => Some(16.0 / 9.0),
            Self::SkipCreditsScope => Some(2.39),
            _ => None,
        }
    }

    /// The position the state plays at, in the segment whose hint it shows.
    fn position(self) -> f64 {
        match self {
            Self::SkipIntro | Self::SkipIntroOsd => IN_OPENING,
            Self::SkipCreditsScope => 1265.25,
            Self::NextEpisode => PREVIEW_START,
            Self::NextEpisodeLetterbox => 1436.99,
            Self::NextEpisodeInfo => IN_PREVIEW,
        }
    }

    /// The time left the spec's table gives the state (`specs/022-skip-countdown.md`, States). The
    /// letterbox state's 0 is only approached: it plays just before the count's end.
    fn time_left(self) -> f64 {
        match self {
            Self::NextEpisode => 1.0,
            Self::NextEpisodeInfo => 0.75,
            Self::SkipIntro | Self::SkipIntroOsd => 0.5,
            Self::SkipCreditsScope => 0.25,
            Self::NextEpisodeLetterbox => 0.0,
        }
    }

    /// Brings `app`, made for `library` and not yet scanned, into this state at `profile`.
    fn drive(self, app: &mut App, library: &TestLibrary, profile: &Profile) {
        let before_start: &[Action] = match self {
            Self::SkipIntroOsd => &[Action::Confirm],
            Self::NextEpisodeInfo => &[Action::Confirm, Action::ToggleInfo],
            _ => &[],
        };
        play_at(app, library, self.position(), before_start);
        if let Some(aspect) = self.aspect() {
            app.set_picture(Some(picture_margins(profile, aspect)));
        }
    }
}

/// Brings `app`, made for `library` and not yet scanned, to the first episode of Frieren playing
/// at `position`, with the chapters of `CHAPTERS`.
///
/// It presses `before_start` before playback starts, while no hint shows, so an A there opens
/// the playing OSD and presses no hint.
fn play_at(app: &mut App, library: &TestLibrary, position: f64, before_start: &[Action]) {
    app.finish_scan(library.videos.clone());
    select_series(app, FRIEREN);
    press(app, &[Action::Confirm, Action::Confirm]);
    app.set_duration(Some(EPISODE_SECONDS));
    app.set_position(Some(POSITION_SECONDS));
    app.set_tracks(japanese_tracks());
    app.set_chapters(chapters());
    press(app, before_start);
    let _ = app.playback_started();
    app.set_position(Some(position));
    let _ = app.tick(Duration::ZERO);
}

fn chapters() -> Vec<Chapter> {
    CHAPTERS
        .map(|(title, start)| Chapter {
            title: title.to_owned(),
            start,
        })
        .to_vec()
}

/// `state` drawn from `library` at `profile`, and the `App` that drove it.
pub(crate) fn draw(state: HintState, library: &TestLibrary, profile: &Profile) -> (AppWindow, App) {
    draw_driven(library, profile, |app| state.drive(app, library, profile))
}

/// What the overlays show of a state besides the picture, as its `App` reports it.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    label: Option<&'static str>,
    osd_visible: bool,
    info_visible: bool,
    a_hint: Option<&'static str>,
}

fn shown(app: &App) -> Shown {
    Shown {
        label: app.skip_hint(),
        osd_visible: app.osd_visible(),
        info_visible: app.info_visible(),
        a_hint: app.osd_hints().first().map(|hint| hint.label),
    }
}

#[test]
fn hint_states_match_the_spec_table() {
    let deck_lcd = profile("deck-lcd").unwrap();
    let library = screens::test_library();
    let window = f64::from(deck_lcd.width) / f64::from(deck_lcd.height);
    let spec_table = [
        (
            "skip-intro",
            Shown {
                label: Some(osd::SKIP_INTRO),
                osd_visible: false,
                info_visible: false,
                a_hint: None,
            },
            window,
        ),
        (
            "skip-intro-osd",
            Shown {
                label: Some(osd::SKIP_INTRO),
                osd_visible: true,
                info_visible: false,
                a_hint: Some(osd::SKIP_INTRO),
            },
            window,
        ),
        (
            "next-episode",
            Shown {
                label: Some(osd::NEXT_EPISODE),
                osd_visible: false,
                info_visible: false,
                a_hint: None,
            },
            window,
        ),
        (
            "next-episode-letterbox",
            Shown {
                label: Some(osd::NEXT_EPISODE),
                osd_visible: false,
                info_visible: false,
                a_hint: None,
            },
            16.0 / 9.0,
        ),
        (
            "next-episode-info",
            Shown {
                label: Some(osd::NEXT_EPISODE),
                osd_visible: true,
                info_visible: true,
                a_hint: Some(osd::NEXT_EPISODE),
            },
            window,
        ),
        (
            "skip-credits-scope",
            Shown {
                label: Some(osd::SKIP_CREDITS),
                osd_visible: false,
                info_visible: false,
                a_hint: None,
            },
            2.39,
        ),
    ];
    assert_eq!(
        HintState::ALL.map(HintState::name),
        spec_table.each_ref().map(|(name, ..)| *name)
    );

    for (state, (name, expected, aspect)) in HintState::ALL.into_iter().zip(spec_table) {
        let (_, app) = draw(state, &library, deck_lcd);
        assert_eq!(shown(&app), expected, "the {name} state at deck-lcd");
        let drawn = picture_aspect(&app);
        assert!(
            (drawn - aspect).abs() < 0.01,
            "the {name} state at deck-lcd draws a {drawn} picture, not {aspect}: {:?}",
            app.picture()
        );
    }
}

#[test]
fn hint_states_show_their_time_left() {
    const WITHIN: f64 = 0.000_001;
    let deck_lcd = profile("deck-lcd").unwrap();
    let library = screens::test_library();
    for state in HintState::ALL {
        let (_, app) = draw(state, &library, deck_lcd);
        let shown = f64::from(app.hint_time_left().unwrap_or_else(|| {
            panic!("the {} state shows no time left", state.name());
        }));
        if state == HintState::NextEpisodeLetterbox {
            assert!(
                shown > 0.0 && shown < 0.001,
                "the {} state shows a time left of {shown}, not just above 0",
                state.name()
            );
        } else {
            assert!(
                (shown - state.time_left()).abs() < WITHIN,
                "the {} state shows a time left of {shown}, not {}",
                state.name(),
                state.time_left()
            );
        }
    }
}

/// Runs every layout check on `tree`, drawn from `app` at `profile` as `screen`, with the fit
/// rules of `specs/019-skip-hints.md` and `specs/022-skip-countdown.md`: what `app` hands the
/// playback overlays and the skip hint's label fit whole, the hint's shadow may be cut, and so
/// may the white part's copy of the pill and of the label.
fn assert_hint_layout(tree: &ElementTree, profile: &Profile, screen: &str, app: &App) {
    let mut texts = must_fit_of(app);
    texts.extend(app.skip_hint().map(String::from));
    let must_fit: Vec<_> = texts.iter().map(String::as_str).collect();
    assert_layout(
        tree,
        profile,
        screen,
        &must_fit,
        &["SkipHint::white-fill", "SkipHint::white-label"],
        FocusGrowth::NO_SHADOW,
    );
}

/// Draws `state` at every profile, runs every layout check with the fit rules of
/// `specs/019-skip-hints.md` and compares the render with its recorded pixel hash (UT-26). A
/// focused hint grows by its scale alone, as the window may cut its shadow.
fn check_state(state: HintState) {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = draw(state, &library, profile);
        let image = harness::snapshot(&window);
        harness::assert_no_size_limits(&window, profile, state.name());
        let tree = ElementTree::read(&window);

        assert_hint_layout(&tree, profile, state.name(), &app);
        assert_matches_reference(&image, profile, state.name());
    }
}

#[test]
fn ut26_skip_intro() {
    check_state(HintState::SkipIntro);
}

#[test]
fn ut26_skip_intro_osd() {
    check_state(HintState::SkipIntroOsd);
}

#[test]
fn ut26_next_episode() {
    check_state(HintState::NextEpisode);
}

#[test]
fn ut26_next_episode_letterbox() {
    check_state(HintState::NextEpisodeLetterbox);
}

#[test]
fn ut26_next_episode_info() {
    check_state(HintState::NextEpisodeInfo);
}

#[test]
fn ut26_skip_credits_scope() {
    check_state(HintState::SkipCreditsScope);
}

/// The skip hint's pill in `ui/app.slint`.
const HINT_PILL: &str = "::hint-pill";

/// The parts of the skip hint's pill in `ui/playback.slint`.
const TOUCH_AREA: &str = "SkipHint::touch";
const WHITE_PART: &str = "SkipHint::white-part";
const DARK_LABEL: &str = "SkipHint::dark-label";
const WHITE_LABEL: &str = "SkipHint::white-label";

/// One state drawn at one profile: its window and `App`, the window's element tree, and a name for
/// the render in failure messages.
struct Drawn {
    window: AppWindow,
    app: App,
    tree: ElementTree,
    at: String,
}

/// Draws every state at every profile, and calls `check` with each render.
fn for_each_state_and_profile(mut check: impl FnMut(&Drawn)) {
    let library = screens::test_library();
    for state in HintState::ALL {
        for profile in PROFILES {
            let (window, app) = draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let at = format!("the {} state at {}", state.name(), profile.name);
            check(&Drawn {
                window,
                app,
                tree,
                at,
            });
        }
    }
}

/// The `hint-pill` as laid out: the one visible node of that name that `focus-scale` does not
/// grow, as Slint draws the grown pill in a scaled node above it.
fn laid_out_pill<'a>(tree: &'a ElementTree, at: &str) -> &'a Node {
    let pills: Vec<_> = visible_named(tree, HINT_PILL)
        .into_iter()
        .filter(|node| near(node.scale, 1.0))
        .collect();
    assert_eq!(pills.len(), 1, "{at} lays out one {HINT_PILL}: {pills:#?}");
    pills[0]
}

/// The part of the pill that ends with `suffix`, laid out even when it draws nothing. Slint gives
/// an element that clips a second node of its name, which must hold the same rect.
fn laid_out_part<'a>(tree: &'a ElementTree, suffix: &'a str, at: &str) -> &'a Node {
    let mut parts = tree.named(suffix);
    let part = parts
        .next()
        .unwrap_or_else(|| panic!("{at} lays out no {suffix}"));
    for other in parts {
        assert!(
            same_rect(part.rect, other.rect),
            "{at}: the nodes of {suffix} differ: {part:?}, {other:?}"
        );
    }
    part
}

#[test]
fn the_window_takes_the_time_left_of_each_state() {
    for_each_state_and_profile(
        |Drawn {
             window,
             app,
             tree,
             at,
         }| {
            let time_left = app
                .hint_time_left()
                .unwrap_or_else(|| panic!("{at}: the core hands no time left"));
            assert_eq!(window.get_skip_hint_time_left(), time_left, "{at}");

            let window_height = tree.nodes.first().expect("the tree has a root").rect.height;
            let width = window.global::<Theme>().get_skip_hint_width();
            let expected = 240.0 * window_height / REFERENCE_HEIGHT;
            assert!(
                near(width, expected),
                "{at}: Theme.skip-hint-width is {width}, not 240 reference pixels, {expected}"
            );
        },
    );
}

#[test]
fn the_hints_drawn_width_is_its_pill_at_focus_scale() {
    for_each_state_and_profile(
        |Drawn {
             window, tree, at, ..
         }| {
            let grown: Vec<_> = visible_named(tree, HINT_PILL)
                .into_iter()
                .filter(|node| node.scale > 1.0)
                .collect();
            assert_eq!(grown.len(), 1, "{at} grows one {HINT_PILL}: {grown:#?}");
            let scale = grown[0].scale;
            let focus_scale = window.global::<Theme>().get_focus_scale();
            assert!(
                near(scale, focus_scale),
                "{at}: the {HINT_PILL} grows by {scale}, not Theme.focus-scale, {focus_scale}"
            );

            let pill_width = laid_out_pill(tree, at).rect.width;
            let drawn_width = ui::hint_drawn_width(window);
            assert!(
                near(drawn_width, pill_width * scale),
                "{at}: ui::hint_drawn_width is {drawn_width}, not the pill's width, {pill_width}, \
                 times its scale, {scale}"
            );
        },
    );
}

/// FR-6 of `specs/022-skip-countdown.md` at `legion-go-2`, whose scale factor of 2.6667 makes a
/// physical pixel a fraction of a logical one: the window redraws only on `Command::HintEdge`.
#[test]
fn fr6_the_window_follows_the_edge_within_a_physical_pixel() {
    const LAST_POSITION: f64 = 79.9;
    const INTRO_COUNT_SECONDS: f64 = 20.0;
    const STEP_PIXELS: f64 = 0.3;
    let legion_go_2 = profile("legion-go-2").unwrap();
    let library = screens::test_library();
    let (window, mut app) = draw(HintState::SkipIntro, &library, legion_go_2);
    app.set_hint_pixels(
        ui::hint_drawn_width(&window),
        window.window().scale_factor(),
    );
    let theme = window.global::<Theme>();
    let physical_width = f64::from(theme.get_skip_hint_width() * theme.get_focus_scale())
        * f64::from(legion_go_2.scale());
    let step_seconds = STEP_PIXELS * INTRO_COUNT_SECONDS / physical_width;

    let (mut ticks, mut edges) = (0_u32, 0_u32);
    for step in 1_u32.. {
        let position = HintState::SkipIntro.position() + f64::from(step) * step_seconds;
        if position > LAST_POSITION {
            break;
        }
        app.set_position(Some(position));
        let commands = app.tick(Duration::from_millis(u64::from(step)));
        ticks += 1;
        if commands.contains(&Command::HintEdge) {
            edges += 1;
            ui::sync(&window, &app, &BrowseModels::default());
        }

        let at = format!("{position} s, tick {step}");
        let time_left = app
            .hint_time_left()
            .unwrap_or_else(|| panic!("{at}: no hint shows"));
        let lag = f64::from(window.get_skip_hint_time_left() - time_left).abs() * physical_width;
        assert!(
            lag <= 1.0,
            "{at}: the window shows {}, {lag} physical pixels from {time_left}",
            window.get_skip_hint_time_left()
        );
    }

    assert!(
        edges > 0,
        "no tick of {ticks} returns {:?}",
        Command::HintEdge
    );
    assert!(
        edges * 2 < ticks,
        "{edges} of {ticks} ticks return {:?}, not a minority",
        Command::HintEdge
    );
}

#[test]
fn ut31_the_hint_is_skip_hint_width_wide_and_back_height_tall() {
    for_each_state_and_profile(
        |Drawn {
             window, tree, at, ..
         }| {
            let pill = laid_out_pill(tree, at).rect;
            let theme = window.global::<Theme>();
            let (width, height) = (theme.get_skip_hint_width(), theme.get_back_height());
            assert!(
                near(pill.width, width) && near(pill.height, height),
                "{at}: the hint is {} by {} px, not Theme.skip-hint-width by Theme.back-height, \
                 {width} by {height} px",
                pill.width,
                pill.height
            );

            let touch = only_visible(tree, TOUCH_AREA, at).rect;
            assert!(
                touch.width >= pill.width - TOLERANCE && touch.height >= pill.height - TOLERANCE,
                "{at}: {TOUCH_AREA}, {touch:?}, is smaller than the pill, {pill:?}"
            );
        },
    );
}

#[test]
fn fr1_body_strong_weight_is_600() {
    harness::init();
    let window = AppWindow::new().expect("an off-screen AppWindow is created");

    assert_eq!(
        window.global::<Theme>().get_body_strong_weight(),
        600,
        "Theme.body-strong-weight is not 600"
    );
}

#[test]
fn ut31_the_white_part_starts_at_the_time_lefts_place() {
    for_each_state_and_profile(
        |Drawn {
             window,
             app,
             tree,
             at,
         }| {
            let pill = laid_out_pill(tree, at).rect;
            let white = laid_out_part(tree, WHITE_PART, at).rect;
            let time_left = app
                .hint_time_left()
                .unwrap_or_else(|| panic!("{at}: the core hands no time left"));

            let place = right(pill) - time_left * pill.width;
            let one_physical_pixel = 1.0 / window.window().scale_factor();
            assert!(
                (white.x - place).abs() <= one_physical_pixel,
                "{at}: the white part starts at {}, not {place}, {time_left} of the pill's width \
                 from its right, {}",
                white.x,
                right(pill)
            );
            assert!(
                near(right(white), right(pill))
                    && near(white.y, pill.y)
                    && near(white.height, pill.height),
                "{at}: the white part, {white:?}, does not end at the pill's right and have its \
                 height, {pill:?}"
            );
        },
    );
}

#[test]
fn ut31_each_label_copy_fits_inside_the_padding() {
    for_each_state_and_profile(
        |Drawn {
             window, tree, at, ..
         }| {
            let pill = laid_out_pill(tree, at).rect;
            let padding = window.global::<Theme>().get_back_padding_x();
            let label_box = Rect {
                x: pill.x + padding,
                y: pill.y,
                width: pill.width - 2.0 * padding,
                height: pill.height,
            };

            for name in [DARK_LABEL, WHITE_LABEL] {
                let copy = laid_out_part(tree, name, at);
                assert!(
                    same_rect(copy.rect, label_box),
                    "{at}: {name} is at {:?}, not in {label_box:?}, Theme.back-padding-x, \
                     {padding}, inside the pill, {pill:?}",
                    copy.rect
                );
                let natural = copy
                    .natural_size
                    .unwrap_or_else(|| panic!("{at}: {name} is no text"));
                assert!(
                    natural.width <= label_box.width + TOLERANCE
                        && natural.height <= label_box.height + TOLERANCE,
                    "{at}: {name} needs {natural:?}, more than its box, {label_box:?}"
                );
            }
        },
    );
}

/// The hint's pill in the physical pixels of a render. Layer A's software renderer draws no
/// `transform-scale`, so a render holds the pill at its laid-out rect, not grown by `focus-scale`.
#[derive(Debug, Clone, Copy)]
struct PhysicalPill {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl PhysicalPill {
    fn of(window: &AppWindow, tree: &ElementTree, at: &str) -> Self {
        let laid_out = laid_out_pill(tree, at).rect;
        let scale = f64::from(window.window().scale_factor());
        Self {
            left: f64::from(laid_out.x) * scale,
            top: f64::from(laid_out.y) * scale,
            right: f64::from(right(laid_out)) * scale,
            bottom: f64::from(bottom(laid_out)) * scale,
        }
    }
}

/// The red of the pixel of `image` at `column` and `row`.
fn red_at(image: &Image, column: usize, row: usize) -> u8 {
    image.as_slice()[row * image.width() as usize + column].r
}

/// One render of `HintState::SkipIntro`: its image, its pill, and a name for the render in failure
/// messages.
struct IntroRender {
    image: Image,
    pill: PhysicalPill,
    at: String,
}

/// Draws `HintState::SkipIntro` at every profile, and calls `check` with each render.
fn for_each_intro_render(mut check: impl FnMut(&IntroRender)) {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, _) = draw(HintState::SkipIntro, &library, profile);
        let tree = ElementTree::read(&window);
        let at = format!(
            "the {} state at {}",
            HintState::SkipIntro.name(),
            profile.name
        );
        let pill = PhysicalPill::of(&window, &tree, &at);
        check(&IntroRender {
            image: harness::snapshot(&window),
            pill,
            at,
        });
    }
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "debt: a named helper that rounds a length down to a pixel index and clamps it at 0"
)]
fn fr2_the_render_turns_white_at_the_edge() {
    for_each_intro_render(|IntroRender { image, pill, at }| {
        let above_the_label = pill.top + 0.15 * (pill.bottom - pill.top);
        let row = above_the_label.floor() as usize;
        let edge_column = ((pill.left + pill.right) / 2.0).floor() as usize;

        let dark = red_at(image, edge_column - 2, row);
        let white = red_at(image, edge_column + 1, row);
        assert!(
            dark < 128 && white >= 200,
            "{at}: at row {row}, the pixel 2 left of the centre column {edge_column}, where the \
             time left is 0.5, has red {dark}, under 128 wanted, and the pixel 1 right of it has \
             red {white}, 200 or more wanted; {pill:?}"
        );
    });
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "debt: a named helper that rounds a length down to a pixel index and clamps it at 0"
)]
fn fr2_the_white_part_is_round_at_the_pills_right_end() {
    for_each_intro_render(|IntroRender { image, pill, at }| {
        let row = pill.top.floor() as usize + 2;
        let column = pill.right.floor() as usize - 2;

        let red = red_at(image, column, row);
        assert!(
            red < 128,
            "{at}: the pixel 2 left of and 2 below the pill's top right corner, at column \
             {column} and row {row}, has red {red}, under 128 wanted: the white part is not \
             round there; {pill:?}"
        );
    });
}

#[test]
fn fr3_the_label_is_text_on_the_dark_part_and_focus_ink_on_the_white_part() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let (window, _) = draw(HintState::SkipIntro, &library, tv_1080);
    let tree = ElementTree::read(&window);
    let image = harness::snapshot(&window);
    let at = "the skip-intro state at tv-1080";
    let scale = tv_1080.scale();
    let theme = window.global::<Theme>();

    let pill = laid_out_pill(&tree, at).rect;
    let label_node = laid_out_part(&tree, DARK_LABEL, at);
    let label_box = label_node.rect;
    let natural = label_node
        .natural_size
        .unwrap_or_else(|| panic!("{at}: {DARK_LABEL} is no text"));
    let label = Rect {
        x: label_box.x + (label_box.width - natural.width) / 2.0,
        y: label_box.y + (label_box.height - natural.height) / 2.0,
        width: natural.width,
        height: natural.height,
    };

    let edge = pill.x + pill.width / 2.0;
    let physical_pixels = |count: f32| count / scale;
    let dark_half = Rect {
        width: edge - physical_pixels(3.0) - label.x,
        ..label
    };
    let white_half = Rect {
        x: edge + physical_pixels(3.0),
        width: right(label) - edge - physical_pixels(3.0),
        ..label
    };
    assert!(
        dark_half.width > 0.0 && white_half.width > 0.0,
        "{at}: the label, {label:?}, does not lie over both parts of the pill, split at {edge}"
    );

    let lightest_on_dark = brightest_pixel(&image, scale, dark_half);
    assert!(
        is_colour(lightest_on_dark, theme.get_text()),
        "{at}: the label's brightest pixel left of the edge is {lightest_on_dark:?}, not Theme.text, \
         {:?}",
        theme.get_text().to_argb_u8()
    );
    let darkest_on_dark = darkest_pixel(&image, scale, dark_half);
    assert!(
        darkest_on_dark.r > 30,
        "{at}: the darkest pixel left of the edge is {darkest_on_dark:?}, with red 30 or less, \
         as dark as Theme.focus-ink, {:?}: ink drawn over the dark part",
        theme.get_focus_ink().to_argb_u8()
    );
    let darkest_on_white = darkest_pixel(&image, scale, white_half);
    assert!(
        is_colour(darkest_on_white, theme.get_focus_ink()),
        "{at}: the label's darkest pixel right of the edge is {darkest_on_white:?}, not \
         Theme.focus-ink, {:?}",
        theme.get_focus_ink().to_argb_u8()
    );
}

#[test]
fn ut27_the_hint_sits_where_the_core_places_it() {
    for_each_state_and_profile(|Drawn { app, tree, at, .. }| {
        let pill = laid_out_pill(tree, at).rect;
        let place = app.hint_place();

        assert!(
            near(right(pill), place.right) && near(bottom(pill), place.bottom),
            "{at}: the hint is at {pill:?}, not at {place:?}"
        );
    });
}

#[test]
fn ut27_the_hint_ends_info_gap_above_the_bottom_panel_and_never_meets_it() {
    for_each_state_and_profile(
        |Drawn {
             window,
             app,
             tree,
             at,
         }| {
            let pill = laid_out_pill(tree, at).rect;
            let info_gap = window.global::<Theme>().get_info_gap();

            let panels = visible_named(tree, "::bottom-panel");
            assert_eq!(
                panels.len(),
                usize::from(app.osd_visible()),
                "{at}: the bottom panel shows with the OSD: {panels:#?}"
            );
            for panel in panels {
                assert!(
                    !intersect(pill, panel.rect),
                    "{at}: the hint, {pill:?}, meets the bottom panel, {:?}",
                    panel.rect
                );
                assert!(
                    near(bottom(pill), panel.rect.y - info_gap),
                    "{at}: the hint, {pill:?}, does not end {info_gap} px above the bottom panel, \
                 {:?}",
                    panel.rect
                );
            }
        },
    );
}

#[test]
fn ut27_the_hints_touch_area_is_a_touch_target_centred_on_the_pill() {
    for_each_state_and_profile(|Drawn { tree, at, .. }| {
        let touch = only_visible(tree, TOUCH_AREA, at);
        let pill = laid_out_pill(tree, at);

        assert!(touch.taps, "{at}: {touch:?} takes no taps");
        assert!(
            same_point(centre(touch.rect), centre(pill.rect)),
            "{at}: {TOUCH_AREA} is not centred on the pill, {pill:?}: {touch:?}"
        );
        let small: Vec<_> = check_layout(tree, &[], &[], FocusGrowth::NO_SHADOW)
            .into_iter()
            .filter(|violation| violation.check == Check::TouchTarget)
            .filter(|violation| violation.elements.iter().any(|name| name == TOUCH_AREA))
            .collect();
        assert!(small.is_empty(), "{at}: {small:#?}");
    });
}

#[test]
fn ut27_a_tap_on_the_hint_presses_it_and_never_reaches_the_video() {
    for_each_state_and_profile(
        |Drawn {
             window, tree, at, ..
         }| {
            let (x, y) = centre(laid_out_pill(tree, at).rect);

            assert_eq!(
                taps_at(window, LogicalPosition::new(x, y)),
                Taps {
                    skip_hint: 1,
                    ..Taps::default()
                },
                "{at}"
            );
        },
    );
}

#[test]
fn ut27_the_info_panel_and_the_volume_pill_draw_over_the_hint() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = draw_driven(&library, profile, |app| {
            HintState::NextEpisodeInfo.drive(app, &library, profile);
            press(app, &[Action::VolumeDown]);
        });
        let at = format!(
            "the next-episode-info state with the volume pill at {}",
            profile.name
        );
        assert!(
            app.skip_hint().is_some() && app.info_visible() && app.volume_pill().is_some(),
            "{at}: the hint, the info panel and the volume pill show"
        );
        let tree = ElementTree::read(&window);

        let outermost = *visible_named(&tree, HINT_PILL)
            .first()
            .unwrap_or_else(|| panic!("{at} draws the {HINT_PILL}"));
        let (_, last_of_hint) = drawn_span(&tree, outermost);
        for overlay in ["::info-panel", "::volume-pill"] {
            let (first, _) = drawn_span(&tree, only_visible(&tree, overlay, &at));
            assert!(
                first > last_of_hint,
                "{at}: {overlay}, from node {first}, starts before the end of the hint, node \
                 {last_of_hint}"
            );
        }
    }
}

/// UT-28 of `specs/019-skip-hints.md`: the bottom panel's hints keep their places and their width
/// under `Pause` and under the skip hint's labels (018 FR-2, 019 FR-17).
#[test]
fn ut28_the_bottom_panels_hints_keep_their_places_under_a_skip_label() {
    let library = screens::test_library();
    for profile in PROFILES {
        let renders = [
            (
                "playing-osd",
                "Pause",
                playback::draw(OsdState::PlayingOsd, &library, profile),
            ),
            (
                "skip-intro-osd",
                osd::SKIP_INTRO,
                draw(HintState::SkipIntroOsd, &library, profile),
            ),
            (
                "next-episode-info",
                osd::NEXT_EPISODE,
                draw(HintState::NextEpisodeInfo, &library, profile),
            ),
        ];
        let mut first: Option<HintRow> = None;
        for (name, label, (window, _)) in renders {
            let tree = ElementTree::read(&window);
            let at = format!("the {name} state at {}", profile.name);
            let row = HintRow::read(&window, &tree, at.clone());
            assert_eq!(row.a_label(), label, "{at}: the A hint");
            match &first {
                Some(first) => row.assert_steady_with(first),
                None => first = Some(row),
            }
        }
    }
}

#[test]
fn the_playing_osds_a_hint_fits_whole_under_each_skip_label() {
    let library = screens::test_library();
    let labels = [
        (IN_RECAP, osd::SKIP_RECAP),
        (IN_OPENING, osd::SKIP_INTRO),
        (IN_ENDING, osd::SKIP_CREDITS),
        (IN_PREVIEW, osd::NEXT_EPISODE),
    ];
    for profile in PROFILES {
        let (window, _) = playback::draw(OsdState::PlayingOsd, &library, profile);
        let tree = ElementTree::read(&window);
        let at = format!("the playing-osd state at {}", profile.name);
        let pause = HintRow::read(&window, &tree, at);

        for (position, label) in labels {
            let (window, app) = draw_driven(&library, profile, |app| {
                play_at(app, &library, position, &[Action::Confirm]);
            });
            let tree = ElementTree::read(&window);
            let at = format!("the playing OSD at {position} s at {}", profile.name);

            let row = HintRow::read(&window, &tree, at.clone());
            assert_eq!(row.a_label(), label, "{at}: the A hint");
            row.assert_steady_with(&pause);
            assert_hint_layout(&tree, profile, &at, &app);
        }
    }
}
