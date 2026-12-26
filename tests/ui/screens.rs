//! Shuriken's screens, built through the testable core and drawn at a display profile.

use std::ffi::OsString;
use std::fs;
use std::iter;
use std::path::{Path, PathBuf};
use std::time::Duration;

use shuriken::app::browse::TileView;
use shuriken::app::browse::home::RowId;
use shuriken::app::{Action, App};
use shuriken::library::{self, Video};
use shuriken::ui::{self, AppWindow, BrowseModels, Theme};
use slint::{ComponentHandle, Model};
use tempfile::TempDir;
use xtask::profiles::Profile;

use crate::harness;
use crate::tree::ElementTree;

/// The test library (`xtask/test-library.txt`), generated in `.cache/shuriken-demo` of a temporary
/// home folder, where the demo library lives, which is removed when this is dropped.
pub(crate) struct TestLibrary {
    pub folder: PathBuf,
    /// The folder of the anime series, where a test puts a video that it adds to the library.
    pub anime: PathBuf,
    pub home: TempDir,
    pub videos: Vec<Video>,
}

impl TestLibrary {
    /// The video at `path` below the anime folder, as a scan of `folder` reports it.
    pub(crate) fn anime_video(&self, path: &str, size: u64) -> Video {
        Video::new(&self.folder, self.anime.join(path), size)
    }
}

/// Generates and scans the test library.
pub(crate) fn test_library() -> TestLibrary {
    let home = tempfile::tempdir().expect("a temporary folder is created");
    let folder = home.path().join(".cache/shuriken-demo");
    xtask::library::generate(&folder).expect("the test library is generated");
    let scan = library::scan(&folder);
    assert!(scan.errors.is_empty(), "{:?}", scan.errors);
    TestLibrary {
        anime: folder.join("Anime"),
        folder,
        home,
        videos: scan.videos,
    }
}

/// The test library with its anime folder moved to `Shelf` below its folder, so that a video
/// built below the library's folder in place of `anime` shows.
pub(crate) fn test_library_with_a_shelf() -> TestLibrary {
    let mut library = test_library();
    library.anime = library.folder.join("Shelf");
    library
}

/// Asserts that `video` lies in the anime folder of `library`, and reports it in the `Shelf`
/// folder, as `test_library_with_a_shelf` names it.
pub(crate) fn assert_in_the_shelf(library: &TestLibrary, video: &Video) {
    assert!(
        video.path.starts_with(&library.anime),
        "{:?} lies outside {:?}",
        video.path,
        library.anime
    );
    assert!(
        Path::new(&video.folder).starts_with("Shelf"),
        "{:?} is not reported in the Shelf folder",
        video.folder
    );
}

pub(crate) const ATTACK_ON_TITAN: &str = "Attack on Titan";

/// A root that does not exist, at a fixed absolute path so that its error reads the same on every
/// run.
pub(crate) const MISSING_SHELF: &str = "/nonexistent/SD Card";

/// The empty `Videos/Cartoons` folder of the temporary home of `library`, made: a root that can be
/// read and holds no video.
pub(crate) fn empty_shelf(library: &TestLibrary) -> PathBuf {
    let folder = library.home.path().join("Videos/Cartoons");
    fs::create_dir_all(&folder).expect("an empty shelf folder is created");
    folder
}

/// The roots of an app with empty shelves: the `TV Shows` folder of `library`, an empty folder
/// and a missing one.
pub(crate) fn empty_shelves(library: &TestLibrary) -> [PathBuf; 3] {
    [
        library.folder.join("TV Shows"),
        empty_shelf(library),
        PathBuf::from(MISSING_SHELF),
    ]
}

/// A state of the home screen or the series page that Layer A draws from the test library
/// (`specs/026-home-screen.md`, States).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Home,
    HomeFilms,
    HomeEnd,
    HomeEmptyShelves,
    OneShelf,
    OneShelfLine2,
    SeriesPage,
    Seasons,
    ManySeasons,
    LongSeason,
    Failed,
    Scanning,
    Empty,
    QuitEmpty,
    Quit,
}

