//! The format of one line of the session report.

use super::{Report, WriterMessage, now_unix_secs};
use crate::shows::ReportLine;

const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

impl Report {
    /// Writes `line`, each value of a key in `line.quoted` in double quotes.
    pub fn report_line(&self, line: &ReportLine) {
        let text = format_line(now_unix_secs(), line.label, &line.fields, line.quoted);
        let _ = self.sender.send(WriterMessage::Line(text));
    }
}

/// Formats one report line: `HH:MM:SS UTC  <label>: key=value key=value ...`.
///
/// A value is in double quotes when it holds a space or its key is in `quoted`, and a `"` inside
/// it is written as `'`.
#[must_use]
pub(super) fn format_line<K: AsRef<str>, V: AsRef<str>>(
    unix_secs: u64,
    label: &str,
    fields: &[(K, V)],
    quoted: &[&str],
) -> String {
    let secs_of_day = unix_secs % SECONDS_PER_DAY;
    let mut line = format!(
        "{:02}:{:02}:{:02} UTC  {label}:",
        secs_of_day / 3600,
        secs_of_day / 60 % 60,
        secs_of_day % 60
    );
    for (key, value) in fields {
        let key = key.as_ref();
        let value: String = value
            .as_ref()
            .chars()
            .map(|c| match c {
                '"' => '\'',
                c if c.is_control() => ' ',
                c => c,
            })
            .collect();
        if value.contains(' ') || quoted.contains(&key) {
            line.push_str(&format!(" {key}=\"{value}\""));
        } else {
            line.push_str(&format!(" {key}={value}"));
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_has_utc_time_label_and_fields_with_spaced_values_quoted() {
        let line = format_line(65, "auto", &[("codec", "hevc"), ("title", "A B")], &[]);
        assert_eq!(line, "00:01:05 UTC  auto: codec=hevc title=\"A B\"");
    }

    #[test]
    fn line_time_is_the_time_of_day() {
        let line = format_line(
            3 * SECONDS_PER_DAY + 22 * 3600 + 36 * 60 + 9,
            "stop",
            &[("cpu", "12")],
            &[],
        );
        assert_eq!(line, "22:36:09 UTC  stop: cpu=12");
    }

    #[test]
    fn line_without_fields_ends_after_the_label() {
        let line = format_line(0, "startup", &[] as &[(&str, &str)], &[]);
        assert_eq!(line, "00:00:00 UTC  startup:");
    }

    #[test]
    fn a_quoted_key_is_in_double_quotes_without_a_space() {
        let fields = [("index", "4"), ("title", "Epilogue"), ("from", "1.00")];

        let line = format_line(0, "chapter", &fields, &["title"]);

        assert_eq!(
            line,
            "00:00:00 UTC  chapter: index=4 title=\"Epilogue\" from=1.00"
        );
    }

    #[test]
    fn a_double_quote_in_a_value_is_written_as_an_apostrophe() {
        let bare = format_line(0, "shelf", &[("name", "A\"B")], &[]);
        let quoted = format_line(0, "chapter", &[("title", "Say \"hi\"")], &["title"]);

        assert_eq!(bare, "00:00:00 UTC  shelf: name=A'B");
        assert_eq!(quoted, "00:00:00 UTC  chapter: title=\"Say 'hi'\"");
    }
}
