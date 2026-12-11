//! The playback overlays of `specs/006-playback-overlays.md`, drawn through the testable core over
//! the window's flat background, which stands in for the video.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use shuriken::app::osd::{Chips, Heading};
use shuriken::app::{Action, App};
use shuriken::library::Video;
use shuriken::tracks::{Rule, Track, TrackKind, TracksPlaying};
use shuriken::ui::{AppWindow, Theme};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use xtask::profiles::{PROFILES, Profile, profile};

use crate::harness;
use crate::layout::{Check, FocusGrowth, TOLERANCE, check_layout};
use crate::reference;
use crate::screens::{self, TestLibrary, press, select_series};
use crate::tree::{ElementTree, Node, Rect};

const FRIEREN: &str = "葬送のフリーレン";
const FRIEREN_FIRST_EPISODE: &str = "葬送のフリーレン 第01話 冒険の終わり";

const EPISODE_SECONDS: f64 = 1440.0;
const LONG_EPISODE_SECONDS: f64 = 5025.0;
const POSITION_SECONDS: f64 = 30.0;

/// How long the paused OSD shows without input before it hides (FR-15).
const IDLE_HIDE: Duration = Duration::from_secs(300);

/// `paused-long`'s series and episode, long enough to elide at every profile.
const LONG_SERIES: &str =
    "Beyond the Journey's End, the Long Road North Where the Hero Once Walked";
const LONG_TITLE: &str = "The Mage Who Outlived the Hero Sets Out Again to Learn What Every Short \
                          Human Life Left Behind Along the Northern Road";

/// `paused-long`'s audio tag, shown as written, and subtitle title, long enough to draw both chips
/// at their widest, a third of the bottom panel, at every profile.
const LONG_AUDIO_LANGUAGE: &str = "x-original-japanese-broadcast-mix-restored-from-the-studio-\
                                   master-tapes-with-every-scene-intact";
const LONG_SUBTITLE_TITLE: &str = "Full Subtitles with Signs, Songs, Honorifics and Translator \
                                   Notes for Every Cultural Reference";

/// A state of the playback overlays that Layer A draws (`specs/006-playback-overlays.md`, "States
/// and steps").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsdState {
    Paused,
    PausedInfo,
    Info,
    PausedNoDuration,
    PausedLong,
    PausedIdle,
}

impl OsdState {
    /// Every state, in the order of the spec's table.
    pub const ALL: [Self; 6] = [
        Self::Paused,
        Self::PausedInfo,
        Self::Info,
        Self::PausedNoDuration,
        Self::PausedLong,
        Self::PausedIdle,
    ];

    /// The state's name in the spec's table, such as `paused-no-duration`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Paused => "paused",
            Self::PausedInfo => "paused-info",
            Self::Info => "info",
            Self::PausedNoDuration => "paused-no-duration",
            Self::PausedLong => "paused-long",
            Self::PausedIdle => "paused-idle",
        }
    }

    /// Brings `app`, made for `library` and not yet scanned, into this state.
    fn drive(self, app: &mut App, library: &TestLibrary) {
        if self == Self::PausedLong {
            app.finish_scan(vec![long_titled_video(&library.folder)]);
        } else {
            app.finish_scan(library.videos.clone());
            select_series(app, FRIEREN);
        }
        press(app, &[Action::Down, Action::Confirm]);
        match self {
            Self::PausedNoDuration => app.set_position(Some(POSITION_SECONDS)),
            Self::PausedLong => {
                app.set_duration(Some(LONG_EPISODE_SECONDS));
                app.set_position(Some(POSITION_SECONDS));
                app.set_tracks(long_tracks());
            }
            _ => {
                app.set_duration(Some(EPISODE_SECONDS));
                app.set_position(Some(POSITION_SECONDS));
                app.set_tracks(japanese_tracks());
            }
        }
        match self {
            Self::Paused | Self::PausedNoDuration | Self::PausedLong => {
                press(app, &[Action::Confirm]);
            }
            Self::PausedInfo => press(app, &[Action::Confirm, Action::ToggleInfo]),
            Self::Info => press(app, &[Action::ToggleInfo]),
            Self::PausedIdle => {
                press(app, &[Action::Confirm, Action::ToggleInfo]);
                let _ = app.tick(IDLE_HIDE);
            }
        }
    }
}

