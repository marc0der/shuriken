//! The roots an app reads, and the texts that name them: the header's count and folder, and the
//! messages shown in place of the browse screen (`specs/001-steel-thread.md`, FR-3).

use std::path::Path;

use super::App;
use crate::library::Roots;
use crate::shows::{ReportLine, Shows};

impl App {
    /// An app over every root of `roots`, with its first unreadable root as the error the browse
    /// screen shows until a playback starts (`specs/025-library-shelves.md`, FR-1).
    #[must_use]
    pub fn with_roots(roots: &Roots, home: Option<&Path>) -> Self {
        Self {
            roots: roots.folders.clone(),
            error: roots.unreadable.first().map(ToString::to_string),
            // `new` fills `roots` with its one folder, which `roots` above replaces.
            ..Self::new(Path::new(""), home)
        }
    }

    /// The text shown in place of the browse screen, if any.
    #[must_use]
    pub fn message(&self) -> Option<String> {
        match &self.videos {
            None => Some(format!("Scanning {}…", self.header_folder())),
            Some(videos) if videos.is_empty() => {
                Some(format!("No videos were found in {}", self.header_folder()))
            }
            Some(_) => None,
        }
    }

    /// The counts of series and films the header shows after the media folder, once a scan has
    /// finished.
    #[must_use]
    pub fn header_count(&self) -> Option<String> {
        self.shows.as_ref().map(Shows::count_label)
    }

    /// The `library` and `shelf` lines of the session report, and none before a scan has finished.
    #[must_use]
    pub fn library_lines(&self) -> Vec<ReportLine> {
        self.shows
            .as_ref()
            .map_or_else(Vec::new, |shows| shows.report_lines(self.roots.len()))
    }

