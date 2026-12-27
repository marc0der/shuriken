//! The seek pill of `specs/027-chapter-seeks.md`, drawn through the testable core over the video
//! stand-in.

use shuriken::app::pill::SeekPill;
use shuriken::app::{Action, App};
use shuriken::segments::Chapter;
use shuriken::tracks::TracksPlaying;
use shuriken::ui::AppWindow;
use xtask::profiles::{PROFILES, Profile, profile};

use crate::harness;
use crate::layout::{FocusGrowth, assert_layout};
use crate::playback::{
    EPISODE_SECONDS, FRIEREN, draw_driven, japanese_tracks, must_fit_of, picture_aspect,
    picture_margins,
};
use crate::reference::assert_matches_reference;
use crate::screens::{self, TestLibrary, press, select_series};
use crate::tree::ElementTree;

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
            playing(pill("−10 s · 0:05", "−44 s · 4:44", false)),
            window,
        ),
        (
            "seek-pill-replay",
            playing(pill("−10 s · 0:05", "−44 s · 4:44", true)),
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
                ..playing(pill("+10 s · 0:15", "+44 s · 4:44", false))
            },
            window,
        ),
        (
            "seek-pill-scope",
            playing(pill("−10 s · 0:05", "−44 s · 4:44", false)),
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
        let image = harness::snapshot(&window);
        harness::assert_no_size_limits(&window, profile, state.name());
        let tree = ElementTree::read(&window);

        let texts = seek_must_fit(state, &app);
        let must_fit: Vec<_> = texts.iter().map(String::as_str).collect();
        assert_layout(
            &tree,
            profile,
            state.name(),
            &must_fit,
            &[],
            FocusGrowth::NO_SHADOW,
        );
        assert_matches_reference(&image, profile, state.name());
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
