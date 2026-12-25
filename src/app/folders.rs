//! The roots an app reads, and the texts that name them: the header's count and folder, and the
//! messages shown in place of the browse screen (`specs/001-steel-thread.md`, FR-3).

use std::path::Path;

use super::App;
use super::browse::Browse;
use crate::library::{FolderError, Roots};
use crate::shows::{ReportLine, Shelf, Shows};

impl App {
    /// An app over every root of `roots`, with its first unreadable root as the error the browse
    /// screen shows until a playback starts (`specs/025-library-shelves.md`, FR-1).
    #[must_use]
    pub fn with_roots(roots: &Roots, home: Option<&Path>) -> Self {
        Self {
            roots: roots.folders.clone(),
            error: roots.unreadable.first().map(ToString::to_string),
            browse: Browse::with_root_errors(root_errors(roots)),
            // `new` fills `roots` with its one folder, which `roots` above replaces.
            ..Self::new(Path::new(""), home)
        }
    }

    /// The text shown in place of the browse screen, if any.
    #[must_use]
    pub fn message(&self) -> Option<String> {
        match &self.videos {
            None => Some(format!("Scanning {}…", self.roots_label())),
            Some(videos) if videos.is_empty() => {
                Some(format!("No videos were found in {}", self.roots_label()))
            }
            Some(_) => None,
        }
    }

    /// The counts of series and films the header shows after the media folder, once a scan has
    /// finished, and none while a series page shows.
    #[must_use]
    pub fn header_count(&self) -> Option<String> {
        if self.page_open() {
            return None;
        }
        self.shows.as_ref().map(Shows::count_label)
    }

    /// The `library` and `shelf` lines of the session report, and none before a scan has finished.
    #[must_use]
    pub fn library_lines(&self) -> Vec<ReportLine> {
        self.shows
            .as_ref()
            .map_or_else(Vec::new, |shows| shows.report_lines(self.roots.len()))
    }

    /// What the header shows in place of the media folder: the name of the open series page's
    /// shelf, else the roots' label.
    ///
    /// The shelf's name stands in for the folder and its counts on a series page
    /// (`specs/026-home-screen.md`, FR-16).
    #[must_use]
    pub fn header_folder(&self) -> String {
        self.open_page_shelf()
            .map_or_else(|| self.roots_label(), |shelf| shelf.name.clone())
    }

    /// The shelf of the series whose page shows, if one does.
    fn open_page_shelf(&self) -> Option<&Shelf> {
        if !self.page_open() {
            return None;
        }
        self.shows.as_ref()?.shelf_of(self.selected_series()?)
    }

    /// The only root as `shown_folder` writes it, or the count of roots when there are several,
    /// as the header and the messages show it.
    ///
    /// With several roots, `<n> folders` stands in for the media folder
    /// (`specs/025-library-shelves.md`, FR-16).
    #[must_use]
    fn roots_label(&self) -> String {
        match self.roots.as_slice() {
            [folder] => self.shown_folder(folder),
            roots => format!("{} folders", roots.len()),
        }
    }

    /// `folder` with a leading home folder written as `~`, as the header and the messages show it.
    #[must_use]
    pub(in crate::app) fn shown_folder(&self, folder: &Path) -> String {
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

/// Why each root of `roots` cannot be read, as the error banner shows it, in the order of the
/// roots.
fn root_errors(roots: &Roots) -> Vec<Option<String>> {
    roots
        .folders
        .iter()
        .map(|folder| {
            roots
                .unreadable
                .iter()
                .find(
                    |error| matches!(error, FolderError::Unreadable { path, .. } if path == folder),
                )
                .map(ToString::to_string)
        })
        .collect()
}

#[cfg(test)]
mod tests;
