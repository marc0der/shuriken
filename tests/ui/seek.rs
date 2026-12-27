//! The seek pill of `specs/027-chapter-seeks.md`, drawn through the testable core over the video
//! stand-in.

use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::time::Duration;

use shuriken::app::pill::SeekPill;
use shuriken::app::{Action, App};
use shuriken::segments::Chapter;
use shuriken::tracks::TracksPlaying;
use shuriken::ui::{AppWindow, Theme};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};
use xtask::profiles::{PROFILES, Profile, profile};

use crate::harness;
use crate::layout::{TOLERANCE, near, same_rect};
use crate::playback::{
    self, EPISODE_SECONDS, FRIEREN, HintRow, LaidOutOverlays, OsdState, Taps, bottom, centre,
    check_drawn, draw_driven, drawn_from_to, japanese_tracks, lit_bounds, must_fit_of,
    only_visible, picture_aspect, picture_margins, right, taps_at, text_of, texts_within,
    visible_named, visible_within,
};
use crate::screens::{self, TestLibrary, press, select_series};
use crate::tree::{ElementTree, Node, Rect};

/// The chapters of the chapter states: a name and a start in seconds each.
const CHAPTERS: [(&str, f64); 4] = [
    ("Prologue", 0.0),
    ("Part A", 90.0),
    (LANDING_CHAPTER, 674.0),
    ("Epilogue", 1265.0),
];

/// The chapter that Up lands on in the chapter states.
const LANDING_CHAPTER: &str = "Part B";

/// `chapter-pill-long`'s name for `LANDING_CHAPTER`, too long for half the frame at every
/// profile.
const LONG_CHAPTER: &str = "Part B: The Mage Who Outlived the Hero Sets Out Again to Learn What \
                            Every Short Human Life Left Behind Along the Northern Road";

/// A state of the seek pill that Layer A draws (`specs/027-chapter-seeks.md`, States).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SeekState {
    SeekPill,
    SeekPillReplay,
    ChapterPill,
    ChapterPillLong,
    ChapterOsd,
    SeekPillPaused,
    SeekPillScope,
}

impl SeekState {
    /// Every state, in the order of the spec's table.
    const ALL: [Self; 7] = [
        Self::SeekPill,
        Self::SeekPillReplay,
        Self::ChapterPill,
        Self::ChapterPillLong,
        Self::ChapterOsd,
        Self::SeekPillPaused,
        Self::SeekPillScope,
    ];

