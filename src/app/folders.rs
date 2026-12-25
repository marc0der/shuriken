//! The texts that name the media folder: the header's count and folder, and the messages shown in
//! place of the browse screen (`specs/001-steel-thread.md`, FR-3).

use super::App;

impl App {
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

    /// The media folder with a leading home folder written as `~`, as the header and the messages
    /// show it.
    #[must_use]
    pub fn header_folder(&self) -> String {
        let below_home = self
            .home
            .as_deref()
            .filter(|home| home.is_absolute() && home.parent().is_some())
            .and_then(|home| self.folder.strip_prefix(home).ok());
        match below_home {
            Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
            Some(rest) => format!("~/{}", rest.display()),
            None => self.folder.display().to_string(),
        }
    }
}