    /// The only root with a leading home folder written as `~`, or the count of roots when there
    /// are several, as the header and the messages show it.
    ///
    /// With several roots, `<n> folders` stands in for the media folder
    /// (`specs/025-library-shelves.md`, FR-16).
    #[must_use]
    pub fn header_folder(&self) -> String {
        let [folder] = self.roots.as_slice() else {
            return format!("{} folders", self.roots.len());
        };
        let below_home = self
            .home
            .as_deref()
            .filter(|home| home.is_absolute() && home.parent().is_some())
            .and_then(|home| folder.strip_prefix(home).ok());
        match below_home {
            Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
            Some(rest) => format!("~/{}", rest.display()),
            None => folder.display().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::PathBuf;

    use super::*;
    use crate::app::Action;
    use crate::library::{FolderError, Video};
    use crate::shows::{LOOSE_SEASON, ReportLine, Series, ShelfKind};

    fn roots_of(folders: &[&str]) -> Roots {
        Roots {
            folders: folders.iter().map(PathBuf::from).collect(),
            unreadable: Vec::new(),
        }
    }

    fn three_roots() -> Roots {
        roots_of(&["/sd/Anime", "/sd/Films", "/sd/TV"])
    }

    fn missing(path: &str) -> FolderError {
        FolderError::Unreadable {
            path: PathBuf::from(path),
            source: io::Error::from(io::ErrorKind::NotFound),
        }
    }

    fn episode_of_the_first_root() -> Video {
        Video::new(
            Path::new("/sd/Anime"),
            PathBuf::from("/sd/Anime/Show/Season 1/Show - 01.mkv"),
            0,
        )
    }

    const MEGABYTES_AND_A_HALF: u64 = 1_572_864;

    /// An app over one root, `/sd/Films`, scanned with a video of each of `files`, which name a
    /// path below the root.
    fn films_app(files: &[(&str, u64)]) -> App {
        let root = Path::new("/sd/Films");
        let mut app = App::with_roots(&roots_of(&["/sd/Films"]), None);
        app.finish_scan(
            files
                .iter()
                .map(|&(path, size)| Video::new(root, root.join(path), size))
                .collect(),
        );
        app
    }

    fn row(app: &App) -> &[Series] {
        &app.shows().unwrap().series
    }

    #[test]
    fn several_roots_give_their_count_as_the_header_folder() {
        let app = App::with_roots(&three_roots(), Some(Path::new("/sd")));

        assert_eq!(app.header_folder(), "3 folders");
    }

    #[test]
    fn one_root_of_with_roots_keeps_its_folder_in_the_header() {
        let app = App::with_roots(&roots_of(&["/home/me/Videos"]), Some(Path::new("/home/me")));

        assert_eq!(app.header_folder(), "~/Videos");
    }

    #[test]
    fn several_roots_name_their_count_in_both_messages() {
        let mut app = App::with_roots(&three_roots(), None);

        assert_eq!(app.message().as_deref(), Some("Scanning 3 folders…"));

        app.finish_scan(Vec::new());

        assert_eq!(
            app.message().as_deref(),
            Some("No videos were found in 3 folders")
        );
    }

    #[test]
    fn several_roots_are_one_shelf_each_in_command_line_order() {
        let mut app = App::with_roots(&three_roots(), None);

        app.finish_scan(vec![episode_of_the_first_root()]);

        let shelves = &app.shows().unwrap().shelves;
        let names: Vec<&str> = shelves.iter().map(|shelf| shelf.name.as_str()).collect();
        assert_eq!(names, ["Anime", "Films", "TV"]);
        assert!(
            shelves
                .iter()
                .all(|shelf| matches!(shelf.kind, ShelfKind::Series))
        );
        assert_eq!(shelves[0].items, 0..1);
    }

    #[test]
    fn several_roots_show_the_first_unreadable_one_as_the_banner_until_a_playback_starts() {
        let roots = Roots {
            unreadable: vec![missing("/sd/Films"), missing("/sd/TV")],
            ..three_roots()
        };
        let mut app = App::with_roots(&roots, None);
        let reason = io::Error::from(io::ErrorKind::NotFound);
        let banner = format!("/sd/Films: {reason}");
        assert_eq!(app.error(), Some(banner.as_str()));

        app.finish_scan(vec![episode_of_the_first_root()]);
        assert_eq!(app.error(), Some(banner.as_str()));

        let _ = app.handle(Action::Down);
        let _ = app.handle(Action::Confirm);

        assert!(app.playing().is_some());
        assert_eq!(app.error(), None);
    }

    #[test]
    fn several_roots_that_are_all_readable_show_no_banner() {
        let app = App::with_roots(&three_roots(), None);

        assert_eq!(app.error(), None);
    }

    #[test]
    fn film_series_with_a_year_is_named_after_the_title_and_shows_the_year_as_its_meta() {
        let app = films_app(&[(
            "Castle in the Sky (1986) RM (1080p BluRay x265 Garshasp).mkv",
            MEGABYTES_AND_A_HALF,
        )]);

        let [series] = row(&app) else {
            panic!("one film gives one series");
        };

        assert_eq!(series.name, "Castle in the Sky");
        // The hash of the title; the source name hashes to 1.
        assert_eq!(series.tint, 2);
        assert_eq!(
            (series.meta.as_str(), series.short_meta.as_str()),
            ("1986", "1986")
        );
    }

    #[test]
    fn film_series_hold_one_episode_of_the_films_title_in_the_episodes_season() {
        let app = films_app(&[("Akira (1988).mkv", MEGABYTES_AND_A_HALF)]);

        let [series] = row(&app) else {
            panic!("one film gives one series");
        };
        let [season] = series.seasons.as_slice() else {
            panic!("a film series has one season");
        };
        let [episode] = season.episodes.as_slice() else {
            panic!("a film series has one episode");
        };

        assert_eq!(season.name, LOOSE_SEASON);
        assert_eq!(episode.title, "Akira");
        assert_eq!((episode.overline.as_deref(), episode.number), (None, None));
        assert_eq!(episode.meta, "1.5 MB");
        assert_eq!(episode.video, 0);
    }

    #[test]
    fn film_series_without_a_year_show_the_file_size_as_both_metas() {
        let app = films_app(&[("Koe no Katachi - A Silent Voice.mkv", MEGABYTES_AND_A_HALF)]);

        let [series] = row(&app) else {
            panic!("one film gives one series");
        };

        assert_eq!(series.name, "Koe no Katachi - A Silent Voice");
        assert_eq!(
            (series.meta.as_str(), series.short_meta.as_str()),
            ("1.5 MB", "1.5 MB")
        );
    }

    #[test]
    fn film_series_of_a_numbered_name_give_an_episode_with_no_overline_or_number() {
        let app = films_app(&[("Rambo - 2.mkv", MEGABYTES_AND_A_HALF)]);

        let episode = &row(&app)[0].seasons[0].episodes[0];

        assert_eq!(episode.title, "Rambo - 2");
        assert_eq!((episode.overline.as_deref(), episode.number), (None, None));
    }

    #[test]
    fn film_series_leave_out_the_extras_of_a_film_folder() {
        let app = films_app(&[
            ("Akira (1988)/Akira (1988).mkv", MEGABYTES_AND_A_HALF),
            ("Akira (1988)/Extras/Trailer.mkv", MEGABYTES_AND_A_HALF),
        ]);

        let shows = app.shows().unwrap();

        assert_eq!(shows.series.len(), 1);
        assert!(shows.locate(0).is_some(), "the film itself");
        assert_eq!(shows.locate(1), None, "its extra");
    }

    #[test]
    fn film_series_of_one_title_put_the_film_without_a_year_first_then_the_earlier_year() {
        let app = films_app(&[
            ("Dune (2021).mkv", MEGABYTES_AND_A_HALF),
            ("Dune.mkv", MEGABYTES_AND_A_HALF),
            ("Dune (1984).mkv", MEGABYTES_AND_A_HALF),
        ]);

        let names: Vec<&str> = row(&app)
            .iter()
            .map(|series| series.name.as_str())
            .collect();
        let metas: Vec<&str> = row(&app)
            .iter()
            .map(|series| series.meta.as_str())
            .collect();

        assert_eq!(names, ["Dune", "Dune", "Dune"]);
        assert_eq!(metas, ["1.5 MB", "1984", "2021"]);
    }

    /// The header's count after a scan of `/sd/Anime` and `/sd/Films`, with a video at each of
    /// `anime` and `films`, which name paths below their roots.
    fn header_count_after_scanning(anime: &[&str], films: &[&str]) -> Option<String> {
        let mut app = App::with_roots(&roots_of(&["/sd/Anime", "/sd/Films"]), None);
        let videos = [("/sd/Anime", anime), ("/sd/Films", films)]
            .into_iter()
            .flat_map(|(root, paths)| {
                let root = Path::new(root);
                paths
                    .iter()
                    .map(move |path| Video::new(root, root.join(path), 0))
            })
            .collect();
        app.finish_scan(videos);
        app.header_count()
    }

    const TWO_SERIES: [&str; 2] = [
        "Bleach/Season 1/Bleach - 01.mkv",
        "Naruto/Season 1/Naruto - 01.mkv",
    ];

    #[test]
    fn header_count_of_series_only_names_the_series() {
        let count = header_count_after_scanning(&TWO_SERIES, &[]);

        assert_eq!(count.as_deref(), Some(" · 2 series"));
    }

    #[test]
    fn header_count_of_films_only_names_the_films_and_leaves_out_the_series() {
        let count =
            header_count_after_scanning(&[], &["Akira (1988).mkv", "Totoro.mkv", "Ponyo.mkv"]);

        assert_eq!(count.as_deref(), Some(" · 3 films"));
    }

    #[test]
    fn header_count_of_series_and_films_names_both() {
        let count =
            header_count_after_scanning(&TWO_SERIES[..1], &["Akira (1988).mkv", "Totoro.mkv"]);

        assert_eq!(count.as_deref(), Some(" · 1 series · 2 films"));
    }

    #[test]
    fn header_count_of_one_film_is_singular() {
        let count = header_count_after_scanning(&[], &["Akira (1988).mkv"]);

        assert_eq!(count.as_deref(), Some(" · 1 film"));
    }

    #[test]
    fn header_count_of_an_empty_scan_names_no_series() {
        let mut app = App::with_roots(&three_roots(), None);
        assert_eq!(app.header_count(), None);

        app.finish_scan(Vec::new());

        assert_eq!(app.header_count().as_deref(), Some(" · 0 series"));
    }

    fn report_line(label: &'static str, fields: &[(&'static str, &str)]) -> ReportLine {
        ReportLine {
            label,
            fields: fields
                .iter()
                .map(|&(key, value)| (key, value.to_owned()))
                .collect(),
        }
    }