    /// The state's name in the spec's table, such as `chapter-pill-long`.
    fn name(self) -> &'static str {
        match self {
            Self::SeekPill => "seek-pill",
            Self::SeekPillReplay => "seek-pill-replay",
            Self::ChapterPill => "chapter-pill",
            Self::ChapterPillLong => "chapter-pill-long",
            Self::ChapterOsd => "chapter-osd",
            Self::SeekPillPaused => "seek-pill-paused",
            Self::SeekPillScope => "seek-pill-scope",
        }
    }

    /// The picture's width over its height; `None` where the picture fills the window.
    fn aspect(self) -> Option<f64> {
        match self {
            Self::SeekPillScope => Some(2.39),
            _ => None,
        }
    }

    /// The tracks the state plays: `japanese_tracks`, whose full subtitles start no replay, or
    /// for `seek-pill-replay` the same English full track, not showing, so a Left starts one.
    fn tracks(self) -> TracksPlaying {
        let japanese = japanese_tracks();
        match self {
            Self::SeekPillReplay => TracksPlaying {
                sub: None,
                subs: japanese.sub.clone().into_iter().collect(),
                ..japanese
            },
            _ => japanese,
        }
    }

    /// The chapter list of the chapter states, with `chapter-pill-long`'s long name for
    /// `LANDING_CHAPTER`; `None` for a file without chapters.
    fn chapters(self) -> Option<Vec<Chapter>> {
        let landing = match self {
            Self::ChapterPill | Self::ChapterOsd => LANDING_CHAPTER,
            Self::ChapterPillLong => LONG_CHAPTER,
            _ => return None,
        };
        let chapters = CHAPTERS.map(|(title, start)| {
            let title = if title == LANDING_CHAPTER {
                landing
            } else {
                title
            };
            Chapter {
                title: title.to_owned(),
                start,
            }
        });
        Some(chapters.to_vec())
    }

    /// The position before the state's presses, the presses, and the position the seek lands at.
    fn seek(self) -> (f64, &'static [Action], f64) {
        match self {
            Self::SeekPill | Self::SeekPillReplay | Self::SeekPillScope => {
                (15.0, &[Action::Left], 5.0)
            }
            Self::ChapterPill | Self::ChapterPillLong => (100.0, &[Action::Up], 674.0),
            Self::ChapterOsd => (100.0, &[Action::Confirm, Action::Up], 674.0),
            Self::SeekPillPaused => (
                5.0,
                &[Action::Confirm, Action::Confirm, Action::Right],
                15.0,
            ),
        }
    }

    /// Brings `app`, made for `library` and not yet scanned, into this state at `profile`. It
    /// never ticks, so the pill that the presses show still shows.
    fn drive(self, app: &mut App, library: &TestLibrary, profile: &Profile) {
        app.finish_scan(library.videos.clone());
        select_series(app, FRIEREN);
        press(app, &[Action::Confirm, Action::Confirm]);
        app.set_duration(Some(EPISODE_SECONDS));
        app.set_tracks(self.tracks());
        if let Some(chapters) = self.chapters() {
            app.set_chapters(chapters);
        }
        let (from, actions, landing) = self.seek();
        app.set_position(Some(from));
        press(app, actions);
        app.set_position(Some(landing));
        if let Some(aspect) = self.aspect() {
            app.set_picture(Some(picture_margins(profile, aspect)));
        }
    }
}

/// `state` drawn from `library` at `profile`, and the `App` that drove it.
fn draw(state: SeekState, library: &TestLibrary, profile: &Profile) -> (AppWindow, App) {
    draw_driven(library, profile, |app| state.drive(app, library, profile))
}

/// What the overlays show of a state besides the picture, as its `App` reports it.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    seek_pill: Option<SeekPill>,
    volume_pill: Option<String>,
    osd_visible: bool,
    paused: bool,
    /// The label of the bottom panel's `▲ ▼` hint; `None` while the panel is hidden.
    up_down_label: Option<&'static str>,
}

fn shown(app: &App) -> Shown {
    Shown {
        seek_pill: app.seek_pill(),
        volume_pill: app.volume_pill(),
        osd_visible: app.osd_visible(),
        paused: app.paused(),
        up_down_label: app
            .osd_hints()
            .iter()
            .find(|hint| hint.glyph == "▲ ▼")
            .map(|hint| hint.label),
    }
}

fn pill(text: &str, room: &str, subtitles: bool) -> SeekPill {
    SeekPill {
        text: text.to_owned(),
        room: room.to_owned(),
        subtitles,
    }
}

fn name_pill(name: &str) -> SeekPill {
    pill(name, "", false)
}

