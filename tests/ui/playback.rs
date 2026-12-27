//! The playback overlays of `specs/006-playback-overlays.md`, drawn through the testable core over
//! the video stand-in: `Theme.video-bars` bars and the picture in `Theme.background`.

use std::cell::{Cell, RefCell};
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::time::Duration;

use shuriken::app::osd::{self, Chips, Heading};
use shuriken::app::{Action, App, frame};
use shuriken::diag::{self, PlaybackStats};
use shuriken::library::Video;
use shuriken::tracks::{Rule, Track, TrackKind, TracksPlaying};
use shuriken::ui::{self, AppWindow, Theme};
use slint::platform::WindowEvent;
use slint::{Color, ComponentHandle, LogicalPosition, Rgba8Pixel};
use xtask::profiles::{PROFILES, Profile, profile};

use crate::harness;
use crate::layout::{
    Check, FocusGrowth, TOLERANCE, assert_layout, check_layout, contains, intersect, near,
    same_rect,
};
use crate::reference::{self, assert_matches_reference};
use crate::screens::{self, TestLibrary, press, select_series};
use crate::tree::{ElementTree, Node, Rect};

pub(crate) const FRIEREN: &str = "葬送のフリーレン";
const FRIEREN_FIRST_EPISODE: &str = "葬送のフリーレン 第01話 冒険の終わり";

pub(crate) const EPISODE_SECONDS: f64 = 1440.0;
const LONG_EPISODE_SECONDS: f64 = 5025.0;
pub(crate) const POSITION_SECONDS: f64 = 30.0;

/// How long the paused OSD shows without input before it hides (FR-15).
const IDLE_HIDE: Duration = Duration::from_secs(300);

/// The levels the volume states start at, one `Action::VolumeDown` above the level they show.
const VOLUME_BEFORE_PLAYING_PRESS: u32 = 75;
const VOLUME_BEFORE_PAUSED_PRESS: u32 = 5;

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
/// and steps", and the playing OSD and volume states of `specs/012-natural-controls.md`, States).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OsdState {
    Paused,
    PausedInfo,
    Info,
    PausedNoDuration,
    PausedLong,
    PausedIdle,
    PausedLetterbox,
    PausedInfoLetterbox,
    InfoLetterbox,
    PausedInfoFlat,
    PausedInfoScope,
    PausedInfoPillarbox,
    PlayingOsd,
    PlayingOsdInfo,
    Volume,
    VolumePaused,
    VolumeScope,
}

impl OsdState {
    /// Every state, in the order of the specs' tables.
    pub(crate) const ALL: [Self; 17] = [
        Self::Paused,
        Self::PausedInfo,
        Self::Info,
        Self::PausedNoDuration,
        Self::PausedLong,
        Self::PausedIdle,
        Self::PausedLetterbox,
        Self::PausedInfoLetterbox,
        Self::InfoLetterbox,
        Self::PausedInfoFlat,
        Self::PausedInfoScope,
        Self::PausedInfoPillarbox,
        Self::PlayingOsd,
        Self::PlayingOsdInfo,
        Self::Volume,
        Self::VolumePaused,
        Self::VolumeScope,
    ];

    /// The state's name in the spec's table, such as `paused-no-duration`.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Paused => "paused",
            Self::PausedInfo => "paused-info",
            Self::Info => "info",
            Self::PausedNoDuration => "paused-no-duration",
            Self::PausedLong => "paused-long",
            Self::PausedIdle => "paused-idle",
            Self::PausedLetterbox => "paused-letterbox",
            Self::PausedInfoLetterbox => "paused-info-letterbox",
            Self::InfoLetterbox => "info-letterbox",
            Self::PausedInfoFlat => "paused-info-flat",
            Self::PausedInfoScope => "paused-info-scope",
            Self::PausedInfoPillarbox => "paused-info-pillarbox",
            Self::PlayingOsd => "playing-osd",
            Self::PlayingOsdInfo => "playing-osd-info",
            Self::Volume => "volume",
            Self::VolumePaused => "volume-paused",
            Self::VolumeScope => "volume-scope",
        }
    }

    /// The picture's width over its height; `None` where the picture fills the window.
    fn aspect(self) -> Option<f64> {
        match self {
            Self::PausedLetterbox | Self::PausedInfoLetterbox | Self::InfoLetterbox => {
                Some(16.0 / 9.0)
            }
            Self::PausedInfoFlat => Some(1.85),
            Self::PausedInfoScope | Self::VolumeScope => Some(2.39),
            Self::PausedInfoPillarbox => Some(4.0 / 3.0),
            _ => None,
        }
    }

    /// Brings `app`, made for `library` and not yet scanned, into this state at `profile`.
    fn drive(self, app: &mut App, library: &TestLibrary, profile: &Profile) {
        if self == Self::PausedLong {
            let long_titled = long_titled_video(library);
            app.finish_scan([library.videos.clone(), vec![long_titled]].concat());
            select_series(app, LONG_SERIES);
        } else {
            app.finish_scan(library.videos.clone());
            select_series(app, FRIEREN);
        }
        press(app, &[Action::Confirm, Action::Confirm]);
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
            Self::Paused | Self::PausedNoDuration | Self::PausedLong | Self::PausedLetterbox => {
                press(app, &[Action::Confirm, Action::Confirm]);
            }
            Self::PausedInfo
            | Self::PausedInfoLetterbox
            | Self::PausedInfoFlat
            | Self::PausedInfoScope
            | Self::PausedInfoPillarbox => {
                press(app, &[Action::Confirm, Action::Confirm, Action::ToggleInfo]);
            }
            Self::Info | Self::InfoLetterbox => press(app, &[Action::ToggleInfo]),
            Self::PausedIdle => {
                press(app, &[Action::Confirm, Action::Confirm, Action::ToggleInfo]);
                let _ = app.tick(IDLE_HIDE);
            }
            Self::PlayingOsd => press(app, &[Action::Confirm]),
            Self::PlayingOsdInfo => press(app, &[Action::Confirm, Action::ToggleInfo]),
            Self::Volume => {
                app.set_volume(VOLUME_BEFORE_PLAYING_PRESS);
                press(app, &[Action::VolumeDown]);
            }
            Self::VolumePaused | Self::VolumeScope => {
                app.set_volume(VOLUME_BEFORE_PAUSED_PRESS);
                press(app, &[Action::Confirm, Action::Confirm, Action::VolumeDown]);
            }
        }
        if let Some(aspect) = self.aspect() {
            app.set_picture(Some(picture_margins(profile, aspect)));
        }
    }
}

/// The only episode of `LONG_SERIES`, in the anime folder of `library`.
fn long_titled_video(library: &TestLibrary) -> Video {
    library.anime_video(&format!("{LONG_SERIES}/{LONG_TITLE}.mkv"), 1_400_000_000)
}

#[test]
fn the_long_titled_episode_lies_in_the_anime_folder() {
    let library = screens::test_library_with_a_shelf();

    screens::assert_in_the_shelf(&library, &long_titled_video(&library));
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
        subs: Vec::new(),
    }
}

/// 002's Japanese example: `jpn` FLAC 2.0 audio and `eng` subtitles titled `Full Subtitles`.
pub(crate) fn japanese_tracks() -> TracksPlaying {
    tracks_playing(Rule::Japanese, "jpn", "Full Subtitles")
}

fn long_tracks() -> TracksPlaying {
    tracks_playing(Rule::Defaults, LONG_AUDIO_LANGUAGE, LONG_SUBTITLE_TITLE)
}

/// The info panel's rows for the file `app` plays, with fixed measurements: those of the info
/// panel's mockup.
fn info_rows(app: &App) -> Vec<(&'static str, String)> {
    let stats = PlaybackStats {
        codec: Some("hevc".to_owned()),
        width: Some(1920),
        height: Some(1080),
        pixfmt: Some("p010".to_owned()),
        hwdec: Some("vaapi".to_owned()),
        fps: Some(23.976),
        dropped_vo: Some(0),
        dropped_decoder: Some(0),
        ..PlaybackStats::default()
    };
    let file_name = app.playing().map_or("", |video| video.name.as_str());
    diag::info_rows(file_name, "wayland", &stats, Some(6.0), app.tracks())
}

/// `state` drawn from `library` at `profile`, and the `App` that drove it.
pub(crate) fn draw(state: OsdState, library: &TestLibrary, profile: &Profile) -> (AppWindow, App) {
    draw_with_picture(state, library, profile, None)
}

/// `state` drawn as `draw` does, with `picture`, when given, as the place mpv reports for the
/// picture instead of the state's own.
fn draw_with_picture(
    state: OsdState,
    library: &TestLibrary,
    profile: &Profile,
    picture: Option<frame::Margins>,
) -> (AppWindow, App) {
    draw_then(state, library, profile, |app| {
        if let Some(picture) = picture {
            app.set_picture(Some(picture));
        }
    })
}

/// `state` drawn as `draw` does, once `then` has acted on its `App`.
fn draw_then(
    state: OsdState,
    library: &TestLibrary,
    profile: &Profile,
    then: impl FnOnce(&mut App),
) -> (AppWindow, App) {
    draw_driven(library, profile, |app| {
        state.drive(app, library, profile);
        then(app);
    })
}

/// The window of an `App` made for `library` at `profile`, once `drive` has acted on the `App`,
/// with the video stand-in on and the info panel's rows filled in, and that `App`.
pub(crate) fn draw_driven(
    library: &TestLibrary,
    profile: &Profile,
    drive: impl FnOnce(&mut App),
) -> (AppWindow, App) {
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = screens::browse(&mut app, profile, drive);
    window.set_video_stand_in(true);
    ui::show_info_rows(&window, &info_rows(&app));
    (window, app)
}

/// What the playback overlays show of a state, as its `App` reports it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "debt: an enum of overlay phases, once App reports one in place of its flags"
)]
#[derive(Debug, Clone, PartialEq)]
struct Shown {
    paused: bool,
    paused_osd_visible: bool,
    osd_visible: bool,
    info_visible: bool,
    heading: Heading,
    chips: Chips,
    position: String,
    remaining: Option<String>,
    volume_pill: Option<String>,
}

fn shown(app: &App) -> Shown {
    let scrubber = app.scrubber();
    Shown {
        paused: app.paused(),
        paused_osd_visible: app.paused_osd_visible(),
        osd_visible: app.osd_visible(),
        info_visible: app.info_visible(),
        heading: app.heading(),
        chips: app.chips(),
        position: scrubber.position,
        remaining: scrubber.remaining,
        volume_pill: app.volume_pill(),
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
#[expect(
    clippy::too_many_lines,
    reason = "walks the spec's state table row by row"
)]
fn osd_states_match_the_spec_table() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let paused = Shown {
        paused: true,
        paused_osd_visible: true,
        osd_visible: true,
        info_visible: false,
        heading: heading(FRIEREN, FRIEREN_FIRST_EPISODE),
        chips: chips("Japanese", "English · Full Subtitles"),
        position: "0:30".to_owned(),
        remaining: Some("−23:30".to_owned()),
        volume_pill: None,
    };
    let paused_info = Shown {
        info_visible: true,
        ..paused.clone()
    };
    let info = Shown {
        paused: false,
        paused_osd_visible: false,
        osd_visible: false,
        info_visible: true,
        ..paused.clone()
    };
    let playing_osd = Shown {
        paused: false,
        paused_osd_visible: false,
        ..paused.clone()
    };
    let volume_paused = Shown {
        volume_pill: Some("0 %".to_owned()),
        ..paused.clone()
    };
    let spec_table = [
        ("paused", paused.clone()),
        ("paused-info", paused_info.clone()),
        ("info", info.clone()),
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
                paused_osd_visible: false,
                osd_visible: false,
                info_visible: true,
                ..paused.clone()
            },
        ),
        ("paused-letterbox", paused),
        ("paused-info-letterbox", paused_info.clone()),
        ("info-letterbox", info.clone()),
        ("paused-info-flat", paused_info.clone()),
        ("paused-info-scope", paused_info.clone()),
        ("paused-info-pillarbox", paused_info),
        ("playing-osd", playing_osd.clone()),
        (
            "playing-osd-info",
            Shown {
                info_visible: true,
                ..playing_osd
            },
        ),
        (
            "volume",
            Shown {
                info_visible: false,
                volume_pill: Some("70 %".to_owned()),
                ..info
            },
        ),
        ("volume-paused", volume_paused.clone()),
        ("volume-scope", volume_paused),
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
fn each_state_draws_its_picture_at_the_aspect_the_spec_table_gives() {
    let deck_lcd = profile("deck-lcd").unwrap();
    let library = screens::test_library();
    let window = f64::from(deck_lcd.width) / f64::from(deck_lcd.height);
    let aspects = [
        (OsdState::Paused, window),
        (OsdState::PausedInfo, window),
        (OsdState::Info, window),
        (OsdState::PausedNoDuration, window),
        (OsdState::PausedLong, window),
        (OsdState::PausedIdle, window),
        (OsdState::PausedLetterbox, 16.0 / 9.0),
        (OsdState::PausedInfoLetterbox, 16.0 / 9.0),
        (OsdState::InfoLetterbox, 16.0 / 9.0),
        (OsdState::PausedInfoFlat, 1.85),
        (OsdState::PausedInfoScope, 2.39),
        (OsdState::PausedInfoPillarbox, 4.0 / 3.0),
        (OsdState::PlayingOsd, window),
        (OsdState::PlayingOsdInfo, window),
        (OsdState::Volume, window),
        (OsdState::VolumePaused, window),
        (OsdState::VolumeScope, 2.39),
    ];
    assert_eq!(aspects.map(|(state, _)| state), OsdState::ALL);

    for (state, aspect) in aspects {
        let (_, app) = draw(state, &library, deck_lcd);
        let drawn = picture_aspect(&app);
        assert!(
            (drawn - aspect).abs() < 0.01,
            "the {} state at deck-lcd draws a {drawn} picture, not {aspect}: {:?}",
            state.name(),
            app.picture()
        );
    }
}

