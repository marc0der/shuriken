//! Slint bindings: the generated `AppWindow` and the code that writes `App` state into it.

use slint::{ModelRc, SharedString, VecModel};

use crate::app::{App, Row, Screen};

slint::include_modules!();

impl From<Row> for RowData {
    fn from(row: Row) -> Self {
        Self {
            name: SharedString::from(row.name),
            folder: SharedString::from(row.folder),
            size: SharedString::from(row.size),
            focused: row.focused,
        }
    }
}

/// Writes the list rows, the list message, the error banner text and the playback layer's
/// visibility from `app` into `window`.
pub fn sync(window: &AppWindow, app: &App) {
    let rows: Vec<RowData> = app.visible_rows().into_iter().map(RowData::from).collect();
    window.set_rows(ModelRc::new(VecModel::from(rows)));
    window.set_message(SharedString::from(app.message().unwrap_or_default()));
    window.set_error_text(SharedString::from(app.error().unwrap_or_default()));
    window.set_playing(app.screen() == Screen::Playing);
    window.set_info_visible(app.info_visible());
    window.set_back_visible(app.back_visible());
}

#[cfg(test)]
mod tests {
    use slint::platform::Key;

    use super::*;
    use crate::app::Action;
    use crate::input::map_key;

    fn mapped(key: Key) -> Option<Action> {
        map_key(&char::from(key).to_string())
    }

    #[test]
    fn slint_keys_map_to_their_keyboard_actions() {
        assert_eq!(mapped(Key::UpArrow), Some(Action::Up));
        assert_eq!(mapped(Key::DownArrow), Some(Action::Down));
        assert_eq!(mapped(Key::LeftArrow), Some(Action::Left));
        assert_eq!(mapped(Key::RightArrow), Some(Action::Right));
        assert_eq!(mapped(Key::PageUp), Some(Action::PageUp));
        assert_eq!(mapped(Key::PageDown), Some(Action::PageDown));
        assert_eq!(mapped(Key::Return), Some(Action::Confirm));
        assert_eq!(mapped(Key::Space), Some(Action::Confirm));
        assert_eq!(mapped(Key::Escape), Some(Action::Back));
        assert_eq!(mapped(Key::Backspace), Some(Action::Back));
    }

    #[test]
    fn row_data_keeps_every_row_field() {
        let row = Row {
            name: "Frieren - 10.mkv".to_owned(),
            folder: "Season 1".to_owned(),
            size: "1.2 GB".to_owned(),
            focused: true,
        };

        let data = RowData::from(row);

        assert_eq!(data.name, "Frieren - 10.mkv");
        assert_eq!(data.folder, "Season 1");
        assert_eq!(data.size, "1.2 GB");
        assert!(data.focused);
    }
}