#[test]
fn seek_states_match_the_spec_table() {
    let deck_lcd = profile("deck-lcd").unwrap();
    let library = screens::test_library();
    let window = f64::from(deck_lcd.width) / f64::from(deck_lcd.height);
    let playing = |seek_pill| Shown {
        seek_pill: Some(seek_pill),
        volume_pill: None,
        osd_visible: false,
        paused: false,
        up_down_label: None,
    };
    let spec_table = [
        (
            "seek-pill",
            playing(pill("−10 s · 0:05", "−10 s · 44:44", false)),
            window,
        ),
        (
            "seek-pill-replay",
            playing(pill("−10 s · 0:05", "−10 s · 44:44", true)),
            window,
        ),
        ("chapter-pill", playing(name_pill(LANDING_CHAPTER)), window),
        (
            "chapter-pill-long",
            playing(name_pill(LONG_CHAPTER)),
            window,
        ),
        (
            "chapter-osd",
            Shown {
                osd_visible: true,
                up_down_label: Some("Chapter"),
                ..playing(name_pill(LANDING_CHAPTER))
            },
            window,
        ),
        (
            "seek-pill-paused",
            Shown {
                osd_visible: true,
                paused: true,
                up_down_label: Some("60 s"),
                ..playing(pill("+10 s · 0:15", "+10 s · 44:44", false))
            },
            window,
        ),
        (
            "seek-pill-scope",
            playing(pill("−10 s · 0:05", "−10 s · 44:44", false)),
            2.39,
        ),
    ];
    assert_eq!(
        SeekState::ALL.map(SeekState::name),
        spec_table.each_ref().map(|(name, ..)| *name)
    );

    for (state, (name, expected, aspect)) in SeekState::ALL.into_iter().zip(spec_table) {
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

/// The texts of `state`, drawn from `app`, that must fit whole (`specs/027-chapter-seeks.md`, Fit
/// rules): what `app` hands the playback overlays, the `Chapter` hint label among them, and the
/// seek pill's text in every state but `chapter-pill-long`, whose name may elide.
fn seek_must_fit(state: SeekState, app: &App) -> Vec<String> {
    let mut texts = must_fit_of(app);
    if state != SeekState::ChapterPillLong {
        texts.extend(app.seek_pill().map(|pill| pill.text));
    }
    texts
}

/// Draws `state` at every profile, runs every layout check with the fit rules of
/// `specs/027-chapter-seeks.md` and compares the render with its recorded pixel hash (UT-43).
fn check_state(state: SeekState) {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = draw(state, &library, profile);
        check_drawn(&window, profile, state.name(), &seek_must_fit(state, &app));
    }
}

#[test]
fn ut43_seek_pill() {
    check_state(SeekState::SeekPill);
}

#[test]
fn ut43_seek_pill_replay() {
    check_state(SeekState::SeekPillReplay);
}

#[test]
fn ut43_chapter_pill() {
    check_state(SeekState::ChapterPill);
}

#[test]
fn ut43_chapter_pill_long() {
    check_state(SeekState::ChapterPillLong);
}

#[test]
fn ut43_chapter_osd() {
    check_state(SeekState::ChapterOsd);
}

#[test]
fn ut43_seek_pill_paused() {
    check_state(SeekState::SeekPillPaused);
}

#[test]
fn ut43_seek_pill_scope() {
    check_state(SeekState::SeekPillScope);
}

/// How long the seek pill shows after the press that showed it (`specs/027-chapter-seeks.md`,
/// FR-13).
const PILL_SHOWS: Duration = Duration::from_millis(1500);

/// The name of the seek pill in the element tree.
const SEEK_PILL: &str = "::seek-pill";

/// One state drawn at one profile: the state, the profile, its window and `App`, the window's
/// element tree, and a name for the render in failure messages.
struct Drawn {
    state: SeekState,
    profile: &'static Profile,
    window: AppWindow,
    app: App,
    tree: ElementTree,
    at: String,
}

/// Draws each of `states` from `library` at every profile, and calls `check` with each render.
fn for_each_render(library: &TestLibrary, states: &[SeekState], mut check: impl FnMut(&Drawn)) {
    for &state in states {
        for profile in PROFILES {
            let (window, app) = draw(state, library, profile);
            let tree = ElementTree::read(&window);
            let at = format!("the {} state at {}", state.name(), profile.name);
            check(&Drawn {
                state,
                profile,
                window,
                app,
                tree,
                at,
            });
        }
    }
}

/// The one seek pill that `drawn` shows.
fn drawn_pill(drawn: &Drawn) -> &Node {
    only_visible(&drawn.tree, SEEK_PILL, &drawn.at)
}

/// The one text that the seek pill of `drawn` shows: its label.
fn pill_label<'a>(drawn: &'a Drawn, pill: &Node) -> &'a Node {
    let texts = texts_within(&drawn.tree, pill);
    assert_eq!(
        texts.len(),
        1,
        "{}: the seek pill's texts: {texts:#?}",
        drawn.at
    );
    texts[0]
}

