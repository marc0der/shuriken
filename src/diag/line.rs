//! The format of one line of the session report.

const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

/// Formats one report line: `HH:MM:SS UTC  <label>: key=value key=value ...`.
#[must_use]
pub(super) fn format_line<K: AsRef<str>, V: AsRef<str>>(
    unix_secs: u64,
    label: &str,
    fields: &[(K, V)],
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
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        if value.contains(' ') {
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
        let line = format_line(65, "auto", &[("codec", "hevc"), ("title", "A B")]);
        assert_eq!(line, "00:01:05 UTC  auto: codec=hevc title=\"A B\"");
    }

    #[test]
    fn line_time_is_the_time_of_day() {
        let line = format_line(
            3 * SECONDS_PER_DAY + 22 * 3600 + 36 * 60 + 9,
            "stop",
            &[("cpu", "12")],
        );
        assert_eq!(line, "22:36:09 UTC  stop: cpu=12");
    }

    #[test]
    fn line_without_fields_ends_after_the_label() {
        let line = format_line(0, "startup", &[] as &[(&str, &str)]);
        assert_eq!(line, "00:00:00 UTC  startup:");
    }
}
