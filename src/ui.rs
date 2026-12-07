//! Slint bindings: the generated `AppWindow` and the code that writes `App` state into it.

use slint::{ModelRc, SharedString, VecModel};

use crate::app::{App, Row};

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

/// Writes the list rows, the list message and the error banner text from `app` into `window`.
pub fn sync(window: &AppWindow, app: &App) {
    let rows: Vec<RowData> = app.visible_rows().into_iter().map(RowData::from).collect();
    window.set_rows(ModelRc::new(VecModel::from(rows)));
    window.set_message(SharedString::from(app.message().unwrap_or_default()));
    window.set_error_text(SharedString::from(app.error().unwrap_or_default()));
}

#[cfg(test)]
mod tests {
    use super::*;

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