impl State {
    /// Every state, in the order of the spec's table.
    pub(crate) const ALL: [Self; 15] = [
        Self::Home,
        Self::HomeFilms,
        Self::HomeEnd,
        Self::HomeEmptyShelves,
        Self::OneShelf,
        Self::OneShelfLine2,
        Self::SeriesPage,
        Self::Seasons,
        Self::ManySeasons,
        Self::LongSeason,
        Self::Failed,
        Self::Scanning,
        Self::Empty,
        Self::QuitEmpty,
        Self::Quit,
    ];

    /// The state's name in the spec's table, such as `series-page`.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::HomeFilms => "home-films",
            Self::HomeEnd => "home-end",
            Self::HomeEmptyShelves => "home-empty-shelves",
            Self::OneShelf => "one-shelf",
            Self::OneShelfLine2 => "one-shelf-line-2",
            Self::SeriesPage => "series-page",
            Self::Seasons => "seasons",
            Self::ManySeasons => "many-seasons",
            Self::LongSeason => "long-season",
            Self::Failed => "failed",
            Self::Scanning => "scanning",
            Self::Empty => "empty",
            Self::QuitEmpty => "quit-empty",
            Self::Quit => "quit",
        }
    }

    /// The roots that the state's app is made over, when they are not the test library's one
    /// folder.
    fn folders(self, library: &TestLibrary) -> Option<Vec<PathBuf>> {
        match self {
            Self::HomeEmptyShelves => Some(empty_shelves(library).into()),
            Self::OneShelf | Self::OneShelfLine2 => Some(vec![library.anime.clone()]),
            _ => None,
        }
    }

    /// Brings `app`, made over the roots of this state and not yet scanned, into this state, where
    /// `videos` are the videos that a scan of the roots finds.
    fn drive(self, app: &mut App, videos: &[Video]) {
        let scanned = match self {
            Self::Scanning => return,
            Self::Empty | Self::QuitEmpty => Vec::new(),
            _ => videos.to_vec(),
        };
        app.finish_scan(scanned);
        match self {
            Self::SeriesPage => {
                select_series(app, ATTACK_ON_TITAN);
                press(app, &[Action::Confirm]);
            }
            Self::Seasons => {
                select_series(app, ATTACK_ON_TITAN);
                press(app, &[Action::Confirm, Action::Up]);
            }
            Self::ManySeasons => {
                select_series(app, "Pokémon");
                press(app, &[Action::Confirm, Action::Up]);
                for _ in 1..app.pills().len() {
                    press(app, &[Action::Right]);
                }
            }
            Self::LongSeason => {
                select_series(app, "One Piece");
                press(app, &[Action::Confirm, Action::PageDown]);
            }
            Self::HomeFilms => press(app, &[Action::Down]),
            Self::HomeEnd => select_series(app, "葬送のフリーレン"),
            Self::HomeEmptyShelves => select_series(app, "Severance"),
            Self::OneShelfLine2 => press(app, &[Action::Right; 6]),
            Self::Failed => {
                select_series(app, ATTACK_ON_TITAN);
                press(app, &[Action::Confirm, Action::Confirm]);
                let _ = app.playback_failed("loading failed");
            }
            Self::Quit => press(app, &[Action::Back]),
            Self::QuitEmpty => press(app, &[Action::Back, Action::Right]),
            Self::Home | Self::OneShelf | Self::Scanning | Self::Empty => {}
        }
    }
}

/// Sends each of `actions` to `app`, ignoring the commands they return.
pub(crate) fn press(app: &mut App, actions: &[Action]) {
    for &action in actions {
        let _ = app.handle(action);
    }
}

/// Moves the focus to the tile of the series called `name` in its shelf row: down or up to the row,
/// then right or left along it.
pub(crate) fn select_series(app: &mut App, name: &str) {
    let target = series_index(app, name);
    let row = shelf_row_index(app, target);
    while let Some(focused) = focused_row_index(app).filter(|&focused| focused != row) {
        let direction = if focused < row {
            Action::Down
        } else {
            Action::Up
        };
        press(app, &[direction]);
        assert_ne!(
            focused_row_index(app),
            Some(focused),
            "the rows stop before the row of the series called {name:?}"
        );
    }
    while app.selected_series() != Some(target) {
        let before = app.selected_series();
        let direction = if before < Some(target) {
            Action::Right
        } else {
            Action::Left
        };
        press(app, &[direction]);
        assert_ne!(
            app.selected_series(),
            before,
            "the series row stops before the series called {name:?}"
        );
    }
}