/// The width over the height of the picture `app` reports.
pub(crate) fn picture_aspect(app: &App) -> f64 {
    let picture = app.picture();
    f64::from(picture.right - picture.left) / f64::from(picture.bottom - picture.top)
}

/// The texts `app` hands the playback overlays that must fit whole where they show
/// (`specs/006-playback-overlays.md` and `specs/012-natural-controls.md`, Fit rules): "Back", the
/// hint glyphs and labels, both scrubber times, every info label and the volume pill's level.
pub(crate) fn must_fit_of(app: &App) -> Vec<String> {
    let mut texts = Vec::new();
    if app.paused_osd_visible() {
        texts.push("Back".to_owned());
    }
    if app.osd_visible() {
        let scrubber = app.scrubber();
        texts.push(scrubber.position);
        texts.extend(scrubber.remaining);
    }
    texts.extend(
        app.osd_hints()
            .iter()
            .flat_map(|hint| [hint.glyph, hint.label])
            .map(String::from),
    );
    if app.info_visible() {
        texts.extend(
            info_rows(app)
                .into_iter()
                .map(|(label, _)| label.to_owned()),
        );
    }
    texts.extend(app.volume_pill());
    texts
}

/// Runs every layout check on `window`, drawn at `profile` as the state `name`, with `must_fit`
/// as the texts that must fit whole, and compares the render with its recorded pixel hash.
pub(crate) fn check_drawn(window: &AppWindow, profile: &Profile, name: &str, must_fit: &[String]) {
    let image = harness::snapshot(window);
    harness::assert_no_size_limits(window, profile, name);
    let tree = ElementTree::read(window);

    let must_fit: Vec<_> = must_fit.iter().map(String::as_str).collect();
    assert_layout(&tree, profile, name, &must_fit, &[], FocusGrowth::NO_SHADOW);
    assert_matches_reference(&image, profile, name);
}

/// Draws `state` at every profile, runs every layout check with the fit rules of
/// `specs/006-playback-overlays.md`, and compares the render with its recorded pixel hash (UT-6).
fn check_state(state: OsdState) {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = draw(state, &library, profile);
        check_drawn(&window, profile, state.name(), &must_fit_of(&app));
    }
}

#[test]
fn ut6_paused() {
    check_state(OsdState::Paused);
}

#[test]
fn ut6_paused_info() {
    check_state(OsdState::PausedInfo);
}

#[test]
fn ut6_info() {
    check_state(OsdState::Info);
}

#[test]
fn ut6_paused_no_duration() {
    check_state(OsdState::PausedNoDuration);
}

#[test]
fn ut6_paused_long() {
    check_state(OsdState::PausedLong);
}

#[test]
fn ut6_paused_idle() {
    check_state(OsdState::PausedIdle);
}

#[test]
fn ut6_paused_letterbox() {
    check_state(OsdState::PausedLetterbox);
}

#[test]
fn ut6_paused_info_letterbox() {
    check_state(OsdState::PausedInfoLetterbox);
}

#[test]
fn ut6_info_letterbox() {
    check_state(OsdState::InfoLetterbox);
}

#[test]
fn ut6_paused_info_flat() {
    check_state(OsdState::PausedInfoFlat);
}

#[test]
fn ut6_paused_info_scope() {
    check_state(OsdState::PausedInfoScope);
}

#[test]
fn ut6_paused_info_pillarbox() {
    check_state(OsdState::PausedInfoPillarbox);
}

#[test]
fn ut15_playing_osd() {
    check_state(OsdState::PlayingOsd);
}

#[test]
fn ut15_playing_osd_info() {
    check_state(OsdState::PlayingOsdInfo);
}

#[test]
fn ut15_volume() {
    check_state(OsdState::Volume);
}

#[test]
fn ut15_volume_paused() {
    check_state(OsdState::VolumePaused);
}

#[test]
fn ut15_volume_scope() {
    check_state(OsdState::VolumeScope);
}

#[test]
fn the_must_fit_texts_are_those_each_state_shows() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    let osd = |times: &[&'static str], hints: &[&'static str]| -> Vec<&'static str> {
        ["Back"].iter().chain(times).chain(hints).copied().collect()
    };
    let playing_osd = |hints: &[&'static str]| -> Vec<&'static str> {
        ["0:30", "−23:30"].iter().chain(hints).copied().collect()
    };
    let info: Vec<_> = INFO_ROWS.map(|(label, _)| label).to_vec();
    let times = ["0:30", "−23:30"];
    let paused_info = [osd(&times, &OSD_HINT_TEXTS_WITH_INFO), info.clone()].concat();
    let volume_paused = [osd(&times, &OSD_HINT_TEXTS), vec!["0 %"]].concat();
    let expected = [
        (OsdState::Paused, osd(&times, &OSD_HINT_TEXTS)),
        (OsdState::PausedInfo, paused_info.clone()),
        (OsdState::Info, info.clone()),
        (OsdState::PausedNoDuration, osd(&["0:30"], &OSD_HINT_TEXTS)),
        (
            OsdState::PausedLong,
            osd(&["0:00:30", "−1:23:15"], &OSD_HINT_TEXTS),
        ),
        (OsdState::PausedIdle, info.clone()),
        (OsdState::PausedLetterbox, osd(&times, &OSD_HINT_TEXTS)),
        (OsdState::PausedInfoLetterbox, paused_info.clone()),
        (OsdState::InfoLetterbox, info.clone()),
        (OsdState::PausedInfoFlat, paused_info.clone()),
        (OsdState::PausedInfoScope, paused_info.clone()),
        (OsdState::PausedInfoPillarbox, paused_info),
        (OsdState::PlayingOsd, playing_osd(&PLAYING_HINT_TEXTS)),
        (
            OsdState::PlayingOsdInfo,
            [playing_osd(&PLAYING_HINT_TEXTS_WITH_INFO), info].concat(),
        ),
        (OsdState::Volume, vec!["70 %"]),
        (OsdState::VolumePaused, volume_paused.clone()),
        (OsdState::VolumeScope, volume_paused),
    ];

    for (state, texts) in expected {
        let (_, app) = draw(state, &library, tv_1080);
        assert_eq!(must_fit_of(&app), texts, "the {} state", state.name());
    }
}

/// The tap areas of the paused OSD's Back button and paused glyph.
const OSD_TOUCH_AREAS: [&str; 2] = ["BackButton::touch", "PausedGlyph::touch"];

/// The tap area that covers the bottom panel.
const BOTTOM_PANEL_TOUCH_AREA: &str = "BottomPanel::touch";

/// The visible nodes of `tree` whose name ends with `suffix`.
pub(crate) fn visible_named<'a>(tree: &'a ElementTree, suffix: &'a str) -> Vec<&'a Node> {
    tree.named(suffix).filter(|node| node.visible).collect()
}

/// The one visible node of `tree` whose name ends with `suffix`; `at` names the render.
pub(crate) fn only_visible<'a>(tree: &'a ElementTree, suffix: &'a str, at: &str) -> &'a Node {
    let nodes = visible_named(tree, suffix);
    assert_eq!(nodes.len(), 1, "{at} shows one {suffix}: {nodes:#?}");
    nodes[0]
}

pub(crate) fn centre(rect: Rect) -> (f32, f32) {
    (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0)
}

pub(crate) fn right(rect: Rect) -> f32 {
    rect.x + rect.width
}

pub(crate) fn bottom(rect: Rect) -> f32 {
    rect.y + rect.height
}

pub(crate) fn same_point((x, y): (f32, f32), (other_x, other_y): (f32, f32)) -> bool {
    near(x, other_x) && near(y, other_y)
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
            near(back.x, inset)
                && near(back.y, inset)
                && near(back.height, theme.get_back_height()),
            "{at}: the Back button is at {back:?}, not {inset} px in and {} px tall",
            theme.get_back_height()
        );
        let glyph = only_visible(&tree, "::paused-glyph", &at).rect;
        let size = theme.get_paused_glyph_size();
        assert!(
            same_point(centre(glyph), centre(screen))
                && near(glyph.width, size)
                && near(glyph.height, size),
            "{at}: the paused glyph is at {glyph:?}, not {size} px across in the centre of {screen:?}"
        );
    }
}

/// A picture's margins as mpv reports them for a window of 1000 by 1000, which `App` scales to
/// the window of each profile.
fn square_window_margins(top: i64, bottom: i64, left: i64, right: i64) -> frame::Margins {
    frame::Margins {
        width: 1000,
        height: 1000,
        top,
        bottom,
        left,
        right,
    }
}

/// The overlays of the frame as `tree` lays them out for the overlays `app` shows. The Back button
/// and the bottom panel are laid out while hidden; the info panel exists only while it shows.
#[derive(Debug)]
pub(crate) struct LaidOutOverlays {
    back: Rect,
    bottom_panel: Rect,
    info_panel: Option<Rect>,
}

impl LaidOutOverlays {
    /// `at` names the render.
    pub(crate) fn read(tree: &ElementTree, app: &App, at: &str) -> Self {
        let only_laid_out = |suffix| {
            let nodes: Vec<_> = tree.named(suffix).collect();
            assert_eq!(nodes.len(), 1, "{at} lays out one {suffix}: {nodes:#?}");
            nodes[0].rect
        };
        let info_panel = app
            .info_visible()
            .then(|| only_visible(tree, "::info-panel", at).rect);
        Self {
            back: only_laid_out("::back-button"),
            bottom_panel: only_laid_out("::bottom-panel"),
            info_panel,
        }
    }

    /// Every overlay of the frame, with the name a failure message gives it.
    pub(crate) fn all(&self) -> Vec<(&'static str, Rect)> {
        let mut overlays = vec![
            ("the Back button", self.back),
            ("the bottom panel", self.bottom_panel),
        ];
        overlays.extend(self.info_panel.map(|rect| ("the info panel", rect)));
        overlays
    }
}