#[test]
fn ut43_the_seek_pill_sits_where_the_volume_pill_sits() {
    let library = screens::test_library();
    for_each_render(&library, &SeekState::ALL, |drawn| {
        let places = drawn.app.overlay_places();
        let back_height = drawn.window.global::<Theme>().get_back_height();
        let pill = drawn_pill(drawn).rect;

        assert!(
            near(pill.y, places.back_y)
                && near(centre(pill).0, places.volume_centre)
                && near(pill.height, back_height),
            "{}: the seek pill is at {pill:?}, not {back_height} px tall with its top at {} and \
             its centre at {}",
            drawn.at,
            places.back_y,
            places.volume_centre
        );
    });
}

#[test]
fn ut43_the_seek_pill_is_at_most_half_the_frame_wide_and_shows_alone() {
    let library = screens::test_library();
    for_each_render(&library, &SeekState::ALL, |drawn| {
        let widest = drawn.app.overlay_places().pill_widest;
        let pill = drawn_pill(drawn).rect;

        assert!(
            pill.width <= widest + TOLERANCE,
            "{}: the seek pill is {} wide, wider than half the frame, {widest}",
            drawn.at,
            pill.width
        );
        assert!(
            visible_named(&drawn.tree, "::volume-pill").is_empty(),
            "{}: the volume pill shows beside the seek pill",
            drawn.at
        );
    });
}

#[test]
fn a_long_chapter_name_elides_in_a_pill_half_the_frame_wide() {
    let library = screens::test_library();
    for_each_render(&library, &[SeekState::ChapterPillLong], |drawn| {
        let widest = drawn.app.overlay_places().pill_widest;
        let pill = drawn_pill(drawn);
        let label = pill_label(drawn, pill);
        let natural = label.natural_size.expect("the label is a text").width;

        assert!(
            near(pill.rect.width, widest),
            "{}: the seek pill is {} wide, not half the frame, {widest}",
            drawn.at,
            pill.rect.width
        );
        assert!(
            text_of(label) == LONG_CHAPTER
                && natural > label.rect.width + TOLERANCE
                && right(label.rect) <= right(pill.rect) + TOLERANCE,
            "{}: the label {label:?} does not elide {LONG_CHAPTER:?} inside the pill {:?}",
            drawn.at,
            pill.rect
        );
    });
}

/// The pairs of positions of `specs/027-chapter-seeks.md`, FR-21, at which the step pill is
/// equally wide: a file's duration, and each position with the text the pill then reads.
const STEADY_PAIRS: [(f64, [(f64, &str); 2]); 3] = [
    (
        EPISODE_SECONDS,
        [(595.0, "−10 s · 9:55"), (605.0, "−10 s · 10:05")],
    ),
    (3_599.5, [(5.0, "−10 s · 0:05"), (3_599.0, "−10 s · 59:59")]),
    (
        7_200.0,
        [(3_595.0, "−10 s · 0:59:55"), (3_605.0, "−10 s · 1:00:05")],
    ),
];

#[test]
fn the_step_pill_keeps_its_width_across_positions() {
    let library = screens::test_library();
    for profile in PROFILES {
        for (duration, positions) in STEADY_PAIRS {
            let [first, second] = positions.map(|(position, text)| {
                let (window, app) = draw_driven(&library, profile, |app| {
                    SeekState::SeekPill.drive(app, &library, profile);
                    app.set_duration(Some(duration));
                    app.set_position(Some(position));
                });
                let at = format!("the seek pill at {position} s at {}", profile.name);
                assert_eq!(
                    app.seek_pill().map(|pill| pill.text).as_deref(),
                    Some(text),
                    "{at}"
                );
                let tree = ElementTree::read(&window);
                (only_visible(&tree, SEEK_PILL, &at).rect.width, at)
            });
            assert!(
                near(first.0, second.0),
                "{} is {} wide, but {} is {} wide",
                first.1,
                first.0,
                second.1,
                second.0
            );
        }
    }
}

