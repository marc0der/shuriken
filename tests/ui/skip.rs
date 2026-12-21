//! The skip hint of `specs/019-skip-hints.md`, drawn through the testable core over the video
//! stand-in.

use std::time::Duration;

use shuriken::app::osd;
use shuriken::app::{Action, App};
use shuriken::segments::Chapter;
use shuriken::ui::AppWindow;
use xtask::profiles::{PROFILES, Profile, profile};

use crate::harness;
use crate::layout::{FocusGrowth, assert_layout};
use crate::playback::{
    EPISODE_SECONDS, FRIEREN, POSITION_SECONDS, draw_driven, japanese_tracks, must_fit_of,
    picture_aspect, picture_margins,
};
use crate::reference::assert_matches_reference;
use crate::screens::{self, TestLibrary, press, select_series};
use crate::tree::ElementTree;

/// The chapters of the first episode, which hold a recap, an intro, an inner credits segment and
/// a preview that is the end: a name and a start in seconds each.
const CHAPTERS: [(&str, f64); 7] = [
    ("Recap", 0.0),
    ("Prologue", 40.0),
    ("Opening", 60.0),
    ("Part A", 150.0),
    ("Ending", 1200.0),
    ("Part C", 1290.0),
    ("Preview", 1330.0),
];

/// A position inside the opening, the ending and the preview.
const IN_OPENING: f64 = 70.0;
const IN_ENDING: f64 = 1210.0;
const IN_PREVIEW: f64 = 1340.0;

/// A state of the skip hint that Layer A draws (`specs/019-skip-hints.md`, States).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintState {
    SkipIntro,
    SkipIntroOsd,
    NextEpisode,
    NextEpisodeLetterbox,
    NextEpisodeInfo,
    SkipCreditsScope,
}

impl HintState {
    /// Every state, in the order of the spec's table.
    pub const ALL: [Self; 6] = [
        Self::SkipIntro,
        Self::SkipIntroOsd,
        Self::NextEpisode,
        Self::NextEpisodeLetterbox,
        Self::NextEpisodeInfo,
        Self::SkipCreditsScope,
    ];

    /// The state's name in the spec's table, such as `skip-intro-osd`.
    pub fn name(self) -> &'static str {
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
            Self::SkipCreditsScope => IN_ENDING,
            Self::NextEpisode | Self::NextEpisodeLetterbox | Self::NextEpisodeInfo => IN_PREVIEW,
        }
    }

    /// Brings `app`, made for `library` and not yet scanned, into this state at `profile`. A
    /// press of A would press the hint, so the playing OSD comes from a seek.
    fn drive(self, app: &mut App, library: &TestLibrary, profile: &Profile) {
        app.finish_scan(library.videos.clone());
        select_series(app, FRIEREN);
        press(app, &[Action::Down, Action::Confirm]);
        app.set_duration(Some(EPISODE_SECONDS));
        app.set_position(Some(POSITION_SECONDS));
        app.set_tracks(japanese_tracks());
        app.set_chapters(chapters());
        let _ = app.playback_started();
        app.set_position(Some(self.position()));
        let _ = app.tick(Duration::ZERO);
        match self {
            Self::SkipIntroOsd => press(app, &[Action::Right]),
            Self::NextEpisodeInfo => press(app, &[Action::Right, Action::ToggleInfo]),
            _ => {}
        }
        if let Some(aspect) = self.aspect() {
            app.set_picture(Some(picture_margins(profile, aspect)));
        }
    }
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
pub fn draw(state: HintState, library: &TestLibrary, profile: &Profile) -> (AppWindow, App) {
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

/// Draws `state` at every profile, runs every layout check with the fit rules of
/// `specs/019-skip-hints.md` and compares the render with its reference image (UT-26). A focused
/// hint grows by its scale alone, as the window may cut its shadow.
fn check_state(state: HintState) {
    let library = screens::test_library();
    for profile in PROFILES {
        let (window, app) = draw(state, &library, profile);
        let image = harness::snapshot(&window);
        let tree = ElementTree::read(&window);

        let mut texts = must_fit_of(&app);
        texts.extend(app.skip_hint().map(String::from));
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