/// Asserts that the Back button, the bottom panel and the info panel, where it shows, sit where
/// `places` puts them.
fn assert_overlays_at_places(overlays: &LaidOutOverlays, places: &frame::Places, at: &str) {
    let back = overlays.back;
    assert!(
        near(back.x, places.back_x) && near(back.y, places.back_y),
        "{at}: the Back button is at {back:?}, not at {places:?}"
    );
    if let Some(info) = overlays.info_panel {
        assert!(
            near(right(info), places.info_right) && near(info.y, places.info_top),
            "{at}: the info panel is at {info:?}, not at {places:?}"
        );
    }
    let panel = overlays.bottom_panel;
    assert!(
        near(panel.x, places.panel_left)
            && near(right(panel), places.panel_right)
            && near(bottom(panel), places.panel_bottom),
        "{at}: the bottom panel is at {panel:?}, not at {places:?}"
    );
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "debt: a named helper that rounds f32 lengths to whole i64 pixels and clamps them"
)]
fn the_overlays_sit_where_the_core_places_them_for_the_picture() {
    let library = screens::test_library();
    let letterbox = square_window_margins(100, 250, 0, 0);
    let pillarbox = square_window_margins(0, 0, 150, 150);
    for profile in PROFILES {
        for (name, margins) in [("letterbox", letterbox), ("pillarbox", pillarbox)] {
            let (window, app) =
                draw_with_picture(OsdState::PausedInfo, &library, profile, Some(margins));
            let tree = ElementTree::read(&window);
            let inset = window.global::<Theme>().get_overlay_inset();
            let at = format!(
                "the paused-info state with a {name} picture at {}",
                profile.name
            );
            let places = app.overlay_places();
            assert_overlays_at_places(&LaidOutOverlays::read(&tree, &app, &at), &places, &at);

            if name == "letterbox" {
                assert!(
                    places.back_y < inset && near(places.info_top, inset),
                    "{at}: only the Back button leaves the overlay inset: {places:?}"
                );
            } else {
                assert!(
                    places.back_x > inset
                        && places.panel_left > inset
                        && places.info_right < window.get_overlay_sizes().window_width - inset
                        && places.panel_right < window.get_overlay_sizes().window_width - inset,
                    "{at}: the overlays do not sit inside the picture's sides: {places:?}"
                );
            }
        }
    }

    let tv_1080 = profile("tv-1080").unwrap();
    let portrait = picture_margins(tv_1080, 1.0 / 2.0);
    let (window, app) = draw_with_picture(OsdState::PausedInfo, &library, tv_1080, Some(portrait));
    let tree = ElementTree::read(&window);
    let at = "the paused-info state with a 1:2 portrait picture at tv-1080";
    let places = app.overlay_places();
    let overlays = LaidOutOverlays::read(&tree, &app, at);
    assert_overlays_at_places(&overlays, &places, at);
    assert!(
        !near(places.info_right, places.panel_right),
        "{at}: the info panel's right edge is not cleared apart from the bottom panel's: \
         {places:?}"
    );
    let screen = tree.nodes.first().expect("the tree has a root").rect;
    let picture = logical_picture(portrait, tv_1080, screen);
    let info = overlays.info_panel.expect("the info panel shows");
    let picture_inset = window.global::<Theme>().get_picture_inset();
    assert!(
        (info.x - right(picture)).abs() >= picture_inset - TOLERANCE,
        "{at}: the info panel's left edge, at {}, lies less than {picture_inset} px from the \
         picture's right edge at {}",
        info.x,
        right(picture)
    );

    let sizes = window.get_overlay_sizes();
    let units = |length: f32| (length * 1000.0 / sizes.window_width).round() as i64;
    let back_right = sizes.overlay_inset + sizes.back_width;
    let left = units(back_right - sizes.picture_inset / 2.0);
    let too_narrow_for_the_hints = units(sizes.hints_width / 2.0);
    let beside_back = square_window_margins(0, 0, left, 1000 - left - too_narrow_for_the_hints);
    let (window, app) =
        draw_with_picture(OsdState::PausedInfo, &library, tv_1080, Some(beside_back));
    let tree = ElementTree::read(&window);
    let at = "the paused-info state with a narrow picture beside the Back button at tv-1080";
    let places = app.overlay_places();
    assert!(
        !near(places.back_x, places.panel_left),
        "{at}: the Back button's left edge is not cleared apart from the bottom panel's: \
         {places:?}"
    );
    assert_overlays_at_places(&LaidOutOverlays::read(&tree, &app, at), &places, at);
}

/// The margins mpv reports for a picture of `aspect`, its width over its height, centred in the
/// window of `profile` and as large as the window allows.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "debt: `f64::from` on the profile's u32 sizes, and a named helper that rounds to whole i64 pixels"
)]
pub(crate) fn picture_margins(profile: &Profile, aspect: f64) -> frame::Margins {
    let (width, height) = (i64::from(profile.width), i64::from(profile.height));
    let (picture_width, picture_height) = if aspect >= width as f64 / height as f64 {
        (width, (width as f64 / aspect).round() as i64)
    } else {
        ((height as f64 * aspect).round() as i64, height)
    };
    let (left, top) = ((width - picture_width) / 2, (height - picture_height) / 2);
    frame::Margins {
        width,
        height,
        top,
        bottom: height - picture_height - top,
        left,
        right: width - picture_width - left,
    }
}

fn rgb(pixel: Rgba8Pixel) -> (u8, u8, u8) {
    (pixel.r, pixel.g, pixel.b)
}

fn colour_rgb(colour: Color) -> (u8, u8, u8) {
    let colour = colour.to_argb_u8();
    (colour.red, colour.green, colour.blue)
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "debt: `usize::try_from` with the error handled"
)]
fn the_stand_in_draws_black_bars_beside_the_picture() {
    let library = screens::test_library();
    let deck_lcd = profile("deck-lcd").unwrap();
    let wide = f64::from(deck_lcd.width) / f64::from(deck_lcd.height);
    let (width, height) = (deck_lcd.width as usize, deck_lcd.height as usize);
    for (name, aspect) in [("16:9", 16.0 / 9.0), ("4:3", 4.0 / 3.0)] {
        let margins = picture_margins(deck_lcd, aspect);
        let (window, _) = draw_with_picture(OsdState::Info, &library, deck_lcd, Some(margins));
        let image = harness::snapshot(&window);
        let theme = window.global::<Theme>();
        let bars = colour_rgb(theme.get_video_bars());
        let picture = colour_rgb(theme.get_background());
        assert_ne!(bars, picture, "the bars and the picture are told apart");
        let at = format!("the info state with a {name} picture at deck-lcd");
        let drawn = |column: usize, row: usize| rgb(image.as_slice()[row * width + column]);

        if aspect > wide {
            let (above, below) = (margins.top as usize, margins.bottom as usize);
            assert!(above > 0, "{at}: a {name} picture leaves a bar above it");
            for (row, wanted) in [
                (0, bars),
                (above - 1, bars),
                (above, picture),
                (height - below - 1, picture),
                (height - below, bars),
                (height - 1, bars),
            ] {
                assert_eq!(
                    drawn(width / 2, row),
                    wanted,
                    "{at}: row {row} of the middle column"
                );
            }
            assert_eq!(drawn(0, height / 2), picture, "{at}: left edge");
            assert_eq!(drawn(width - 1, height / 2), picture, "{at}: right edge");
        } else {
            let (before, after) = (margins.left as usize, margins.right as usize);
            assert!(before > 0, "{at}: a {name} picture leaves a bar beside it");
            for (column, wanted) in [
                (0, bars),
                (before - 1, bars),
                (before, picture),
                (width - after - 1, picture),
                (width - after, bars),
                (width - 1, bars),
            ] {
                assert_eq!(
                    drawn(column, height / 2),
                    wanted,
                    "{at}: column {column} of the middle row"
                );
            }
            assert_eq!(drawn(width / 2, 0), picture, "{at}: top edge");
            assert_eq!(drawn(width / 2, height - 1), picture, "{at}: bottom edge");
        }
    }
}

#[test]
fn the_stand_in_stays_off_unless_a_test_turns_it_on() {
    let library = screens::test_library();
    let deck_lcd = profile("deck-lcd").unwrap();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = screens::browse(&mut app, deck_lcd, |app| {
        OsdState::Info.drive(app, &library, deck_lcd);
        app.set_picture(Some(picture_margins(deck_lcd, 16.0 / 9.0)));
    });
    let image = harness::snapshot(&window);
    let background = colour_rgb(window.global::<Theme>().get_background());
    assert!(
        !window.get_video_stand_in() && rgb(image.as_slice()[0]) == background,
        "AppWindow draws the bars beside the picture without being asked to"
    );
}

/// Where the picture of `state` lies in the window of `profile`, in logical pixels, as the
/// margins mpv reports for it give; `window` where the state has no picture of its own.
fn picture_of(state: OsdState, profile: &Profile, window: Rect) -> Rect {
    let Some(aspect) = state.aspect() else {
        return window;
    };
    logical_picture(picture_margins(profile, aspect), profile, window)
}

/// Where the picture of `margins`, reported in the physical pixels of `profile`, lies in `window`,
/// in logical pixels.
#[expect(
    clippy::cast_precision_loss,
    reason = "debt: a named helper that turns i64 pixels into f32 lengths and says how it rounds"
)]
fn logical_picture(margins: frame::Margins, profile: &Profile, window: Rect) -> Rect {
    let logical = |physical: i64| physical as f32 / profile.scale();
    Rect {
        x: logical(margins.left),
        y: logical(margins.top),
        width: window.width - logical(margins.left + margins.right),
        height: window.height - logical(margins.top + margins.bottom),
    }
}

