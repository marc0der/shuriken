//! The session report: its line format, its folder and the values it records.

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

const REPORTED_ENV_VARS: [&str; 6] = [
    "XDG_SESSION_TYPE",
    "XDG_CURRENT_DESKTOP",
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "GAMESCOPE_WAYLAND_DISPLAY",
    "FLATPAK_ID",
];

/// Formats one report line: `HH:MM:SS UTC  <label>: key=value key=value ...`.
#[must_use]
pub fn format_line<K: AsRef<str>, V: AsRef<str>>(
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
        let (key, value) = (key.as_ref(), value.as_ref());
        if value.contains(' ') {
            line.push_str(&format!(" {key}=\"{value}\""));
        } else {
            line.push_str(&format!(" {key}={value}"));
        }
    }
    line
}

/// The report folder: `$XDG_DATA_HOME/shuriken`, else `$HOME/.local/share/shuriken`.
#[must_use]
pub fn data_dir_from(lookup: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let non_empty = |name: &str| lookup(name).filter(|value| !value.is_empty());
    if let Some(data_home) = non_empty("XDG_DATA_HOME") {
        return Some(PathBuf::from(data_home).join("shuriken"));
    }
    non_empty("HOME").map(|home| PathBuf::from(home).join(".local/share/shuriken"))
}

/// The report folder for this process's environment.
#[must_use]
pub fn data_dir() -> Option<PathBuf> {
    data_dir_from(|name| env::var_os(name))
}

/// The environment variables the startup line records, each `unset` when missing.
#[must_use]
pub fn env_fields(lookup: impl Fn(&str) -> Option<OsString>) -> Vec<(&'static str, String)> {
    REPORTED_ENV_VARS
        .iter()
        .map(|&name| {
            let value = lookup(name).map_or_else(
                || "unset".to_owned(),
                |value| value.to_string_lossy().into_owned(),
            );
            (name, value)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup_in(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let vars: Vec<(String, String)> = vars
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        move |name| {
            vars.iter()
                .find(|(var, _)| var == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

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

    #[test]
    fn data_dir_is_under_xdg_data_home_when_set() {
        let lookup = lookup_in(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/me")]);
        assert_eq!(data_dir_from(lookup), Some(PathBuf::from("/data/shuriken")));
    }

    #[test]
    fn data_dir_falls_back_to_home_when_xdg_data_home_is_unset() {
        let lookup = lookup_in(&[("HOME", "/home/me")]);
        assert_eq!(
            data_dir_from(lookup),
            Some(PathBuf::from("/home/me/.local/share/shuriken"))
        );
    }

    #[test]
    fn data_dir_falls_back_to_home_when_xdg_data_home_is_empty() {
        let lookup = lookup_in(&[("XDG_DATA_HOME", ""), ("HOME", "/home/me")]);
        assert_eq!(
            data_dir_from(lookup),
            Some(PathBuf::from("/home/me/.local/share/shuriken"))
        );
    }

    #[test]
    fn data_dir_is_none_without_xdg_data_home_or_home() {
        assert_eq!(data_dir_from(lookup_in(&[])), None);
    }

    #[test]
    fn data_dir_is_none_when_home_is_empty() {
        assert_eq!(data_dir_from(lookup_in(&[("HOME", "")])), None);
    }

    #[test]
    fn env_fields_lists_the_six_variables_with_unset_when_missing() {
        let lookup = lookup_in(&[
            ("XDG_SESSION_TYPE", "wayland"),
            ("WAYLAND_DISPLAY", "gamescope-0"),
            ("FLATPAK_ID", ""),
        ]);
        assert_eq!(
            env_fields(lookup),
            vec![
                ("XDG_SESSION_TYPE", "wayland".to_owned()),
                ("XDG_CURRENT_DESKTOP", "unset".to_owned()),
                ("WAYLAND_DISPLAY", "gamescope-0".to_owned()),
                ("DISPLAY", "unset".to_owned()),
                ("GAMESCOPE_WAYLAND_DISPLAY", "unset".to_owned()),
                ("FLATPAK_ID", String::new()),
            ]
        );
    }
}