#[test]
fn the_replays_seek_pill_holds_a_whole_subtitles_icon_before_its_text() {
    let library = screens::test_library();
    for_each_render(&library, &[SeekState::SeekPillReplay], |drawn| {
        let at = &drawn.at;
        let theme = drawn.window.global::<Theme>();
        let (size, padding, gap) = (
            theme.get_chip_icon_size(),
            theme.get_back_padding_x(),
            theme.get_icon_gap(),
        );
        let pill = drawn_pill(drawn);
        let icons = visible_within(&drawn.tree, pill, "::subtitles-icon");
        assert_eq!(
            icons.len(),
            1,
            "{at}: the seek pill holds one icon: {icons:#?}"
        );
        let icon = icons[0].rect;
        let label = pill_label(drawn, pill).rect;
        assert!(
            near(icon.width, size)
                && near(icon.height, size)
                && near(icon.x, pill.rect.x + padding)
                && near(centre(icon).1, centre(pill.rect).1)
                && near(label.x, right(icon) + gap),
            "{at}: the icon {icon:?} is not a {size} px icon {padding} px into the pill {:?}, \
             vertically centred and {gap} px before the text {label:?}",
            pill.rect
        );

        let image = harness::snapshot(&drawn.window);
        let scale = drawn.profile.scale();
        let before_text = Rect {
            width: label.x - pill.rect.x,
            ..pill.rect
        };
        let (columns, rows) = lit_bounds(&image, scale, before_text)
            .unwrap_or_else(|| panic!("{at}: nothing is drawn before the text"));
        let drawn_span = |bounds: &RangeInclusive<usize>| {
            harness::pixel_length(*bounds.end() + 1 - *bounds.start())
        };
        assert!(
            harness::pixel_length(*columns.start()) >= icon.x * scale - 1.0
                && harness::pixel_length(*columns.end() + 1) <= right(icon) * scale + 1.0
                && harness::pixel_length(*rows.start()) >= icon.y * scale - 1.0
                && harness::pixel_length(*rows.end() + 1) <= bottom(icon) * scale + 1.0
                && drawn_span(&columns) >= icon.width * scale / 2.0
                && drawn_span(&rows) >= icon.height * scale / 2.0,
            "{at}: the icon {icon:?} is drawn over pixel columns {columns:?} and rows {rows:?} \
             at scale {scale}, not whole inside it"
        );
    });
}

#[test]
fn a_seek_pill_outside_a_replay_holds_no_icon() {
    let library = screens::test_library();
    let states: Vec<_> = SeekState::ALL
        .into_iter()
        .filter(|&state| state != SeekState::SeekPillReplay)
        .collect();
    for_each_render(&library, &states, |drawn| {
        let pill = drawn_pill(drawn);
        let icons = visible_within(&drawn.tree, pill, "::subtitles-icon");

        assert!(
            icons.is_empty(),
            "{}: the seek pill holds {icons:#?}",
            drawn.at
        );
        let padding = drawn.window.global::<Theme>().get_back_padding_x();
        assert!(
            near(pill_label(drawn, pill).rect.x, pill.rect.x + padding),
            "{}: the seek pill's text does not start at its padding",
            drawn.at
        );
    });
}

#[test]
fn the_chapter_osds_hints_keep_their_places_under_the_chapter_label() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (playing, _) = playback::draw(OsdState::PlayingOsd, &library, profile);
        let playing_tree = ElementTree::read(&playing);
        let playing_at = format!("the playing-osd state at {}", profile.name);
        let playing_row = HintRow::read(&playing, &playing_tree, playing_at);

        let (window, app) = draw(SeekState::ChapterOsd, &library, profile);
        let tree = ElementTree::read(&window);
        let at = format!("the chapter-osd state at {}", profile.name);
        assert!(
            app.osd_hints().iter().any(|hint| hint.label == "Chapter"),
            "{at}: the ▲ ▼ hint reads Chapter"
        );
        HintRow::read(&window, &tree, at).assert_steady_with(&playing_row);
    }
}