/// Asserts that no top or bottom edge of an overlay lies less than `picture_inset` from the
/// picture's top or bottom edge, and no left or right edge less than that from the picture's left
/// or right edge, unless the picture's edge is the window's (FR-21).
fn assert_clear_of_picture_edges(
    overlays: &[(&str, Rect)],
    picture: Rect,
    window: Rect,
    picture_inset: f32,
    at: &str,
) {
    let by_picture = |picture_edge: f32, window_edge: f32| {
        (!near(picture_edge, window_edge)).then_some(picture_edge)
    };
    let picture_rows = [
        by_picture(picture.y, window.y),
        by_picture(bottom(picture), bottom(window)),
    ];
    let picture_columns = [
        by_picture(picture.x, window.x),
        by_picture(right(picture), right(window)),
    ];
    for &(name, rect) in overlays {
        let rows = [rect.y, bottom(rect)].into_iter().zip(["top", "bottom"]);
        let columns = [rect.x, right(rect)].into_iter().zip(["left", "right"]);
        for (edges, picture_edges) in [(rows, picture_rows), (columns, picture_columns)] {
            for (edge, side) in edges {
                for picture_edge in picture_edges.into_iter().flatten() {
                    assert!(
                        (edge - picture_edge).abs() >= picture_inset - TOLERANCE,
                        "{at}: the {side} edge of {name}, at {edge}, lies less than {picture_inset} \
                         px from the picture's edge at {picture_edge}: {rect:?}, picture {picture:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn ut10_the_overlays_sit_on_the_overlay_frame() {
    let library = screens::test_library();
    for profile in PROFILES {
        for state in OsdState::ALL {
            let (window, app) = draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let theme = window.global::<Theme>();
            let (overlay_inset, picture_inset) =
                (theme.get_overlay_inset(), theme.get_picture_inset());
            let at = format!("the {} state at {}", state.name(), profile.name);
            let screen = tree.nodes.first().expect("the tree has a root").rect;
            let picture = picture_of(state, profile, screen);
            let drawn_picture = only_visible(&tree, "::stand-in-picture", &at).rect;
            assert!(
                same_rect(drawn_picture, picture),
                "{at}: the stand-in draws the picture at {drawn_picture:?}, not at {picture:?}"
            );

            let overlays = LaidOutOverlays::read(&tree, &app, &at);
            assert_overlays_at_places(&overlays, &app.overlay_places(), &at);
            assert_clear_of_picture_edges(&overlays.all(), picture, screen, picture_inset, &at);

            match state {
                OsdState::PausedLetterbox
                | OsdState::PausedInfoLetterbox
                | OsdState::InfoLetterbox
                | OsdState::PausedInfoFlat => {
                    let frame_top = (picture.y + picture_inset).max(overlay_inset);
                    assert!(
                        near(overlays.back.y, frame_top),
                        "{at}: the Back button's top is at {}, not at the frame's top, {frame_top}",
                        overlays.back.y
                    );
                }
                OsdState::PausedInfoScope => {
                    let info = overlays.info_panel.expect("the state shows the info panel");
                    let stacks = info.height + theme.get_info_gap() + overlays.bottom_panel.height;
                    let fit = stacks <= picture.height - 2.0 * picture_inset;
                    let frame_bottom = if fit {
                        bottom(picture) - picture_inset
                    } else {
                        bottom(screen) - overlay_inset
                    };
                    let panel_bottom = bottom(overlays.bottom_panel);
                    assert!(
                        near(panel_bottom, frame_bottom),
                        "{at}: the bottom panel's bottom is at {panel_bottom}, not at the frame's \
                         bottom, {frame_bottom}, for stacks {stacks} px tall"
                    );
                }
                OsdState::PausedInfoPillarbox => {
                    let gap = overlays.back.x - picture.x;
                    assert!(
                        near(gap, picture_inset),
                        "{at}: the Back button's left is {gap} px right of the picture's, not \
                         {picture_inset}"
                    );
                }
                _ => {}
            }
        }
    }
}

#[test]
fn the_back_button_and_paused_glyph_show_with_the_paused_osd_and_the_bottom_panel_with_either_osd()
{
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    for state in OsdState::ALL {
        let (window, app) = draw(state, &library, tv_1080);
        let tree = ElementTree::read(&window);

        for name in OSD_TOUCH_AREAS {
            assert_eq!(
                visible_named(&tree, name).len(),
                usize::from(app.paused_osd_visible()),
                "{name} in the {} state at tv-1080",
                state.name()
            );
        }
        assert_eq!(
            visible_named(&tree, BOTTOM_PANEL_TOUCH_AREA).len(),
            usize::from(app.osd_visible()),
            "{BOTTOM_PANEL_TOUCH_AREA} in the {} state at tv-1080",
            state.name()
        );
    }
}

/// How often each of the playback layer's tap callbacks ran.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Taps {
    pub video: u32,
    pub paused_glyph: u32,
    pub back: u32,
    pub bottom_panel: u32,
    pub skip_hint: u32,
}

/// How often each tap, press, move and release callback of `AppWindow` ran: the playback layer's
/// taps, and the browse screen's taps and drags.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct PointerCallbacks {
    playback_taps: Taps,
    tap_season: u32,
    tap_series_name: u32,
    home_press: u32,
    home_move: u32,
    home_release: u32,
    grid_press: u32,
    grid_move: u32,
    grid_release: u32,
}

/// Counts each tap, press, move and release callback of `window` that runs from now on.
fn count_pointer_callbacks(window: &AppWindow) -> Rc<Cell<PointerCallbacks>> {
    let callbacks = Rc::new(Cell::new(PointerCallbacks::default()));
    let counted = |count: fn(&mut PointerCallbacks)| {
        let callbacks = Rc::clone(&callbacks);
        move || {
            let mut counts = callbacks.get();
            count(&mut counts);
            callbacks.set(counts);
        }
    };
    window.on_tap_video(counted(|counts| counts.playback_taps.video += 1));
    window.on_tap_paused_glyph(counted(|counts| counts.playback_taps.paused_glyph += 1));
    window.on_back_clicked(counted(|counts| counts.playback_taps.back += 1));
    window.on_tap_bottom_panel(counted(|counts| counts.playback_taps.bottom_panel += 1));
    window.on_tap_skip_hint(counted(|counts| counts.playback_taps.skip_hint += 1));
    let tap_season = counted(|counts| counts.tap_season += 1);
    window.on_tap_season(move |_| tap_season());
    window.on_tap_series_name(counted(|counts| counts.tap_series_name += 1));
    let home_press = counted(|counts| counts.home_press += 1);
    window.on_home_press(move |_, _, _, _, _, _| home_press());
    let home_move = counted(|counts| counts.home_move += 1);
    window.on_home_move(move |_, _| home_move());
    window.on_home_release(counted(|counts| counts.home_release += 1));
    let grid_press = counted(|counts| counts.grid_press += 1);
    window.on_grid_press(move |_, _| grid_press());
    let grid_move = counted(|counts| counts.grid_move += 1);
    window.on_grid_move(move |_, _| grid_move());
    window.on_grid_release(counted(|counts| counts.grid_release += 1));
    callbacks
}

/// Taps `window` at `position`, in logical pixels, and counts the playback layer's tap callbacks
/// the tap runs.
pub(crate) fn taps_at(window: &AppWindow, position: LogicalPosition) -> Taps {
    let callbacks = count_pointer_callbacks(window);
    harness::tap(window, position);
    callbacks.get().playback_taps
}

/// The centre of the one visible node of `tree` whose name ends with `suffix`, as a position to
/// dispatch a pointer event at; `at` names the render.
fn centre_of(tree: &ElementTree, suffix: &str, at: &str) -> LogicalPosition {
    let (x, y) = centre(only_visible(tree, suffix, at).rect);
    LogicalPosition::new(x, y)
}

#[test]
fn a_tap_on_the_paused_glyph_or_the_back_button_never_reaches_the_video() {
    let library = screens::test_library();
    for profile_name in ["deck-lcd", "tv-1080"] {
        let (window, _) = draw(OsdState::Paused, &library, profile(profile_name).unwrap());
        let tree = ElementTree::read(&window);
        let at = format!("the paused state at {profile_name}");
        let inset = window.global::<Theme>().get_overlay_inset();

        assert_eq!(
            taps_at(&window, centre_of(&tree, "::paused-glyph", &at)),
            Taps {
                paused_glyph: 1,
                ..Taps::default()
            },
            "{at}: the glyph"
        );
        assert_eq!(
            taps_at(&window, centre_of(&tree, "::back-button", &at)),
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

#[test]
fn pointer_motion_over_the_paused_osd_runs_no_callback() {
    let library = screens::test_library();
    for profile_name in ["deck-lcd", "tv-1080"] {
        let (window, _) = draw(OsdState::Paused, &library, profile(profile_name).unwrap());
        let tree = ElementTree::read(&window);
        let at = format!("the paused state at {profile_name}");
        let inset = window.global::<Theme>().get_overlay_inset();
        let callbacks = count_pointer_callbacks(&window);

        for position in [
            centre_of(&tree, "::paused-glyph", &at),
            centre_of(&tree, "::back-button", &at),
            centre_of(&tree, "::bottom-panel", &at),
            LogicalPosition::new(inset / 2.0, inset / 2.0),
        ] {
            window
                .window()
                .dispatch_event(WindowEvent::PointerMoved { position });
        }
        window.window().dispatch_event(WindowEvent::PointerExited);

        assert_eq!(callbacks.get(), PointerCallbacks::default(), "{at}");
    }
}

/// The one visible text node of `tree` that draws `text`; `at` names the render.
fn drawing<'a>(tree: &'a ElementTree, text: &str, at: &str) -> &'a Node {
    let nodes: Vec<_> = tree
        .nodes
        .iter()
        .filter(|node| node.visible && node.text.as_deref() == Some(text))
        .collect();
    assert_eq!(nodes.len(), 1, "{at} draws {text:?} once: {nodes:#?}");
    nodes[0]
}

#[test]
fn the_bottom_panel_shows_the_heading_and_both_chips() {
    let library = screens::test_library();
    let (window, _) = draw(OsdState::Paused, &library, profile("tv-1080").unwrap());
    let tree = ElementTree::read(&window);
    let theme = window.global::<Theme>();
    let at = "the paused state at tv-1080";
    let screen = tree.nodes.first().expect("the tree has a root").rect;
    let inset = theme.get_overlay_inset();
    let padding_x = theme.get_panel_padding_x();

    let panel = only_visible(&tree, "::bottom-panel", at).rect;
    assert!(
        near(panel.x, inset)
            && near(right(panel), screen.width - inset)
            && near(bottom(panel), screen.height - inset),
        "{at}: the bottom panel is at {panel:?}, not {inset} px in from the sides and bottom of \
         {screen:?}"
    );
    let series = only_visible(&tree, "Heading::series-line", at);
    let title = only_visible(&tree, "Heading::title-line", at);
    assert_eq!(
        (series.text.as_deref(), title.text.as_deref()),
        (Some(FRIEREN), Some(FRIEREN_FIRST_EPISODE)),
        "{at}"
    );
    assert!(
        near(series.rect.x, panel.x + padding_x)
            && near(title.rect.x, panel.x + padding_x)
            && bottom(series.rect) <= title.rect.y + TOLERANCE,
        "{at}: the series line {series:?} is not over the title {title:?} at the panel's padding"
    );

    let audio = only_visible(&tree, "::audio-track", at).rect;
    let subtitles = only_visible(&tree, "::subtitle-track", at).rect;
    for (chip, text) in [(audio, "Japanese"), (subtitles, "English · Full Subtitles")] {
        let label = drawing(&tree, text, at).rect;
        assert!(
            contains(chip, label)
                && near(chip.height, theme.get_chip_height())
                && near(bottom(chip), bottom(title.rect)),
            "{at}: the chip {chip:?} does not hold {text:?} at {label:?}, {} px tall, level \
             with the title's bottom {}",
            theme.get_chip_height(),
            bottom(title.rect)
        );
    }
    assert!(
        near(right(title.rect) + theme.get_heading_chips_gap(), audio.x)
            && near(right(audio) + theme.get_chip_gap(), subtitles.x)
            && near(right(subtitles), right(panel) - padding_x),
        "{at}: the heading ends at {}, the chips are at {audio:?} and {subtitles:?}, not right of \
         it and ending at the panel's padding",
        right(title.rect)
    );
    let shown = [
        FRIEREN,
        FRIEREN_FIRST_EPISODE,
        "Japanese",
        "English · Full Subtitles",
    ];
    let violations = check_layout(&tree, &shown, &[], FocusGrowth::NO_SHADOW);
    assert!(violations.is_empty(), "{at}: {violations:#?}");
}

#[test]
fn the_bottom_panel_elides_the_heading_and_caps_each_chip_at_a_third_of_its_width() {
    let library = screens::test_library();
    for profile_name in ["deck-lcd", "tv-1080"] {
        let (window, _) = draw(
            OsdState::PausedLong,
            &library,
            profile(profile_name).unwrap(),
        );
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let at = format!("the paused-long state at {profile_name}");

        let panel = only_visible(&tree, "::bottom-panel", &at).rect;
        let third = (panel.width - 2.0 * theme.get_panel_padding_x()) / 3.0;
        let heading_end = [
            only_visible(&tree, "Heading::series-line", &at),
            only_visible(&tree, "Heading::title-line", &at),
        ]
        .map(|line| {
            let natural = line.natural_size.expect("a heading line is a text");
            assert!(
                natural.width > line.rect.width,
                "{at}: {line:?} is not elided"
            );
            right(line.rect)
        });
        let audio = only_visible(&tree, "::audio-track", &at).rect;
        for name in ["::audio-track", "::subtitle-track"] {
            let chip = only_visible(&tree, name, &at);
            assert!(
                near(chip.rect.width, third),
                "{at}: {name} is {} px wide, not a third of the panel's inner width, {third} px",
                chip.rect.width
            );
            let label = chip
                .children
                .iter()
                .map(|&child| &tree.nodes[child])
                .find(|child| child.text.is_some())
                .expect("a chip holds a text");
            let natural = label.natural_size.expect("a chip's label is a text");
            assert!(
                natural.width > label.rect.width,
                "{at}: {label:?} is not elided"
            );
        }
        assert!(
            heading_end
                .iter()
                .all(|&end| near(end + theme.get_heading_chips_gap(), audio.x)),
            "{at}: the heading ends at {heading_end:?}, not where the chips leave room, before \
             {audio:?}"
        );
        let violations = check_layout(&tree, &[], &[], FocusGrowth::NO_SHADOW);
        assert!(violations.is_empty(), "{at}: {violations:#?}");
    }
}

/// The visible nodes of `tree` inside `container` whose name ends with `suffix`.
pub(crate) fn visible_within<'a>(
    tree: &'a ElementTree,
    container: &Node,
    suffix: &'a str,
) -> Vec<&'a Node> {
    tree.named(suffix)
        .filter(|node| node.visible)
        .filter(|node| {
            tree.ancestors(node)
                .any(|ancestor| std::ptr::eq(ancestor, container))
        })
        .collect()
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "debt: a named helper that turns a count or index into f32 and says how it rounds"
)]
fn each_chip_holds_its_chip_icon_whole() {
    let library = screens::test_library();
    let chips = [
        ("::audio-track", "::speaker-icon", "::subtitles-icon"),
        ("::subtitle-track", "::subtitles-icon", "::speaker-icon"),
    ];
    for state in [OsdState::Paused, OsdState::PausedLong] {
        for profile in PROFILES {
            let (window, _) = draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let image = harness::snapshot(&window);
            let theme = window.global::<Theme>();
            let scale = profile.scale();
            let size = theme.get_chip_icon_size();
            let padding = theme.get_chip_padding_x();
            let gap = theme.get_icon_gap();
            let state_at = format!("the {} state at {}", state.name(), profile.name);
            let panel = only_visible(&tree, "::bottom-panel", &state_at).rect;
            let third = (panel.width - 2.0 * theme.get_panel_padding_x()) / 3.0;

            for (chip_name, icon_name, other_icon_name) in chips {
                let at = format!("{chip_name} of {state_at}");
                let chip = only_visible(&tree, chip_name, &at);
                let icons = visible_within(&tree, chip, icon_name);
                assert_eq!(icons.len(), 1, "{at} holds one {icon_name}: {icons:#?}");
                assert!(
                    visible_within(&tree, chip, other_icon_name).is_empty(),
                    "{at} holds a {other_icon_name} too"
                );
                let icon = icons[0].rect;
                let labels = texts_within(&tree, chip);
                assert_eq!(labels.len(), 1, "{at} holds one text: {labels:#?}");
                let label = labels[0];
                let natural = label.natural_size.expect("a chip's label is a text").width;
                assert!(
                    near(icon.width, size)
                        && near(icon.height, size)
                        && near(icon.x, chip.rect.x + padding)
                        && near(centre(icon).1, centre(chip.rect).1)
                        && near(label.rect.x, right(icon) + gap)
                        && near(right(label.rect), right(chip.rect) - padding)
                        && near(
                            chip.rect.width,
                            (2.0 * padding + size + gap + natural).min(third)
                        ),
                    "{at}: the icon {icon:?} and the text {:?} are not a {size} px icon, {gap} px \
                     of gap and the text, between {padding} px of padding, in {:?}, at most \
                     {third} px wide",
                    label.rect,
                    chip.rect
                );

                let before_text = Rect {
                    width: label.rect.x - chip.rect.x,
                    ..chip.rect
                };
                let (columns, rows) = lit_bounds(&image, scale, before_text)
                    .unwrap_or_else(|| panic!("{at}: nothing is drawn before the text"));
                let drawn_span =
                    |bounds: &RangeInclusive<usize>| (*bounds.end() + 1 - *bounds.start()) as f32;
                assert!(
                    *columns.start() as f32 >= icon.x * scale - 1.0
                        && (*columns.end() + 1) as f32 <= right(icon) * scale + 1.0
                        && *rows.start() as f32 >= icon.y * scale - 1.0
                        && (*rows.end() + 1) as f32 <= bottom(icon) * scale + 1.0
                        && drawn_span(&columns) >= icon.width * scale / 2.0
                        && drawn_span(&rows) >= icon.height * scale / 2.0,
                    "{at}: the icon {icon:?} is drawn over pixel columns {columns:?} and rows \
                     {rows:?} at scale {scale}, not whole inside it"
                );
            }
        }
    }
}

#[test]
fn the_bottom_panel_leaves_out_an_empty_series_line() {
    let library = screens::test_library();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let window = screens::browse(&mut app, profile("tv-1080").unwrap(), |app| {
        let movie = library.folder.join("Movie.mkv");
        app.finish_scan(vec![Video::new(&library.folder, movie, 1_400_000_000)]);
        press(
            app,
            &[
                Action::Confirm,
                Action::Confirm,
                Action::Confirm,
                Action::Confirm,
            ],
        );
    });
    assert_eq!(
        app.heading(),
        Heading {
            series: None,
            title: Some("Movie".to_owned()),
        }
    );
    let tree = ElementTree::read(&window);
    let at = "a paused movie at tv-1080";

    assert!(
        visible_named(&tree, "Heading::series-line").is_empty(),
        "{at}: {tree:#?}"
    );
    let panel = only_visible(&tree, "::bottom-panel", at).rect;
    let title = only_visible(&tree, "Heading::title-line", at);
    assert_eq!(title.text.as_deref(), Some("Movie"), "{at}");
    let padding_y = window.global::<Theme>().get_panel_padding_y();
    assert!(
        near(title.rect.y, panel.y + padding_y),
        "{at}: the title {title:?} is not at the top of {panel:?}"
    );
}

#[test]
fn the_bottom_panel_shows_no_chips_before_the_tracks_are_known() {
    let library = screens::test_library();
    let (window, _) = draw(
        OsdState::PausedNoDuration,
        &library,
        profile("tv-1080").unwrap(),
    );
    let tree = ElementTree::read(&window);
    let at = "the paused-no-duration state at tv-1080";

    for name in ["::audio-track", "::subtitle-track"] {
        assert!(visible_named(&tree, name).is_empty(), "{at}: {name}");
    }
    let panel = only_visible(&tree, "::bottom-panel", at).rect;
    let title = only_visible(&tree, "Heading::title-line", at).rect;
    let padding_x = window.global::<Theme>().get_panel_padding_x();
    assert!(
        near(right(title), right(panel) - padding_x),
        "{at}: the title {title:?} does not take the panel's whole inner width, {panel:?}"
    );
}

#[test]
fn a_tap_on_the_bottom_panel_never_reaches_the_video() {
    let library = screens::test_library();
    for profile_name in ["deck-lcd", "tv-1080"] {
        let (window, _) = draw(OsdState::Paused, &library, profile(profile_name).unwrap());
        let tree = ElementTree::read(&window);
        let at = format!("the paused state at {profile_name}");

        for name in ["::bottom-panel", "::audio-track", "Heading::title-line"] {
            assert_eq!(
                taps_at(&window, centre_of(&tree, name, &at)),
                Taps {
                    bottom_panel: 1,
                    ..Taps::default()
                },
                "{at}: {name}"
            );
        }
    }
}

#[test]
fn a_tap_where_the_hidden_bottom_panel_lies_reaches_the_video() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    for state in [OsdState::Info, OsdState::PausedIdle] {
        let (window, _) = draw(state, &library, tv_1080);
        let tree = ElementTree::read(&window);
        let panel = tree
            .named("::bottom-panel")
            .next()
            .expect("the bottom panel is present while hidden");
        assert!(!panel.visible, "{panel:?}");
        let (x, y) = centre(panel.rect);

        assert_eq!(
            taps_at(&window, LogicalPosition::new(x, y)),
            Taps {
                video: 1,
                ..Taps::default()
            },
            "the {} state at tv-1080",
            state.name()
        );
    }
}