    /// The report lines of an app over `roots`, scanned with a video at each of `files`, which
    /// name a root and a path below it.
    fn library_lines_after_scanning(roots: &[&str], files: &[(&str, &str)]) -> Vec<ReportLine> {
        let mut app = App::with_roots(&roots_of(roots), None);
        app.finish_scan(
            files
                .iter()
                .map(|&(root, path)| Video::new(Path::new(root), Path::new(root).join(path), 0))
                .collect(),
        );
        app.library_lines()
    }

    #[test]
    fn library_lines_of_three_roots_name_a_films_shelf_and_an_empty_shelf() {
        let lines = library_lines_after_scanning(
            &["/sd/Anime", "/sd/Anime Films", "/sd/TV"],
            &[
                ("/sd/Anime", "Bleach/Season 1/Bleach - 01.mkv"),
                ("/sd/Anime Films", "Akira (1988).mkv"),
                ("/sd/Anime Films", "Totoro.mkv"),
            ],
        );

        assert_eq!(
            lines,
            [
                report_line(
                    "library",
                    &[
                        ("roots", "3"),
                        ("shelves", "3"),
                        ("series", "1"),
                        ("films", "2")
                    ]
                ),
                report_line(
                    "shelf",
                    &[("name", "Anime"), ("kind", "series"), ("items", "1")]
                ),
                report_line(
                    "shelf",
                    &[("name", "Anime Films"), ("kind", "films"), ("items", "2")]
                ),
                report_line(
                    "shelf",
                    &[("name", "TV"), ("kind", "series"), ("items", "0")]
                ),
            ]
        );
    }

