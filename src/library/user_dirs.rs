//! The Videos folder: the folder `XDG_VIDEOS_DIR` names in `user-dirs.dirs`.

use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

const VIDEOS_KEY: &[u8] = b"XDG_VIDEOS_DIR=";
const HOME_PREFIX: &[u8] = b"$HOME/";

/// The Videos folder `user-dirs.dirs` names, or `None` when none is configured. The file is read
/// under `XDG_CONFIG_HOME`, or under `.config` in `HOME` when that is unset or empty.
#[must_use]
pub(super) fn videos_folder(lookup: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let non_empty = |name: &str| {
        lookup(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let home = non_empty("HOME");
    let config_home =
        non_empty("XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|home| home.join(".config")))?;
    let user_dirs = fs::read(config_home.join("user-dirs.dirs")).ok()?;
    videos_dir(&user_dirs, home.as_deref())
}

/// The folder the last `XDG_VIDEOS_DIR=` line names, as xdg-user-dirs writes it: a quoted
/// `$HOME/` or absolute path. The home folder itself is how xdg-user-dirs marks a disabled folder.
fn videos_dir(user_dirs: &[u8], home: Option<&Path>) -> Option<PathBuf> {
    let line = user_dirs
        .rsplit(|&byte| byte == b'\n')
        .find_map(|line| line.trim_ascii_start().strip_prefix(VIDEOS_KEY))?;
    let value = quoted_value(line)?;
    let folder = if let Some(below_home) = value.strip_prefix(HOME_PREFIX) {
        let home = home?.as_os_str().as_bytes();
        PathBuf::from(OsString::from_vec([home, b"/", below_home].concat()))
    } else if value.starts_with(b"/") {
        PathBuf::from(OsString::from_vec(value))
    } else {
        return None;
    };
    (Some(folder.as_path()) != home).then_some(folder)
}

/// The text between an opening double quote and the next unescaped one, with each `\` escape read.
fn quoted_value(text: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = text.strip_prefix(b"\"")?.iter();
    let mut value = Vec::new();
    while let Some(&byte) = bytes.next() {
        match byte {
            b'"' => return Some(value),
            b'\\' => value.push(*bytes.next()?),
            _ => value.push(byte),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/home/me";

    fn videos_dir_in(user_dirs: &str) -> Option<PathBuf> {
        videos_dir(user_dirs.as_bytes(), Some(Path::new(HOME)))
    }

    fn lookup_in(vars: &[(&str, &Path)]) -> impl Fn(&str) -> Option<OsString> + use<> {
        let vars: Vec<(String, OsString)> = vars
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.as_os_str().to_owned()))
            .collect();
        move |name| {
            vars.iter()
                .find(|(var, _)| var == name)
                .map(|(_, value)| value.clone())
        }
    }

    fn write_user_dirs(config_home: &Path, videos_line: &str) {
        fs::create_dir_all(config_home).unwrap();
        fs::write(
            config_home.join("user-dirs.dirs"),
            format!("XDG_MUSIC_DIR=\"$HOME/Music\"\n{videos_line}\n"),
        )
        .unwrap();
    }

    #[test]
    fn the_last_videos_line_wins() {
        let user_dirs = "XDG_VIDEOS_DIR=\"$HOME/Old\"\n\
                         XDG_DESKTOP_DIR=\"$HOME/Desktop\"\n\
                         XDG_VIDEOS_DIR=\"$HOME/Videos\"\n";
        assert_eq!(
            videos_dir_in(user_dirs),
            Some(PathBuf::from("/home/me/Videos"))
        );
    }

    #[test]
    fn an_indented_videos_line_counts() {
        assert_eq!(
            videos_dir_in("\t XDG_VIDEOS_DIR=\"$HOME/Videos\""),
            Some(PathBuf::from("/home/me/Videos"))
        );
    }

    #[test]
    fn other_lines_and_comments_name_no_videos_folder() {
        let user_dirs = "# XDG_VIDEOS_DIR=\"$HOME/Commented\"\n\
                         XDG_MUSIC_DIR=\"$HOME/Music\"\n\
                         MY_XDG_VIDEOS_DIR=\"$HOME/Other\"\n";
        assert_eq!(videos_dir_in(user_dirs), None);
    }

    #[test]
    fn a_backslash_escapes_the_next_character_of_the_quoted_value() {
        let user_dirs = r#"XDG_VIDEOS_DIR="$HOME/My \"Films\" \\ Shows" # trailing text"#;
        assert_eq!(
            videos_dir_in(user_dirs),
            Some(PathBuf::from(r#"/home/me/My "Films" \ Shows"#))
        );
    }

    #[test]
    fn a_value_without_both_quotes_names_no_videos_folder() {
        assert_eq!(videos_dir_in("XDG_VIDEOS_DIR=$HOME/Videos"), None);
        assert_eq!(videos_dir_in("XDG_VIDEOS_DIR=\"$HOME/Videos"), None);
        assert_eq!(videos_dir_in("XDG_VIDEOS_DIR=\"$HOME/Videos\\\""), None);
    }

    #[test]
    fn a_home_value_is_joined_to_the_home_folder() {
        assert_eq!(
            videos_dir_in("XDG_VIDEOS_DIR=\"$HOME/Media/Videos\""),
            Some(PathBuf::from("/home/me/Media/Videos"))
        );
        assert_eq!(
            videos_dir_in("XDG_VIDEOS_DIR=\"$HOME//Videos\""),
            Some(PathBuf::from("/home/me/Videos"))
        );
    }

    #[test]
    fn an_absolute_value_is_kept() {
        assert_eq!(
            videos_dir_in("XDG_VIDEOS_DIR=\"/run/media/me/card/Videos\""),
            Some(PathBuf::from("/run/media/me/card/Videos"))
        );
    }

    #[test]
    fn a_relative_or_other_value_names_no_videos_folder() {
        assert_eq!(videos_dir_in("XDG_VIDEOS_DIR=\"Videos\""), None);
        assert_eq!(videos_dir_in("XDG_VIDEOS_DIR=\"$HOME\""), None);
        assert_eq!(videos_dir_in("XDG_VIDEOS_DIR=\"$USER/Videos\""), None);
        assert_eq!(videos_dir_in("XDG_VIDEOS_DIR=\"\""), None);
    }

    #[test]
    fn the_home_folder_itself_names_no_videos_folder() {
        assert_eq!(videos_dir_in("XDG_VIDEOS_DIR=\"$HOME/\""), None);
        assert_eq!(videos_dir_in("XDG_VIDEOS_DIR=\"/home/me\""), None);
        assert_eq!(videos_dir_in("XDG_VIDEOS_DIR=\"/home/me/\""), None);
    }

    #[test]
    fn a_home_value_without_a_home_folder_names_no_videos_folder() {
        assert_eq!(videos_dir(b"XDG_VIDEOS_DIR=\"$HOME/Videos\"", None), None);
        assert_eq!(
            videos_dir(b"XDG_VIDEOS_DIR=\"/media/Videos\"", None),
            Some(PathBuf::from("/media/Videos"))
        );
    }

    #[test]
    fn videos_folder_reads_user_dirs_under_xdg_config_home() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let config_home = root.path().join("config");
        write_user_dirs(&config_home, "XDG_VIDEOS_DIR=\"$HOME/Films\"");
        write_user_dirs(&home.join(".config"), "XDG_VIDEOS_DIR=\"$HOME/Ignored\"");

        let lookup = lookup_in(&[("XDG_CONFIG_HOME", &config_home), ("HOME", &home)]);

        assert_eq!(videos_folder(lookup), Some(home.join("Films")));
    }

    #[test]
    fn videos_folder_falls_back_to_config_in_home_when_xdg_config_home_is_unset() {
        let home = tempfile::tempdir().unwrap();
        write_user_dirs(
            &home.path().join(".config"),
            "XDG_VIDEOS_DIR=\"$HOME/Videos\"",
        );

        let lookup = lookup_in(&[("HOME", home.path())]);

        assert_eq!(videos_folder(lookup), Some(home.path().join("Videos")));
    }

    #[test]
    fn videos_folder_falls_back_to_config_in_home_when_xdg_config_home_is_empty() {
        let home = tempfile::tempdir().unwrap();
        write_user_dirs(
            &home.path().join(".config"),
            "XDG_VIDEOS_DIR=\"$HOME/Videos\"",
        );

        let lookup = lookup_in(&[("XDG_CONFIG_HOME", Path::new("")), ("HOME", home.path())]);

        assert_eq!(videos_folder(lookup), Some(home.path().join("Videos")));
    }

    #[test]
    fn videos_folder_is_none_without_a_user_dirs_file() {
        let home = tempfile::tempdir().unwrap();

        let lookup = lookup_in(&[("HOME", home.path())]);

        assert_eq!(videos_folder(lookup), None);
    }

    #[test]
    fn videos_folder_is_none_without_xdg_config_home_or_home() {
        assert_eq!(videos_folder(lookup_in(&[])), None);
    }

    #[test]
    fn videos_folder_keeps_an_absolute_value_without_a_home_folder() {
        let config_home = tempfile::tempdir().unwrap();
        write_user_dirs(config_home.path(), "XDG_VIDEOS_DIR=\"/media/Videos\"");

        let lookup = lookup_in(&[("XDG_CONFIG_HOME", config_home.path())]);

        assert_eq!(videos_folder(lookup), Some(PathBuf::from("/media/Videos")));
    }
}