/// The bottom panel's hints of FR-9 while the info panel is hidden, each glyph before its label.
const OSD_HINT_TEXTS: [&str; 10] = [
    "A", "Resume", "◀ ▶", "10 s", "▲ ▼", "60 s", "Y", "Info", "B", "Back",
];

/// The bottom panel's hints of FR-9 while the info panel shows, each glyph before its label.
const OSD_HINT_TEXTS_WITH_INFO: [&str; 10] = [
    "A", "Resume", "◀ ▶", "10 s", "▲ ▼", "60 s", "Y", "Hide", "B", "Back",
];

/// The playing OSD's hints, `specs/012-natural-controls.md` FR-5, while the info panel is hidden.
const PLAYING_HINT_TEXTS: [&str; 10] = [
    "A", "Pause", "◀ ▶", "10 s", "▲ ▼", "60 s", "Y", "Info", "B", "Hide",
];

/// The playing OSD's hints, `specs/012-natural-controls.md` FR-5, while the info panel shows.
const PLAYING_HINT_TEXTS_WITH_INFO: [&str; 10] = [
    "A", "Pause", "◀ ▶", "10 s", "▲ ▼", "60 s", "Y", "Hide", "B", "Hide",
];

/// The visible texts drawn inside `container`, in the order of the tree.
pub(crate) fn texts_within<'a>(tree: &'a ElementTree, container: &Node) -> Vec<&'a Node> {
    tree.nodes
        .iter()
        .filter(|node| node.visible && node.text.is_some())
        .filter(|node| {
            tree.ancestors(node)
                .any(|ancestor| std::ptr::eq(ancestor, container))
        })
        .collect()
}

pub(crate) fn text_of(node: &Node) -> &str {
    node.text.as_deref().unwrap_or_default()
}

/// The width the scrubber gives each of its times: that of the text it measures them by.
fn time_width(tree: &ElementTree) -> f32 {
    tree.named("Scrubber::widest-time")
        .next()
        .and_then(|widest| widest.natural_size)
        .expect("the scrubber measures its times by a text")
        .width
}

#[test]
#[expect(
    clippy::cast_possible_truncation,
    reason = "debt: a named helper that narrows f64 to f32 and says how it rounds"
)]
#[expect(
    clippy::too_many_lines,
    reason = "debt: split the panel's time, title and hint checks into tests of their own"
)]
fn the_bottom_panel_shows_both_times_and_the_hints() {
    let library = screens::test_library();
    let (window, _) = draw(OsdState::Paused, &library, profile("tv-1080").unwrap());
    let tree = ElementTree::read(&window);
    let theme = window.global::<Theme>();
    let at = "the paused state at tv-1080";
    let padding_x = theme.get_panel_padding_x();
    let line_gap = theme.get_panel_line_gap();
    let scrubber_gap = theme.get_scrubber_gap();

    let panel = only_visible(&tree, "::bottom-panel", at).rect;
    let title = only_visible(&tree, "Heading::title-line", at).rect;
    let scrubber = only_visible(&tree, "BottomPanel::scrubber", at).rect;
    let hint_bar = only_visible(&tree, "BottomPanel::hint-bar", at);
    assert!(
        near(scrubber.y, bottom(title) + line_gap)
            && near(hint_bar.rect.y, bottom(scrubber) + line_gap)
            && near(
                bottom(hint_bar.rect),
                bottom(panel) - theme.get_panel_padding_y()
            ),
        "{at}: the title ends at {}, the scrubber is at {scrubber:?} and the hints at {:?}, not a \
         line gap apart down to the padding of {panel:?}",
        bottom(title),
        hint_bar.rect
    );

    let position = only_visible(&tree, "Scrubber::position-time", at);
    let remaining = only_visible(&tree, "Scrubber::remaining-time", at);
    assert_eq!(
        (text_of(position), text_of(remaining)),
        ("0:30", "−23:30"),
        "{at}"
    );
    let width = time_width(&tree);
    assert!(
        near(position.rect.width, width)
            && near(remaining.rect.width, width)
            && near(position.rect.x, panel.x + padding_x)
            && near(right(remaining.rect), right(panel) - padding_x),
        "{at}: the times are at {:?} and {:?}, not {width} px wide at either end of the padding \
         of {panel:?}",
        position.rect,
        remaining.rect
    );
    let rail_area = only_visible(&tree, "Scrubber::rail-area", at).rect;
    let rail = only_visible(&tree, "Scrubber::rail", at).rect;
    let fill = only_visible(&tree, "Scrubber::rail-fill", at).rect;
    let knob = only_visible(&tree, "Scrubber::knob", at).rect;
    assert!(
        near(rail_area.x, right(position.rect) + scrubber_gap)
            && near(right(rail_area) + scrubber_gap, remaining.rect.x)
            && near(rail.x, rail_area.x)
            && near(rail.width, rail_area.width)
            && near(rail.height, theme.get_rail_height())
            && near(centre(rail).1, centre(knob).1),
        "{at}: the rail {rail:?} does not span {rail_area:?} between the times, level with the \
         knob {knob:?}"
    );
    let progress = (POSITION_SECONDS / EPISODE_SECONDS) as f32;
    assert!(
        near(
            knob.x,
            rail_area.x + progress * (rail_area.width - knob.width)
        ) && near(knob.width, theme.get_knob_size())
            && near(fill.x, rail.x)
            && near(right(fill), centre(knob).0),
        "{at}: the knob {knob:?} and the fill {fill:?} are not at {progress} of {rail_area:?}"
    );

    let hints = texts_within(&tree, hint_bar);
    assert_eq!(
        hints.iter().map(|node| text_of(node)).collect::<Vec<_>>(),
        OSD_HINT_TEXTS,
        "{at}"
    );
    assert!(
        near(hints[0].rect.x, panel.x + padding_x),
        "{at}: the hints start at {:?}, not at the padding of {panel:?}",
        hints[0].rect
    );
    let mut shown = vec!["0:30", "−23:30"];
    shown.extend(OSD_HINT_TEXTS);
    let violations = check_layout(&tree, &shown, &[], FocusGrowth::NO_SHADOW);
    assert!(violations.is_empty(), "{at}: {violations:#?}");
}