/// The position among the home screen's rows of the row of the shelf that holds series `series`.
fn shelf_row_index(app: &App, series: usize) -> usize {
    let shelf = app
        .shows()
        .and_then(|shows| {
            shows
                .shelves
                .iter()
                .position(|shelf| shelf.items.contains(&series))
        })
        .unwrap_or_else(|| panic!("no shelf holds series {series}"));
    app.home()
        .rows
        .iter()
        .position(|row| row.id == RowId::Shelf(shelf))
        .unwrap_or_else(|| panic!("the home screen has no row for shelf {shelf}"))
}

/// The position among the home screen's rows of the row with the focused tile, if a row has one.
fn focused_row_index(app: &App) -> Option<usize> {
    app.home()
        .rows
        .iter()
        .position(|row| row.tiles.iter().any(|tile| tile.focused))
}

/// The tiles that show in the home screen's row with the focused tile; none while no tile has the
/// focus.
pub(crate) fn focused_row_tiles(app: &App) -> Vec<TileView> {
    app.home()
        .rows
        .into_iter()
        .find(|row| row.tiles.iter().any(|tile| tile.focused))
        .map_or_else(Vec::new, |row| row.tiles)
}

/// The index in the series row of the series called `name`.
pub(crate) fn series_index(app: &App, name: &str) -> usize {
    app.shows()
        .and_then(|shows| shows.series.iter().position(|series| series.name == name))
        .unwrap_or_else(|| panic!("the library holds no series called {name:?}"))
}

/// `Theme.focus-duration` of `window`.
pub(crate) fn focus_duration(window: &AppWindow) -> Duration {
    Duration::from_millis(window.global::<Theme>().get_focus_duration().unsigned_abs())
}

/// The element tree of `window` once `elapsed` has passed after `change` acts on `app` and
/// `ui::sync` shows it.
pub(crate) fn tree_after(
    window: &AppWindow,
    app: &mut App,
    models: &BrowseModels,
    change: impl FnOnce(&mut App),
    elapsed: Duration,
) -> ElementTree {
    // Reading the tree evaluates every animated property, so the change animates from it.
    let _ = ElementTree::read(window);
    change(app);
    ui::sync(window, app, models);
    harness::advance_animations(elapsed);
    ElementTree::read(window)
}

/// `state` drawn from `library` at `profile`, and the `App` that drove it.
pub(crate) fn draw(state: State, library: &TestLibrary, profile: &Profile) -> (AppWindow, App) {
    let (mut app, videos) = match state.folders(library) {
        Some(folders) => app_over_roots(library, &folders),
        None => (
            App::new(&library.folder, Some(library.home.path())),
            library.videos.clone(),
        ),
    };
    let window = browse(&mut app, profile, |app| state.drive(app, &videos));
    (window, app)
}

/// `folders` of `library`'s home as the roots of an app, scanned and then driven by `actions`,
/// drawn at `profile`: the home screen of a library of those roots.
pub(crate) fn draw_roots(
    library: &TestLibrary,
    folders: &[PathBuf],
    profile: &Profile,
    actions: &[Action],
) -> (AppWindow, App) {
    let (mut app, videos) = app_over_roots(library, folders);
    let window = browse(&mut app, profile, |app| {
        app.finish_scan(videos);
        press(app, actions);
    });
    (window, app)
}

/// An app over `folders` as its roots, with the home folder of `library`, and the videos that a
/// scan of them finds.
pub(crate) fn app_over_roots(library: &TestLibrary, folders: &[PathBuf]) -> (App, Vec<Video>) {
    let arguments = iter::once(OsString::from("shuriken"))
        .chain(folders.iter().map(|folder| folder.clone().into_os_string()));
    let roots = library::roots(arguments, |_| None).expect("a root can be read");
    let scan = library::scan_roots(&roots.folders);
    let app = App::with_roots(&roots, Some(library.home.path()));
    (app, scan.videos)
}