/// The only episode of `LONG_SERIES`, below `folder`.
fn long_titled_video(folder: &Path) -> Video {
    let path = folder.join(LONG_SERIES).join(format!("{LONG_TITLE}.mkv"));
    Video::new(folder, path, 1_400_000_000)
}

fn track(kind: TrackKind, language: &str, title: Option<&str>) -> Track {
    Track {
        id: 1,
        kind,
        lang: Some(language.to_owned()),
        title: title.map(str::to_owned),
        codec: None,
        channels: None,
        default: false,
        forced: false,
        external: false,
        hearing_impaired: false,
    }
}

/// FLAC 2.0 audio tagged `audio_language` and `eng` subtitles titled `subtitle_title`.
fn tracks_playing(rule: Rule, audio_language: &str, subtitle_title: &str) -> TracksPlaying {
    TracksPlaying {
        rule,
        audio: Some(Track {
            codec: Some("flac".to_owned()),
            channels: Some(2),
            ..track(TrackKind::Audio, audio_language, None)
        }),
        sub: Some(track(TrackKind::Sub, "eng", Some(subtitle_title))),
    }
}

/// 002's Japanese example: `jpn` FLAC 2.0 audio and `eng` subtitles titled `Full Subtitles`.
fn japanese_tracks() -> TracksPlaying {
    tracks_playing(Rule::Japanese, "jpn", "Full Subtitles")
}

fn long_tracks() -> TracksPlaying {
    tracks_playing(Rule::Defaults, LONG_AUDIO_LANGUAGE, LONG_SUBTITLE_TITLE)
}

/// `state` drawn from `library` at `profile`, and the `App` that drove it.
pub fn draw(state: OsdState, library: &TestLibrary, profile: &Profile) -> (AppWindow, App) {
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = screens::browse(&mut app, profile, |app| state.drive(app, library));
    (window, app)
}

/// What the playback overlays show of a state, as its `App` reports it.
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    paused: bool,
    osd_visible: bool,
    info_visible: bool,
    heading: Heading,
    chips: Chips,
    position: String,
    remaining: Option<String>,
}

fn shown(app: &App) -> Shown {
    let scrubber = app.scrubber();
    Shown {
        paused: app.paused(),
        osd_visible: app.osd_visible(),
        info_visible: app.info_visible(),
        heading: app.heading(),
        chips: app.chips(),
        position: scrubber.position,
        remaining: scrubber.remaining,
    }
}

fn heading(series: &str, title: &str) -> Heading {
    Heading {
        series: Some(series.to_owned()),
        title: Some(title.to_owned()),
    }
}

fn chips(audio: &str, subtitles: &str) -> Chips {
    Chips {
        audio: Some(audio.to_owned()),
        subtitles: Some(subtitles.to_owned()),
    }
}