#[test]
fn the_bottom_panels_hints_label_y_hide_while_the_info_panel_shows() {
    let library = screens::test_library();
    let (window, _) = draw(OsdState::PausedInfo, &library, profile("tv-1080").unwrap());
    let tree = ElementTree::read(&window);
    let at = "the paused-info state at tv-1080";

    let hints = texts_within(&tree, only_visible(&tree, "BottomPanel::hint-bar", at));
    let texts: Vec<_> = hints.iter().map(|node| text_of(node)).collect();
    assert_eq!(texts, OSD_HINT_TEXTS_WITH_INFO, "{at}");
}

#[test]
fn the_playing_osd_draws_its_hints_without_back_or_glyph() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    for (state, hints) in [
        (OsdState::PlayingOsd, osd::PLAYING_HINTS),
        (OsdState::PlayingOsdInfo, osd::PLAYING_HINTS_WITH_INFO),
    ] {
        let (window, _) = draw(state, &library, tv_1080);
        let tree = ElementTree::read(&window);
        let at = format!("the {} state at tv-1080", state.name());

        let hint_bar = only_visible(&tree, "BottomPanel::hint-bar", &at);
        let texts: Vec<_> = texts_within(&tree, hint_bar)
            .into_iter()
            .map(text_of)
            .collect();
        let expected: Vec<_> = hints
            .iter()
            .flat_map(|hint| [hint.glyph, hint.label])
            .collect();
        assert_eq!(texts, expected, "{at}");
        for name in ["::back-button", "::paused-glyph"] {
            assert!(visible_named(&tree, name).is_empty(), "{at} shows {name}");
        }
    }
}

#[test]
fn the_bottom_panels_hint_labels_are_text_on_overlay() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let (window, _) = draw(OsdState::Paused, &library, tv_1080);
    let tree = ElementTree::read(&window);
    let image = harness::snapshot(&window);
    let at = "the paused state at tv-1080";
    let text_on_overlay = window.global::<Theme>().get_text_on_overlay();

    let hints = texts_within(&tree, only_visible(&tree, "BottomPanel::hint-bar", at));
    for label in hints.into_iter().skip(1).step_by(2) {
        assert_drawn_in(&image, tv_1080.scale(), label, text_on_overlay, at);
    }
}

/// Panics unless the brightest pixel of `image`, drawn at `scale`, behind the text node `text` is
/// `colour`, within 2 per channel; `at` names the render.
fn assert_drawn_in(image: &reference::Image, scale: f32, text: &Node, colour: Color, at: &str) {
    let brightest = brightest_pixel(image, scale, text.rect);
    assert!(
        is_colour(brightest, colour),
        "{at}: {:?} is drawn in {brightest:?} at its brightest, not {:?}",
        text_of(text),
        colour.to_argb_u8()
    );
}

/// Whether `pixel` is `colour`, within 2 per channel.
pub(crate) fn is_colour(pixel: Rgba8Pixel, colour: Color) -> bool {
    let expected = colour.to_argb_u8();
    pixel.r.abs_diff(expected.red) <= 2
        && pixel.g.abs_diff(expected.green) <= 2
        && pixel.b.abs_diff(expected.blue) <= 2
}

/// The pixels of `image`, drawn at `scale`, inside `rect`, which is in logical pixels, each with
/// its column and row in the image's pixels.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "debt: a named helper that rounds a length down to a pixel index and clamps it at 0"
)]
pub(crate) fn pixels_within(
    image: &reference::Image,
    scale: f32,
    rect: Rect,
) -> impl Iterator<Item = (usize, usize, Rgba8Pixel)> {
    let width = image.width() as usize;
    let height = image.height() as usize;
    let rows =
        (rect.y * scale).floor() as usize..((bottom(rect) * scale).ceil() as usize).min(height);
    let columns =
        (rect.x * scale).floor() as usize..((right(rect) * scale).ceil() as usize).min(width);
    let pixels = image.as_slice();
    rows.flat_map(move |row| {
        columns
            .clone()
            .map(move |column| (column, row, pixels[row * width + column]))
    })
}

fn brightness(pixel: Rgba8Pixel) -> u32 {
    u32::from(pixel.r) + u32::from(pixel.g) + u32::from(pixel.b)
}

/// The brightest pixel of `image`, drawn at `scale`, inside `rect`, which is in logical pixels.
pub(crate) fn brightest_pixel(image: &reference::Image, scale: f32, rect: Rect) -> Rgba8Pixel {
    pixels_within(image, scale, rect)
        .map(|(_, _, pixel)| pixel)
        .max_by_key(|&pixel| brightness(pixel))
        .expect("the rect holds a pixel")
}

/// The darkest pixel of `image`, drawn at `scale`, inside `rect`, which is in logical pixels.
pub(crate) fn darkest_pixel(image: &reference::Image, scale: f32, rect: Rect) -> Rgba8Pixel {
    pixels_within(image, scale, rect)
        .map(|(_, _, pixel)| pixel)
        .min_by_key(|&pixel| brightness(pixel))
        .expect("the rect holds a pixel")
}

#[test]
fn the_scrubber_shows_the_position_alone_while_the_duration_is_unknown() {
    let library = screens::test_library();
    let (window, _) = draw(
        OsdState::PausedNoDuration,
        &library,
        profile("tv-1080").unwrap(),
    );
    let tree = ElementTree::read(&window);
    let at = "the paused-no-duration state at tv-1080";

    let position = only_visible(&tree, "Scrubber::position-time", at);
    assert_eq!(text_of(position), "0:30", "{at}");
    for name in [
        "Scrubber::rail-area",
        "Scrubber::rail",
        "Scrubber::rail-fill",
        "Scrubber::knob",
        "Scrubber::remaining-time",
    ] {
        assert!(visible_named(&tree, name).is_empty(), "{at}: {name}");
    }
}

#[test]
fn the_knob_stays_on_the_rail_at_the_start_and_the_end() {
    let library = screens::test_library();
    let (window, _) = draw(OsdState::Paused, &library, profile("tv-1080").unwrap());
    for (progress, place) in [(0.0, "the start"), (1.0, "the end")] {
        window.set_scrubber_progress(progress);
        let tree = ElementTree::read(&window);
        let at = format!("the paused state at tv-1080 with the knob at {place}");

        let rail_area = only_visible(&tree, "Scrubber::rail-area", &at).rect;
        let knob = only_visible(&tree, "Scrubber::knob", &at).rect;
        let fill = only_visible(&tree, "Scrubber::rail-fill", &at).rect;
        let end = if progress == 0.0 {
            near(knob.x, rail_area.x)
        } else {
            near(right(knob), right(rail_area))
        };
        assert!(
            end && contains(rail_area, knob) && near(right(fill), centre(knob).0),
            "{at}: the knob {knob:?} and the fill {fill:?} are not at {place} of {rail_area:?}"
        );
        let violations = check_layout(&tree, &[], &[], FocusGrowth::NO_SHADOW);
        assert!(violations.is_empty(), "{at}: {violations:#?}");
    }
}

#[test]
fn the_scrubber_times_keep_one_width_that_fits_every_time_up_to_9_59_59() {
    let library = screens::test_library();
    for profile_name in ["deck-lcd", "tv-1080"] {
        let (window, _) = draw(OsdState::Paused, &library, profile(profile_name).unwrap());
        let width = time_width(&ElementTree::read(&window));
        for (position, remaining) in [
            ("9:59:59", "−9:59:59"),
            ("4:44:44", "−4:44:44"),
            ("0:44:44", "−0:44:44"),
            ("0:40:00", "−0:40:00"),
        ] {
            window.set_scrubber_position(position.into());
            window.set_scrubber_remaining(remaining.into());
            let tree = ElementTree::read(&window);
            let at = format!("the paused state at {profile_name} at {position} and {remaining}");

            for name in ["Scrubber::position-time", "Scrubber::remaining-time"] {
                let time = only_visible(&tree, name, &at).rect;
                assert!(
                    near(time.width, width),
                    "{at}: {name} is {time:?}, not {width} px wide"
                );
            }
            let violations =
                check_layout(&tree, &[position, remaining], &[], FocusGrowth::NO_SHADOW);
            assert!(violations.is_empty(), "{at}: {violations:#?}");
        }
    }
}

/// Panics unless the subtitle position of `window` is the top of its bottom panel, shown or not,
/// in percent of the window's height rounded down; `at` names the render.
#[expect(
    clippy::cast_precision_loss,
    reason = "debt: a named helper that turns a count or index into f32 and says how it rounds"
)]
fn assert_subtitle_position_at_the_panel_top(window: &AppWindow, at: &str) {
    let tree = ElementTree::read(window);
    let screen = tree.nodes.first().expect("the tree has a root").rect;
    let panel = tree
        .named("::bottom-panel")
        .next()
        .expect("the bottom panel is present while hidden")
        .rect;
    let top = 100.0 * panel.y / screen.height;
    let position = window.get_subtitle_position() as f32;
    assert!(
        position <= top + TOLERANCE && top < position + 1.0,
        "{at}: the subtitle position is {position}, not the panel's top {top} % rounded down"
    );
}

#[test]
fn the_subtitle_position_is_the_bottom_panels_top_in_percent_of_the_window() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, _) = draw(OsdState::Paused, &library, profile);
        assert_subtitle_position_at_the_panel_top(
            &window,
            &format!("the paused state at {}", profile.name),
        );
    }
}

#[test]
fn the_subtitle_position_is_known_while_the_bottom_panel_is_hidden() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let (paused, _) = draw(OsdState::Paused, &library, tv_1080);
    let (playing, _) = draw(OsdState::Info, &library, tv_1080);
    assert!(!playing.get_osd_visible());

    assert_subtitle_position_at_the_panel_top(&paused, "the paused state at tv-1080");
    assert_subtitle_position_at_the_panel_top(&playing, "the info state at tv-1080");
    assert_eq!(
        playing.get_subtitle_position(),
        paused.get_subtitle_position()
    );
}

#[test]
fn the_window_reports_a_new_subtitle_position_by_the_next_frame() {
    let library = screens::test_library();
    let (window, _) = draw(OsdState::Paused, &library, profile("tv-1080").unwrap());
    let _ = harness::snapshot(&window);
    let with_series_line = window.get_subtitle_position();
    let reported = Rc::new(Cell::new(None));
    let reporter = Rc::clone(&reported);
    window.on_subtitle_position_changed(move |position| reporter.set(Some(position)));

    window.set_heading_series("".into());
    let _ = harness::snapshot(&window);

    let without_series_line = window.get_subtitle_position();
    assert!(
        without_series_line > with_series_line,
        "the panel without its series line is no lower: {without_series_line} after \
         {with_series_line}"
    );
    assert_eq!(reported.get(), Some(without_series_line));
}

/// The info rows `draw` writes for 葬送のフリーレン's first episode, in the order of
/// `specs/012-natural-controls.md` FR-9.
const INFO_ROWS: [(&str, &str); 9] = [
    ("Hardware decoding", "vaapi"),
    ("Video format", "hevc 1920x1080 p010"),
    ("Frame rate", "23.98 fps"),
    ("Audio", "Japanese · FLAC · 2.0"),
    ("Subtitles", "English · Full Subtitles"),
    ("Dropped frames", "0 (vo) 0 (decoder)"),
    ("CPU", "6.0%"),
    ("Display", "wayland"),
    ("File", "葬送のフリーレン 第01話 冒険の終わり.mkv"),
];