#[test]
fn the_seek_pill_moves_no_overlay() {
    let library = screens::test_library();
    for_each_render(&library, &SeekState::ALL, |drawn| {
        let at = &drawn.at;
        let (gone_window, gone_app) = draw_driven(&library, drawn.profile, |app| {
            drawn.state.drive(app, &library, drawn.profile);
            let _ = app.tick(PILL_SHOWS);
        });
        let gone_tree = ElementTree::read(&gone_window);
        let gone_at = format!("{at} once the seek pill has gone");
        assert!(
            gone_app.seek_pill().is_none() && visible_named(&gone_tree, SEEK_PILL).is_empty(),
            "{gone_at}: the seek pill still shows"
        );
        assert!(
            gone_app.osd_visible() == drawn.app.osd_visible()
                && gone_app.paused() == drawn.app.paused(),
            "{gone_at}: the OSD or the pause changed with the pill"
        );

        assert_eq!(
            drawn.app.overlay_places(),
            gone_app.overlay_places(),
            "{at}: the overlays' places are not those once the pill has gone"
        );
        let overlays = LaidOutOverlays::read(&drawn.tree, &drawn.app, at);
        let gone_overlays = LaidOutOverlays::read(&gone_tree, &gone_app, &gone_at);
        for ((name, rect), (_, gone_rect)) in overlays.all().into_iter().zip(gone_overlays.all()) {
            assert!(
                same_rect(rect, gone_rect),
                "{at}: {name} is at {rect:?}, not where it lies once the pill has gone, \
                 {gone_rect:?}"
            );
        }
    });
}

#[test]
fn the_seek_pill_draws_over_every_other_overlay() {
    let library = screens::test_library();
    let legion_go_2 = profile("legion-go-2").unwrap();
    let (window, app) = draw_driven(&library, legion_go_2, |app| {
        SeekState::SeekPillPaused.drive(app, &library, legion_go_2);
        press(app, &[Action::ToggleInfo]);
    });
    assert!(app.seek_pill().is_some(), "the seek pill shows");
    assert!(app.info_visible(), "the info panel shows");
    let tree = ElementTree::read(&window);
    let at = "the seek-pill-paused state with the info panel at legion-go-2";

    let (pill, _) = drawn_from_to(&tree, SEEK_PILL, at);
    for overlay in [
        "::info-panel",
        "::bottom-panel",
        "::back-button",
        "::paused-glyph",
    ] {
        let (_, last) = drawn_from_to(&tree, overlay, at);
        assert!(
            pill > last,
            "{at}: the seek pill, node {pill}, comes before the end of {overlay}, node {last}"
        );
    }
}

#[test]
fn a_tap_on_the_seek_pill_reaches_the_video() {
    let library = screens::test_library();
    for_each_render(&library, &SeekState::ALL, |drawn| {
        let (x, y) = centre(drawn_pill(drawn).rect);

        assert_eq!(
            taps_at(&drawn.window, LogicalPosition::new(x, y)),
            Taps {
                video: 1,
                ..Taps::default()
            },
            "{}",
            drawn.at
        );
    });
}

#[test]
fn a_repeated_key_press_tells_the_key_callback() {
    let library = screens::test_library();
    let (window, _) = draw(
        SeekState::SeekPill,
        &library,
        profile("legion-go-2").unwrap(),
    );
    let calls = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&calls);
    window.on_key(move |text, repeat| recorded.borrow_mut().push((text, repeat)));

    let left = SharedString::from(Key::LeftArrow);
    for event in [
        WindowEvent::KeyPressed { text: left.clone() },
        WindowEvent::KeyPressRepeated { text: left.clone() },
    ] {
        window.window().dispatch_event(event);
    }

    assert_eq!(
        *calls.borrow(),
        [(left.clone(), false), (left, true)],
        "the key callback's calls for a press of Left and its repeat in the seek-pill state at \
         legion-go-2"
    );
}