    #[test]
    fn library_lines_of_one_root_of_shelves_count_the_root_once_and_each_shelf() {
        let lines = library_lines_after_scanning(
            &["/sd"],
            &[
                ("/sd", "Anime/Bleach/Season 1/Bleach - 01.mkv"),
                ("/sd", "Films/Akira (1988).mkv"),
            ],
        );

        assert_eq!(
            lines[0],
            report_line(
                "library",
                &[
                    ("roots", "1"),
                    ("shelves", "2"),
                    ("series", "1"),
                    ("films", "1")
                ]
            )
        );
        assert_eq!(lines.len(), 3);
    }

    #[test]
    fn library_lines_are_none_before_a_scan_finishes() {
        let app = App::with_roots(&three_roots(), None);

        assert_eq!(app.library_lines(), []);
    }

    #[test]
    fn library_lines_after_an_empty_scan_name_each_root_as_an_empty_series_shelf() {
        let lines = library_lines_after_scanning(&["/sd/Anime", "/sd/Films"], &[]);

        let empty_shelf = |name| {
            report_line(
                "shelf",
                &[("name", name), ("kind", "series"), ("items", "0")],
            )
        };
        assert_eq!(
            lines,
            [
                report_line(
                    "library",
                    &[
                        ("roots", "2"),
                        ("shelves", "2"),
                        ("series", "0"),
                        ("films", "0")
                    ]
                ),
                empty_shelf("Anime"),
                empty_shelf("Films"),
            ]
        );
    }
}