/// The visible label and value texts of the info rows of `tree`, row by row.
fn info_row_texts(tree: &ElementTree) -> Vec<(&Node, &Node)> {
    visible_named(tree, "InfoRowLine::label-text")
        .into_iter()
        .zip(visible_named(tree, "InfoRowLine::value-text"))
        .collect()
}

#[test]
fn the_info_panel_shows_nine_rows_in_order() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, _) = draw(OsdState::Info, &library, profile);
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let at = format!("the info state at {}", profile.name);
        let screen = tree.nodes.first().expect("the tree has a root").rect;
        let inset = theme.get_overlay_inset();
        let padding_x = theme.get_panel_padding_x();

        let panel = only_visible(&tree, "::info-panel", &at);
        let rect = panel.rect;
        assert!(
            near(rect.y, inset)
                && near(right(rect), screen.width - inset)
                && near(rect.width, screen.width * theme.get_info_panel_width()),
            "{at}: the info panel is at {rect:?}, not {inset} px in from the top and right of \
             {screen:?} and {} of its width",
            theme.get_info_panel_width()
        );
        let texts = texts_within(&tree, panel);
        assert_eq!(
            texts
                .iter()
                .take(2)
                .map(|node| text_of(node))
                .collect::<Vec<_>>(),
            [FRIEREN, FRIEREN_FIRST_EPISODE],
            "{at}: the heading"
        );
        let title = texts[1].rect;
        let divider = only_visible(&tree, "InfoPanel::divider", &at).rect;
        assert!(
            near(divider.height, 1.0)
                && near(divider.x, rect.x + padding_x)
                && near(right(divider), right(rect) - padding_x)
                && bottom(title) < divider.y,
            "{at}: the divider {divider:?} is not a line across the padding of {rect:?} below \
             the title {title:?}"
        );

        let rows = info_row_texts(&tree);
        let shown: Vec<_> = rows
            .iter()
            .map(|(label, value)| (text_of(label), text_of(value)))
            .collect();
        assert_eq!(shown, INFO_ROWS, "{at}");
        let mut row_top = bottom(divider);
        for (label, value) in rows {
            assert!(
                near(label.rect.x, rect.x + padding_x)
                    && near(right(value.rect), right(rect) - padding_x)
                    && near(label.rect.y, value.rect.y)
                    && label.rect.y > row_top,
                "{at}: the row {label:?} and {value:?} does not span the padding of {rect:?} \
                 below the one above, which ends at {row_top}"
            );
            row_top = bottom(label.rect).max(bottom(value.rect));
        }
        assert!(
            row_top < bottom(rect),
            "{at}: the rows end at {row_top}, below {rect:?}"
        );
        let labels = INFO_ROWS.map(|(label, _)| label);
        let violations = check_layout(&tree, &labels, &[], FocusGrowth::NO_SHADOW);
        assert!(violations.is_empty(), "{at}: {violations:#?}");
    }
}

#[test]
fn the_info_panel_shows_its_heading_beside_the_bottom_panel() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (paused, paused_app) = draw(OsdState::PausedInfo, &library, profile);
        let (playing, _) = draw(OsdState::Info, &library, profile);
        let paused_tree = ElementTree::read(&paused);
        let playing_tree = ElementTree::read(&playing);
        let at = format!("the paused-info state at {}", profile.name);
        let info_at = format!("the info state at {}", profile.name);
        assert!(paused_app.osd_visible(), "{at} shows the bottom panel");

        let panel = only_visible(&paused_tree, "::info-panel", &at);
        let rows = INFO_ROWS.iter().flat_map(|(label, value)| [*label, *value]);
        let expected: Vec<_> = [FRIEREN, FRIEREN_FIRST_EPISODE]
            .into_iter()
            .chain(rows)
            .collect();
        let texts: Vec<_> = texts_within(&paused_tree, panel)
            .into_iter()
            .map(text_of)
            .collect();
        assert_eq!(
            texts, expected,
            "{at}: the info panel holds its heading, then its rows"
        );
        let divider = only_visible(&paused_tree, "InfoPanel::divider", &at).rect;
        let title = texts_within(&paused_tree, panel)[1].rect;
        assert!(
            bottom(title) < divider.y,
            "{at}: the divider {divider:?} is not below the title {title:?}"
        );

        let playing_panel = only_visible(&playing_tree, "::info-panel", &info_at).rect;
        assert!(
            same_rect(panel.rect, playing_panel),
            "{at}: the info panel is at {:?}, not where the info panel alone is, {playing_panel:?}",
            panel.rect
        );
    }
}

/// A value too long for an info row at every profile.
const LONG_INFO_VALUE: &str = "a value far longer than any row of the info panel has room for at \
                               any display profile, so it ends in an ellipsis";

#[test]
fn the_info_panel_elides_a_long_value_and_never_its_label() {
    let library = screens::test_library();
    for profile_name in ["deck-lcd", "tv-1080"] {
        let (window, _) = draw(OsdState::Info, &library, profile(profile_name).unwrap());
        let long_rows = INFO_ROWS.map(|(label, _)| (label, LONG_INFO_VALUE.to_owned()));
        ui::show_info_rows(&window, &long_rows);
        let tree = ElementTree::read(&window);
        let gap = window.global::<Theme>().get_info_label_gap();
        let at = format!("the info state at {profile_name} with long values");

        let rows = info_row_texts(&tree);
        assert_eq!(rows.len(), INFO_ROWS.len(), "{at}");
        for (label, value) in rows {
            let natural = value.natural_size.expect("a value is a text");
            assert!(
                natural.width > value.rect.width && near(value.rect.x, right(label.rect) + gap),
                "{at}: {value:?} is not elided, or not {gap} px right of {label:?}"
            );
        }
        let labels = INFO_ROWS.map(|(label, _)| label);
        let violations = check_layout(&tree, &labels, &[], FocusGrowth::NO_SHADOW);
        assert!(violations.is_empty(), "{at}: {violations:#?}");
    }
}

#[test]
fn the_info_panel_shows_only_while_app_shows_it() {
    let tv_1080 = profile("tv-1080").unwrap();
    let library = screens::test_library();
    for state in OsdState::ALL {
        let (window, app) = draw(state, &library, tv_1080);
        let tree = ElementTree::read(&window);

        assert_eq!(
            visible_named(&tree, "::info-panel").len(),
            usize::from(app.info_visible()),
            "the info panel in the {} state at tv-1080",
            state.name()
        );
    }
}

#[test]
fn ut16_the_info_panel_clears_the_bottom_panel() {
    let library = screens::test_library();
    for profile in PROFILES {
        let mut checked = Vec::new();
        for state in OsdState::ALL {
            if !state.name().contains("-info") {
                continue;
            }
            checked.push(state.name());
            let (window, app) = draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let at = format!("the {} state at {}", state.name(), profile.name);
            assert!(
                app.osd_visible() && app.info_visible(),
                "{at} shows the bottom panel and the info panel"
            );

            let gap = window.global::<Theme>().get_info_gap();
            let bottom_panel = only_visible(&tree, "::bottom-panel", &at).rect;
            let info_panel = only_visible(&tree, "::info-panel", &at).rect;
            assert!(
                !intersect(info_panel, bottom_panel),
                "{at}: {info_panel:?} overlaps the bottom panel at {bottom_panel:?}"
            );
            let clearance = bottom_panel.y - bottom(info_panel);
            assert!(
                clearance >= gap - TOLERANCE,
                "{at}: the info panel at {info_panel:?} lies {clearance} px above the bottom \
                 panel at {bottom_panel:?}, less than {gap}"
            );
        }
        assert_eq!(
            checked,
            [
                "paused-info",
                "paused-info-letterbox",
                "paused-info-flat",
                "paused-info-scope",
                "paused-info-pillarbox",
                "playing-osd-info"
            ],
            "{}: the states with both panels",
            profile.name
        );
    }
}

#[test]
fn the_volume_pill_sits_on_the_frame_top_and_moves_no_overlay() {
    let library = screens::test_library();
    for profile in PROFILES {
        for state in [
            OsdState::Volume,
            OsdState::VolumePaused,
            OsdState::VolumeScope,
        ] {
            let (window, app) = draw(state, &library, profile);
            let picture = state
                .aspect()
                .map(|aspect| picture_margins(profile, aspect));
            let (paused_window, paused_app) =
                draw_with_picture(OsdState::Paused, &library, profile, picture);
            let tree = ElementTree::read(&window);
            let at = format!("the {} state at {}", state.name(), profile.name);
            let places = app.overlay_places();

            let pill = only_visible(&tree, "::volume-pill", &at).rect;
            let back_height = window.global::<Theme>().get_back_height();
            assert!(
                near(pill.y, places.back_y)
                    && near(centre(pill).0, places.volume_centre)
                    && near(pill.height, back_height),
                "{at}: the volume pill is at {pill:?}, not {back_height} px tall with its top at \
                 {} and its centre at {}",
                places.back_y,
                places.volume_centre
            );

            assert_eq!(
                places,
                paused_app.overlay_places(),
                "{at}: the overlays' places are not those of the paused state"
            );
            let overlays = LaidOutOverlays::read(&tree, &app, &at);
            let paused_at = format!("the paused state at {}", profile.name);
            let paused_tree = ElementTree::read(&paused_window);
            let paused_overlays = LaidOutOverlays::read(&paused_tree, &paused_app, &paused_at);
            for ((name, rect), (_, paused_rect)) in
                overlays.all().into_iter().zip(paused_overlays.all())
            {
                assert!(
                    same_rect(rect, paused_rect),
                    "{at}: {name} is at {rect:?}, not where the paused state lays it out, \
                     {paused_rect:?}"
                );
            }
        }
    }
}

/// The indexes in `tree.nodes` of the one visible node whose name ends with `suffix` and of the
/// last node below it; `at` names the render.
pub(crate) fn drawn_from_to(tree: &ElementTree, suffix: &str, at: &str) -> (usize, usize) {
    drawn_span(tree, only_visible(tree, suffix, at))
}

/// The indexes in `tree.nodes` of `node` and of the last node below it.
pub(crate) fn drawn_span(tree: &ElementTree, node: &Node) -> (usize, usize) {
    let first = tree
        .nodes
        .iter()
        .position(|other| std::ptr::eq(other, node))
        .expect("the node is in the tree");
    let last = std::iter::successors(Some(first), |&index| {
        tree.nodes[index].children.last().copied()
    })
    .last()
    .expect("the walk starts at the node");
    (first, last)
}

#[test]
fn the_volume_pill_draws_over_every_other_overlay() {
    let library = screens::test_library();
    let legion_go_2 = profile("legion-go-2").unwrap();
    let (window, app) = draw_then(OsdState::PausedInfo, &library, legion_go_2, |app| {
        press(app, &[Action::VolumeDown]);
    });
    assert!(app.volume_pill().is_some(), "the volume pill shows");
    let tree = ElementTree::read(&window);
    let at = "the paused-info state with the volume pill at legion-go-2";

    let (pill, _) = drawn_from_to(&tree, "::volume-pill", at);
    for overlay in [
        "::info-panel",
        "::bottom-panel",
        "::back-button",
        "::paused-glyph",
    ] {
        let (_, last) = drawn_from_to(&tree, overlay, at);
        assert!(
            pill > last,
            "{at}: the volume pill, node {pill}, comes before the end of {overlay}, node {last}"
        );
    }
}

#[test]
fn a_seek_draws_the_seek_pill_in_place_of_the_volume_pill() {
    let library = screens::test_library();
    let legion_go_2 = profile("legion-go-2").unwrap();
    let (window, app) = draw_then(OsdState::Volume, &library, legion_go_2, |app| {
        press(app, &[Action::Left]);
    });
    let seek_pill = app.seek_pill().expect("the seek pill shows");
    let tree = ElementTree::read(&window);
    let at = "the volume state after a Left at legion-go-2";
    let places = app.overlay_places();

    assert!(
        visible_named(&tree, "::volume-pill").is_empty(),
        "{at}: the volume pill still shows"
    );
    let pill = only_visible(&tree, "::seek-pill", at);
    assert!(
        near(pill.rect.y, places.back_y) && near(centre(pill.rect).0, places.volume_centre),
        "{at}: the seek pill is at {:?}, not with its top at {} and its centre at {}",
        pill.rect,
        places.back_y,
        places.volume_centre
    );
    let texts: Vec<&str> = texts_within(&tree, pill).into_iter().map(text_of).collect();
    assert_eq!(
        texts,
        [seek_pill.text.as_str()],
        "{at}: the seek pill's texts"
    );
}

