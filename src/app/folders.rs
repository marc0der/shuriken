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
mod tests;