#[test]
fn osd_states_match_the_spec_table() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let paused = Shown {
        paused: true,
        osd_visible: true,
        info_visible: false,
        heading: heading(FRIEREN, FRIEREN_FIRST_EPISODE),
        chips: chips("Japanese", "English · Full Subtitles"),
        position: "0:30".to_owned(),
        remaining: Some("−23:30".to_owned()),
    };
    let spec_table = [
        ("paused", paused.clone()),
        (
            "paused-info",
            Shown {
                info_visible: true,
                ..paused.clone()
            },
        ),
        (
            "info",
            Shown {
                paused: false,
                osd_visible: false,
                info_visible: true,
                ..paused.clone()
            },
        ),
        (
            "paused-no-duration",
            Shown {
                chips: Chips::default(),
                remaining: None,
                ..paused.clone()
            },
        ),
        (
            "paused-long",
            Shown {
                heading: heading(LONG_SERIES, LONG_TITLE),
                chips: chips(
                    LONG_AUDIO_LANGUAGE,
                    &format!("English · {LONG_SUBTITLE_TITLE}"),
                ),
                position: "0:00:30".to_owned(),
                remaining: Some("−1:23:15".to_owned()),
                ..paused.clone()
            },
        ),
        (
            "paused-idle",
            Shown {
                osd_visible: false,
                info_visible: true,
                ..paused.clone()
            },
        ),
    ];
    assert_eq!(
        OsdState::ALL.map(OsdState::name),
        spec_table.each_ref().map(|(name, _)| *name)
    );

    for (state, (name, expected)) in OsdState::ALL.into_iter().zip(spec_table) {
        let (_, app) = draw(state, &library, tv_1080);
        assert_eq!(shown(&app), expected, "the {name} state at tv-1080");
    }
}

#[test]
fn osd_states_draw_at_every_profile() {
    let library = screens::test_library();
    let output = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ui-playback");
    for profile in PROFILES {
        for state in OsdState::ALL {
            let (window, app) = draw(state, &library, profile);
            let image = harness::snapshot(&window);
            let at = format!("the {} state at {}", state.name(), profile.name);

            assert_eq!(
                (image.width(), image.height()),
                (profile.width, profile.height),
                "{at}"
            );
            assert!(window.get_playing(), "{at} shows the browse screen");
            assert_eq!(
                (window.get_osd_visible(), window.get_info_visible()),
                (app.osd_visible(), app.info_visible()),
                "{at}"
            );
            let path = output
                .join(profile.name)
                .join(format!("{}.png", state.name()));
            reference::write_png(&image, &path);
        }
    }
}

/// The tap areas of the paused OSD's Back button and paused glyph.
const OSD_TOUCH_AREAS: [&str; 2] = ["BackButton::touch", "PausedGlyph::touch"];

/// The visible nodes of `tree` whose name ends with `suffix`.
fn visible_named<'a>(tree: &'a ElementTree, suffix: &'a str) -> Vec<&'a Node> {
    tree.named(suffix).filter(|node| node.visible).collect()
}

/// The one visible node of `tree` whose name ends with `suffix`; `at` names the render.
fn only_visible<'a>(tree: &'a ElementTree, suffix: &'a str, at: &str) -> &'a Node {
    let nodes = visible_named(tree, suffix);
    assert_eq!(nodes.len(), 1, "{at} shows one {suffix}: {nodes:#?}");
    nodes[0]
}

fn centre(rect: Rect) -> (f32, f32) {
    (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
}

fn same_point((x, y): (f32, f32), (other_x, other_y): (f32, f32)) -> bool {
    (x - other_x).abs() < TOLERANCE && (y - other_y).abs() < TOLERANCE
}

#[test]
fn ut8_the_back_button_and_paused_glyph_are_touch_targets() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, _) = draw(OsdState::Paused, &library, profile);
        let tree = ElementTree::read(&window);
        let at = format!("the paused state at {}", profile.name);

        for name in OSD_TOUCH_AREAS {
            let touch = only_visible(&tree, name, &at);
            assert!(touch.taps, "{at}: {touch:?}");
            let drawn = &tree.nodes[touch.parent.expect("a touch area has a parent")];
            assert!(
                same_point(centre(touch.rect), centre(drawn.rect)),
                "{at}: {name} is not centred on what it covers, {drawn:?}: {touch:?}"
            );
        }
        let small: Vec<_> = check_layout(&tree, &[], &[], FocusGrowth::NO_SHADOW)
            .into_iter()
            .filter(|violation| violation.check == Check::TouchTarget)
            .filter(|violation| {
                OSD_TOUCH_AREAS
                    .iter()
                    .any(|name| violation.elements.iter().any(|element| element == name))
            })
            .collect();
        assert!(small.is_empty(), "{at}: {small:#?}");
    }
}