/// The first and last columns of `image`, drawn at `scale`, inside `rect`, which is in logical
/// pixels, that hold a pixel of text drawn on an overlay: one brighter than half white. The
/// columns are in the image's pixels.
fn lit_columns(image: &reference::Image, scale: f32, rect: Rect) -> (usize, usize) {
    let lit = pixels_within(image, scale, rect)
        .filter(|&(_, _, pixel)| brightness(pixel) > 3 * 128)
        .map(|(column, _, _)| column);
    lit.fold(None, |span, column| match span {
        None => Some((column, column)),
        Some((first, last)) => Some((first.min(column), last.max(column))),
    })
    .expect("the rect holds text")
}

/// The columns and rows of `image`, drawn at `scale`, inside `rect`, which is in logical pixels,
/// that span the pixels of an icon drawn on an overlay: those brighter than half white. They are
/// in the image's pixels; `None` when no pixel is that bright.
pub(crate) fn lit_bounds(
    image: &reference::Image,
    scale: f32,
    rect: Rect,
) -> Option<(RangeInclusive<usize>, RangeInclusive<usize>)> {
    let lit = pixels_within(image, scale, rect)
        .filter(|&(_, _, pixel)| brightness(pixel) > 3 * 128)
        .map(|(column, row, _)| (column, row));
    lit.fold(None, |bounds, (column, row)| match bounds {
        None => Some((column..=column, row..=row)),
        Some((columns, rows)) => Some((
            *columns.start().min(&column)..=*columns.end().max(&column),
            *rows.start().min(&row)..=*rows.end().max(&row),
        )),
    })
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "debt: a named helper that turns a count or index into f32 and says how it rounds"
)]
fn the_info_values_are_right_aligned() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let (window, _) = draw(OsdState::Info, &library, tv_1080);
    let tree = ElementTree::read(&window);
    let image = harness::snapshot(&window);
    let scale = tv_1080.scale();
    let at = "the info state at tv-1080";

    for (_, value) in info_row_texts(&tree) {
        let natural = value.natural_size.expect("a value is a text");
        let (first, last) = lit_columns(&image, scale, value.rect);
        let end = right(value.rect) * scale;
        assert!(
            first as f32 >= end - natural.width * scale - 2.0 && (last as f32) < end,
            "{at}: {:?} is drawn from pixel column {first} to {last}, not right-aligned in the \
             logical {:?}",
            text_of(value),
            value.rect
        );
    }
}

#[test]
fn the_info_labels_are_text_on_overlay_and_the_values_text() {
    let library = screens::test_library();
    let tv_1080 = profile("tv-1080").unwrap();
    let (window, _) = draw(OsdState::Info, &library, tv_1080);
    let tree = ElementTree::read(&window);
    let image = harness::snapshot(&window);
    let scale = tv_1080.scale();
    let theme = window.global::<Theme>();
    let at = "the info state at tv-1080";

    for (label, value) in info_row_texts(&tree) {
        assert_drawn_in(&image, scale, label, theme.get_text_on_overlay(), at);
        assert_drawn_in(&image, scale, value, theme.get_text(), at);
    }
}

/// How wide the hints of the bottom panel of `tree` are, from the first glyph to the last label.
fn hints_extent(tree: &ElementTree, at: &str) -> f32 {
    let hints = texts_within(tree, only_visible(tree, "BottomPanel::hint-bar", at));
    let (first, last) = (hints.first().unwrap(), hints.last().unwrap());
    right(last.rect) - first.rect.x
}

/// Where the bottom panel's hints lie in one render: the texts of its glyphs and labels, where
/// each starts, and how wide the row is.
#[derive(Debug)]
pub(crate) struct HintRow {
    at: String,
    texts: Vec<String>,
    starts: Vec<f32>,
    width: f32,
}

impl HintRow {
    /// The row of the bottom panel of `window`, which `tree` was read from, with `at` naming the
    /// render in failure messages. It asserts that the row is as wide as the frame fits (006
    /// FR-20).
    pub(crate) fn read(window: &AppWindow, tree: &ElementTree, at: String) -> Self {
        let hints = texts_within(tree, only_visible(tree, "BottomPanel::hint-bar", &at));
        let width = hints_extent(tree, &at);
        let fitted = window.get_overlay_sizes().hints_width;
        assert!(
            near(width, fitted),
            "{at}: the hints are {width} wide, not the {fitted} that the frame fits"
        );
        Self {
            texts: hints.iter().map(|hint| text_of(hint).to_owned()).collect(),
            starts: hints.iter().map(|hint| hint.rect.x).collect(),
            width,
            at,
        }
    }

    /// The label of the A hint: the text after its glyph, the first of the row.
    pub(crate) fn a_label(&self) -> &str {
        &self.texts[1]
    }

    /// Asserts that every glyph and label of this row starts where it starts in `first`, and that
    /// the two rows are as wide.
    pub(crate) fn assert_steady_with(&self, first: &Self) {
        let at = &self.at;
        assert!(
            self.starts.len() == first.starts.len()
                && self
                    .starts
                    .iter()
                    .zip(&first.starts)
                    .all(|(&start, &first)| near(start, first)),
            "{at}: the glyphs and labels start at {:?}, not at {:?} as in {}",
            self.starts,
            first.starts,
            first.at
        );
        assert!(
            near(self.width, first.width),
            "{at}: the hints are {} wide, not {} as in {}",
            self.width,
            first.width,
            first.at
        );
    }
}

/// UT-23 of `specs/018-steady-hints.md`: the bottom panel's four rows of hints put every glyph
/// and label in one place and are one width, the width 006 FR-20 fits (FR-2, FR-4).
#[test]
fn ut23_the_bottom_panels_hints_keep_their_places_in_all_four_rows() {
    let library = screens::test_library();
    let rows = [
        OsdState::Paused,
        OsdState::PausedInfo,
        OsdState::PlayingOsd,
        OsdState::PlayingOsdInfo,
    ];
    for profile in PROFILES {
        let mut first: Option<HintRow> = None;
        for state in rows {
            let (window, _) = draw(state, &library, profile);
            let tree = ElementTree::read(&window);
            let at = format!("the {} state at {}", state.name(), profile.name);
            let row = HintRow::read(&window, &tree, at);
            match &first {
                Some(first) => row.assert_steady_with(first),
                None => first = Some(row),
            }
        }
    }
}

#[test]
fn the_overlay_sizes_are_those_of_the_overlays_drawn() {
    let library = screens::test_library();
    for profile in PROFILES {
        let (paused, _) = draw(OsdState::Paused, &library, profile);
        let (window, _) = draw(OsdState::PausedInfo, &library, profile);
        let tree = ElementTree::read(&window);
        let theme = window.global::<Theme>();
        let at = format!("the paused-info state at {}", profile.name);
        let screen = tree.nodes.first().expect("the tree has a root").rect;
        let sizes = window.get_overlay_sizes();

        assert!(
            near(sizes.window_width, screen.width) && near(sizes.window_height, screen.height),
            "{at}: the window is {screen:?}, not {} by {}",
            sizes.window_width,
            sizes.window_height
        );
        assert!(
            near(sizes.overlay_inset, theme.get_overlay_inset())
                && near(sizes.picture_inset, theme.get_picture_inset())
                && near(2.0 * sizes.picture_inset, sizes.overlay_inset)
                && near(sizes.info_gap, theme.get_info_gap())
                && near(sizes.panel_padding_x, theme.get_panel_padding_x()),
            "{at}: {sizes:?} does not carry the insets, gap and padding of Theme"
        );

        let back = only_visible(&tree, "::back-button", &at).rect;
        assert!(
            near(sizes.back_width, back.width) && near(sizes.back_height, back.height),
            "{at}: the Back button is {back:?}, not {} by {}",
            sizes.back_width,
            sizes.back_height
        );
        let panel = only_visible(&tree, "::bottom-panel", &at).rect;
        assert!(
            near(sizes.bottom_panel_height, panel.height),
            "{at}: the bottom panel is {panel:?}, not {} tall",
            sizes.bottom_panel_height
        );
        let info = only_visible(&tree, "::info-panel", &at).rect;
        assert!(
            near(sizes.info_width, info.width),
            "{at}: the info panel is {info:?}, not {} wide",
            sizes.info_width
        );

        let rows = visible_named(&tree, "InfoRowLine");
        assert_eq!(rows.len(), osd::INFO_ROW_COUNT, "{at}: the info rows");
        assert!(
            near(sizes.info_stack_height, info.height),
            "{at}: the info panel, with its heading, is {} tall, not {}",
            info.height,
            sizes.info_stack_height
        );

        let resume = |app: &mut App| press(app, &[Action::Confirm]);
        let (playing, playing_app) = draw_then(OsdState::Paused, &library, profile, resume);
        let (playing_info, playing_info_app) =
            draw_then(OsdState::PausedInfo, &library, profile, resume);
        assert_eq!(
            (playing_app.osd_hints(), playing_info_app.osd_hints()),
            (
                osd::PLAYING_HINTS.to_vec(),
                osd::PLAYING_HINTS_WITH_INFO.to_vec()
            ),
            "{at}: the playing OSD's two rows of hints"
        );
        let widest_hints = [&paused, &window, &playing, &playing_info]
            .into_iter()
            .map(|drawn| hints_extent(&ElementTree::read(drawn), &at))
            .fold(0.0, f32::max);
        assert!(
            near(sizes.hints_width, widest_hints),
            "{at}: the widest of the four rows of hints is {widest_hints} wide, not {}",
            sizes.hints_width
        );
    }
}

#[test]
fn overlay_sizes_ignore_which_overlays_show() {
    let library = screens::test_library();
    let shown_by = [
        (OsdState::Paused, (true, false)),
        (OsdState::PausedInfo, (true, true)),
        (OsdState::Info, (false, true)),
        (OsdState::PausedIdle, (false, true)),
    ];
    for profile in PROFILES {
        let mut first = None;
        for (state, (osd_visible, info_visible)) in shown_by {
            let (window, app) = draw(state, &library, profile);
            let at = format!("the {} state at {}", state.name(), profile.name);
            assert_eq!(
                (app.osd_visible(), app.info_visible()),
                (osd_visible, info_visible),
                "{at}: the overlays it shows"
            );
            let sizes = window.get_overlay_sizes();
            let places = app.overlay_places();
            let (first_sizes, first_places) = first.get_or_insert((sizes.clone(), places));
            assert_eq!(&sizes, first_sizes, "{at}: the measured sizes");
            assert_eq!(&places, first_places, "{at}: the overlays' places");
        }
        let (sizes, places) = first.expect("the states are not empty");
        assert!(
            sizes.window_width > 0.0 && sizes.bottom_panel_height > 0.0 && sizes.hints_width > 0.0,
            "{}: the window measured nothing: {sizes:?}",
            profile.name
        );
        let measured = frame::Sizes::from(sizes);
        assert_eq!(
            places,
            frame::places(frame::picture(None, &measured), &measured),
            "{}: App was not given the sizes the window measured",
            profile.name
        );
    }
}

#[test]
fn the_window_reports_new_overlay_sizes_by_the_next_frame() {
    let library = screens::test_library();
    let (window, _) = draw(OsdState::Paused, &library, profile("tv-1080").unwrap());
    let _ = harness::snapshot(&window);
    let with_series_line = window.get_overlay_sizes();
    let reported = Rc::new(RefCell::new(None));
    let reporter = Rc::clone(&reported);
    window.on_overlay_sizes_changed(move |sizes| *reporter.borrow_mut() = Some(sizes));

    window.set_heading_series("".into());
    let _ = harness::snapshot(&window);

    let without_series_line = window.get_overlay_sizes();
    assert!(
        without_series_line.bottom_panel_height < with_series_line.bottom_panel_height,
        "the panel without its series line is no shorter: {without_series_line:?}"
    );
    assert_eq!(*reported.borrow(), Some(without_series_line));
}