/// The window of `app` at `profile`, drawn as `browse_with_models` draws it.
pub(crate) fn browse(app: &mut App, profile: &Profile, drive: impl FnOnce(&mut App)) -> AppWindow {
    browse_with_models(app, profile, drive).0
}

/// Gives `app` the browse layout that `window` measures now.
fn take_layout(app: &mut App, window: &AppWindow) {
    ui::take_layout(app, window.get_browse_layout());
}

/// The window of `app` at `profile`, after `drive` has acted on `app` with the browse layout the
/// window measures, then with the layout and the overlay sizes it measures once `app` has written
/// what they are measured from, every animation finished, and the models it shows, so that a test
/// can sync the window again.
pub(crate) fn browse_with_models(
    app: &mut App,
    profile: &Profile,
    drive: impl FnOnce(&mut App),
) -> (AppWindow, BrowseModels) {
    harness::init();
    let window = AppWindow::new().expect("an off-screen AppWindow is created");
    let models = BrowseModels::default();
    models.show_in(&window);
    harness::show_at(&window, profile);
    harness::finish_animations();
    take_layout(app, &window);
    drive(app);
    ui::sync(&window, app, &models);
    // Slint fills the hint rows' repeaters only once it walks the item tree, as drawing does.
    let _ = harness::snapshot(&window);
    take_layout(app, &window);
    app.set_overlay_sizes(window.get_overlay_sizes().into());
    ui::sync(&window, app, &models);
    harness::finish_animations();
    (window, models)
}

#[test]
fn select_series_moves_left_to_a_series_before_the_selection() {
    let tv_1080 = xtask::profiles::profile("tv-1080").unwrap();
    let library = test_library();
    let mut app = App::new(&library.folder, Some(library.home.path()));

    let _window = browse(&mut app, tv_1080, |app| {
        app.finish_scan(library.videos.clone());
        select_series(app, "Pokémon");
        assert_eq!(app.selected_name(), "Pokémon");
        select_series(app, "Mushoku Tensei");
    });

    assert_eq!(app.selected_name(), "Mushoku Tensei");
}

#[test]
fn browse_with_models_returns_the_models_the_window_shows() {
    let tv_1080 = xtask::profiles::profile("tv-1080").unwrap();
    let library = test_library();
    let mut app = App::new(&library.folder, Some(library.home.path()));
    let (window, models) = browse_with_models(&mut app, tv_1080, |app| {
        app.finish_scan(library.videos.clone());
        select_series(app, "Chainsaw Man");
    });

    select_series(&mut app, "Blue Lock");
    ui::sync(&window, &app, &models);

    let shown: Vec<String> = window
        .get_cards()
        .iter()
        .map(|card| card.title.to_string())
        .collect();
    let expected: Vec<String> = app.cards().into_iter().map(|card| card.title).collect();
    assert_eq!(expected.len(), 2);
    assert_eq!(shown, expected);
}

#[test]
fn an_anime_video_lies_in_the_anime_folder_and_is_reported_from_the_scan_root() {
    let library = test_library_with_a_shelf();

    let video = library.anime_video("A Series/Season 2/Episode 01.mkv", 42);

    assert_in_the_shelf(&library, &video);
    assert_eq!(
        video.path,
        library.anime.join("A Series/Season 2/Episode 01.mkv")
    );
    assert_eq!(video.name, "Episode 01.mkv");
    assert_eq!(video.size, 42);
    assert_eq!(
        library.folder.join(&video.folder),
        library.anime.join("A Series/Season 2")
    );
}

#[test]
fn the_test_library_lies_in_the_demo_librarys_folder_of_its_temporary_home() {
    let library = test_library();

    assert_eq!(
        library.folder,
        library.home.path().join(".cache/shuriken-demo")
    );
    assert!(library.folder.join("Anime").is_dir());
}

#[test]
fn the_anime_folder_is_the_anime_shelf_folder_that_holds_the_anime_series() {
    let library = test_library();

    assert_eq!(library.anime, library.folder.join("Anime"));
    assert!(library.anime.join(ATTACK_ON_TITAN).is_dir());
    assert!(!library.folder.join(ATTACK_ON_TITAN).exists());
}