#[test]
fn the_back_button_sits_at_the_overlay_inset_and_the_glyph_at_the_centre() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, _) = draw(OsdState::Paused, &library, profile);
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let at = format!("the paused state at {}", profile.name);
        let screen = tree.nodes.first().expect("the tree has a root").rect;

        let back = only_visible(&tree, "::back-button", &at).rect;
        let inset = theme.get_overlay_inset();
        assert!(
            (back.x - inset).abs() < TOLERANCE
                && (back.y - inset).abs() < TOLERANCE
                && (back.height - theme.get_back_height()).abs() < TOLERANCE,
            "{at}: the Back button is at {back:?}, not {inset} px in and {} px tall",
            theme.get_back_height()
        );
        let glyph = only_visible(&tree, "::paused-glyph", &at).rect;
        let size = theme.get_paused_glyph_size();
        assert!(
            same_point(centre(glyph), centre(screen))
                && (glyph.width - size).abs() < TOLERANCE
                && (glyph.height - size).abs() < TOLERANCE,
            "{at}: the paused glyph is at {glyph:?}, not {size} px across in the centre of {screen:?}"
        );
    }
}

#[test]
fn the_back_button_and_paused_glyph_show_only_with_the_paused_osd() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    for state in OsdState::ALL {
        let (window, app) = draw(state, &library, tv_1080);
        let tree = ElementTree::read(&window);

        for name in OSD_TOUCH_AREAS {
            assert_eq!(
                visible_named(&tree, name).len(),
                usize::from(app.osd_visible()),
                "{name} in the {} state at tv-1080",
                state.name()
            );
        }
    }
}

/// How often each of the playback layer's tap callbacks ran.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Taps {
    video: u32,
    paused_glyph: u32,
    back: u32,
}

/// Taps `window` at `position`, in logical pixels, and counts the callbacks the tap runs.
fn taps_at(window: &AppWindow, position: LogicalPosition) -> Taps {
    let taps = Rc::new(Cell::new(Taps::default()));
    let counted = |count: fn(&mut Taps)| {
        let taps = Rc::clone(&taps);
        move || {
            let mut counts = taps.get();
            count(&mut counts);
            taps.set(counts);
        }
    };
    window.on_tap_video(counted(|taps| taps.video += 1));
    window.on_tap_paused_glyph(counted(|taps| taps.paused_glyph += 1));
    window.on_back_clicked(counted(|taps| taps.back += 1));
    let button = PointerEventButton::Left;
    for event in [
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
        WindowEvent::PointerExited,
    ] {
        window.window().dispatch_event(event);
    }
    taps.get()
}

#[test]
fn a_tap_on_the_paused_glyph_or_the_back_button_never_reaches_the_video() {
    let library = screens::test_library();
    for profile_name in ["deck-lcd", "tv-1080"] {
        let (window, _) = draw(OsdState::Paused, &library, profile(profile_name).unwrap());
        let tree = ElementTree::read(&window);
        let at = format!("the paused state at {profile_name}");
        let centre_of = |suffix| {
            let (x, y) = centre(only_visible(&tree, suffix, &at).rect);
            LogicalPosition::new(x, y)
        };
        let inset = window.global::<Theme>().get_overlay_inset();

        assert_eq!(
            taps_at(&window, centre_of("::paused-glyph")),
            Taps {
                paused_glyph: 1,
                ..Taps::default()
            },
            "{at}: the glyph"
        );
        assert_eq!(
            taps_at(&window, centre_of("::back-button")),
            Taps {
                back: 1,
                ..Taps::default()
            },
            "{at}: the Back button"
        );
        assert_eq!(
            taps_at(&window, LogicalPosition::new(inset / 2.0, inset / 2.0)),
            Taps {
                video: 1,
                ..Taps::default()
            },
            "{at}: the video beside the Back button"
        );
    }
}
