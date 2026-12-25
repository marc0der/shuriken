//! The roots an app reads, and the texts that name them: the header's count and folder, and the
//! messages shown in place of the browse screen (`specs/001-steel-thread.md`, FR-3).

use std::path::Path;

use super::App;
use crate::library::Roots;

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

    /// The series count the header shows after the media folder, once a scan has finished.
    #[must_use]
    pub fn header_count(&self) -> Option<String> {
        let shows = self.shows.as_ref()?;
        Some(format!(" · {} series", shows.series.len()))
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
    use crate::shows::ShelfKind;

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
}
