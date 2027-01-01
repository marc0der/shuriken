//! The player's volume level, kept across runs in `player.json`: a bad file never stops startup,
//! the file survives a crash mid-write, and saves run on their own thread.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::diag::Report;
use crate::progress::{self, LoadStatus};

/// The loudest level, in percent, and the level of a run with no kept level.
pub const MAX_LEVEL: u32 = 100;

const PLAYER_FILE: &str = "player.json";
const TEMP_FILE: &str = "player.json.tmp";

#[derive(Debug, Error)]
pub enum VolumeError {
    #[error("cannot read the player file {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot parse the player file {}: {source}", path.display())]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("cannot write the volume to {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
}

/// `player.json` as it is stored. A level outside 0 to `MAX_LEVEL` still reads, to be clamped.
#[derive(Debug, Serialize, Deserialize)]
struct PlayerFile {
    volume: i64,
}

/// What `load` found: the level, how the file read and what to report.
#[derive(Debug)]
pub struct Loaded {
    pub level: u32,
    pub status: LoadStatus,
    pub errors: Vec<VolumeError>,
}

/// Reads the level from `player.json` in `folder`, clamped into 0 to `MAX_LEVEL`. A missing,
/// unreadable or malformed file gives `MAX_LEVEL` and stays where it is.
#[must_use]
pub fn load(folder: &Path) -> Loaded {
    let path = folder.join(PLAYER_FILE);
    let (stored, status, error) = match fs::read(&path) {
        Ok(bytes) => match serde_json::from_slice::<PlayerFile>(&bytes) {
            Ok(stored) => (Some(stored), LoadStatus::Ok, None),
            Err(source) => (
                None,
                LoadStatus::Unreadable,
                Some(VolumeError::Parse { path, source }),
            ),
        },
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            (None, LoadStatus::Missing, None)
        }
        Err(source) => (
            None,
            LoadStatus::Unreadable,
            Some(VolumeError::Read { path, source }),
        ),
    };
    Loaded {
        level: stored.map_or(MAX_LEVEL, |stored| clamp_level(stored.volume)),
        status,
        errors: error.into_iter().collect(),
    }
}

/// Reads the kept volume from `data_dir`. Without a data folder, it is `MAX_LEVEL` and `Missing`.
#[must_use]
pub fn load_or_missing(data_dir: Option<&Path>) -> Loaded {
    data_dir.map_or_else(
        || Loaded {
            level: MAX_LEVEL,
            status: LoadStatus::Missing,
            errors: Vec::new(),
        },
        load,
    )
}

fn clamp_level(volume: i64) -> u32 {
    u32::try_from(volume.clamp(0, i64::from(MAX_LEVEL))).unwrap_or(MAX_LEVEL)
}

/// Writes `level` to `player.json` in `folder`, creating the folder. The old file stays whole
/// until the new one is on disk, so a crash mid-write loses nothing.
pub fn write(folder: &Path, level: u32) -> Result<(), VolumeError> {
    let stored = PlayerFile {
        volume: i64::from(level),
    };
    progress::write_through_temp(folder, PLAYER_FILE, TEMP_FILE, &stored)
        .map_err(|(path, source)| VolumeError::Write { path, source })
}

/// Writes levels on a thread of its own, which `spawn_saver` starts as the `volume` thread.
pub type Saver = progress::Saver<u32>;

/// Starts the `volume` thread, which writes each level to `player.json` in `folder`, in order.
///
/// Only the run's first failed write goes to `report`. Later levels are still tried.
pub fn spawn_saver(folder: PathBuf, report: Report) -> io::Result<Saver> {
    Saver::spawn("volume", folder, report, |folder, level| {
        write(folder, *level)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diag;

    #[test]
    fn without_a_data_folder_the_volume_is_the_loudest_and_missing() {
        let loaded = load_or_missing(None);

        assert_eq!(loaded.level, MAX_LEVEL);
        assert_eq!(loaded.status, LoadStatus::Missing);
        assert!(loaded.errors.is_empty());
    }

    #[test]
    fn the_volume_is_read_from_the_data_folder() {
        let folder = tempfile::tempdir().expect("a temp folder");
        write(folder.path(), 35).expect("the volume writes");

        let loaded = load_or_missing(Some(folder.path()));

        assert_eq!(loaded.level, 35);
        assert_eq!(loaded.status, LoadStatus::Ok);
    }

    fn names_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .expect("the folder lists")
            .map(|entry| {
                entry
                    .expect("an entry reads")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    fn load_text(text: &str) -> Loaded {
        let folder = tempfile::tempdir().expect("a temp folder");
        fs::write(folder.path().join("player.json"), text).expect("the file writes");
        load(folder.path())
    }

    fn saver_writing_to(folder: &Path, report: Report) -> Saver {
        spawn_saver(folder.to_path_buf(), report).expect("the saver starts")
    }

    fn error_lines_after_flush(report: &Report, report_folder: &Path) -> Vec<String> {
        diag::lines_after_flush(report, report_folder)
            .into_iter()
            .filter(|line| line.contains("  error: "))
            .collect()
    }

    #[test]
    fn a_written_level_reads_back_with_status_ok() {
        let folder = tempfile::tempdir().expect("a temp folder");

        write(folder.path(), 70).expect("the level writes");
        let loaded = load(folder.path());

        assert_eq!(loaded.level, 70);
        assert_eq!(loaded.status, LoadStatus::Ok);
        assert!(loaded.errors.is_empty());
        assert_eq!(names_in(folder.path()), ["player.json"]);
    }

    #[test]
    fn a_written_file_holds_the_level_under_volume() {
        let folder = tempfile::tempdir().expect("a temp folder");

        write(folder.path(), 35).expect("the level writes");

        let text = fs::read_to_string(folder.path().join("player.json")).expect("the file reads");
        let json: serde_json::Value = serde_json::from_str(&text).expect("the file is json");
        assert_eq!(json, serde_json::json!({ "volume": 35 }));
    }

    #[test]
    fn a_level_of_nothing_reads_back_as_nothing() {
        let folder = tempfile::tempdir().expect("a temp folder");

        write(folder.path(), 0).expect("the level writes");

        assert_eq!(load(folder.path()).level, 0);
    }

    #[test]
    fn a_write_creates_the_missing_folder() {
        let parent = tempfile::tempdir().expect("a temp folder");
        let folder = parent.path().join("share").join("shuriken");

        write(&folder, 40).expect("the level writes");

        assert_eq!(names_in(&folder), ["player.json"]);
        assert_eq!(load(&folder).level, 40);
    }

    #[test]
    fn a_write_replaces_the_older_level() {
        let folder = tempfile::tempdir().expect("a temp folder");
        write(folder.path(), 70).expect("the first write");

        write(folder.path(), 65).expect("the second write");

        assert_eq!(load(folder.path()).level, 65);
        assert_eq!(names_in(folder.path()), ["player.json"]);
    }

    #[test]
    fn a_missing_file_gives_the_max_level_with_status_missing_and_nothing_to_report() {
        let folder = tempfile::tempdir().expect("a temp folder");

        let loaded = load(folder.path());

        assert_eq!(loaded.level, MAX_LEVEL);
        assert_eq!(loaded.status, LoadStatus::Missing);
        assert!(loaded.errors.is_empty());
        assert!(names_in(folder.path()).is_empty());
    }

    #[test]
    fn a_missing_folder_loads_as_missing() {
        let parent = tempfile::tempdir().expect("a temp folder");

        let loaded = load(&parent.path().join("never-created"));

        assert_eq!(loaded.level, MAX_LEVEL);
        assert_eq!(loaded.status, LoadStatus::Missing);
        assert!(loaded.errors.is_empty());
    }

    #[test]
    fn a_malformed_file_gives_the_max_level_and_stays_where_it_is() {
        let folder = tempfile::tempdir().expect("a temp folder");
        fs::write(folder.path().join("player.json"), "{ not json").expect("the file writes");

        let loaded = load(folder.path());

        assert_eq!(loaded.level, MAX_LEVEL);
        assert_eq!(loaded.status, LoadStatus::Unreadable);
        assert!(matches!(
            loaded.errors.as_slice(),
            [VolumeError::Parse { .. }]
        ));
        assert_eq!(names_in(folder.path()), ["player.json"]);
        let message = loaded.errors[0].to_string();
        assert!(message.starts_with("cannot parse"), "{message}");
        assert!(message.contains("player.json"), "{message}");
    }

    #[test]
    fn a_file_without_a_whole_number_volume_is_malformed() {
        for text in ["{}", r#"{"volume": "loud"}"#, r#"{"volume": 70.5}"#, "70"] {
            let loaded = load_text(text);

            assert_eq!(loaded.level, MAX_LEVEL, "{text}");
            assert_eq!(loaded.status, LoadStatus::Unreadable, "{text}");
            assert!(
                matches!(loaded.errors.as_slice(), [VolumeError::Parse { .. }]),
                "{text}"
            );
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_gives_the_max_level_and_is_reported() {
        let folder = tempfile::tempdir().expect("a temp folder");
        fs::create_dir(folder.path().join("player.json")).expect("a folder in its place");

        let loaded = load(folder.path());

        assert_eq!(loaded.level, MAX_LEVEL);
        assert_eq!(loaded.status, LoadStatus::Unreadable);
        assert!(matches!(
            loaded.errors.as_slice(),
            [VolumeError::Read { .. }]
        ));
        assert!(folder.path().join("player.json").is_dir());
    }

    #[test]
    fn a_level_above_the_max_is_clamped_to_it() {
        let loaded = load_text(r#"{"volume": 250}"#);

        assert_eq!(loaded.level, MAX_LEVEL);
        assert_eq!(loaded.status, LoadStatus::Ok);
        assert!(loaded.errors.is_empty());
    }

    #[test]
    fn a_level_below_nothing_is_clamped_to_nothing() {
        let loaded = load_text(r#"{"volume": -5}"#);

        assert_eq!(loaded.level, 0);
        assert_eq!(loaded.status, LoadStatus::Ok);
    }

    #[test]
    fn a_failed_rename_removes_its_temp_file() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let blocked = folder.path().join("player.json");
        fs::create_dir(&blocked).expect("a folder in the way");

        let error = write(folder.path(), 70).expect_err("the write fails");

        assert!(matches!(&error, VolumeError::Write { path, .. } if path == &blocked));
        assert_eq!(names_in(folder.path()), ["player.json"]);
    }

    #[test]
    fn a_failed_write_keeps_the_older_level() {
        let folder = tempfile::tempdir().expect("a temp folder");
        write(folder.path(), 70).expect("the first write");
        fs::create_dir(folder.path().join("player.json.tmp")).expect("a folder in the way");

        write(folder.path(), 20).expect_err("the second write fails");

        assert_eq!(load(folder.path()).level, 70);
    }

    #[test]
    fn a_flushed_level_is_on_disk_and_the_last_saved_wins() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let saver = saver_writing_to(folder.path(), Report::create(Some(report_folder.path())));

        for level in [90, 85, 80] {
            saver.save(level);
        }
        saver.flush();

        assert_eq!(load(folder.path()).level, 80);
    }

    #[test]
    fn two_failed_writes_give_one_error_line() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));
        fs::create_dir(folder.path().join("player.json")).expect("a folder in the way");
        let saver = saver_writing_to(folder.path(), report.clone());

        saver.save(95);
        saver.save(90);
        saver.flush();

        let lines = error_lines_after_flush(&report, report_folder.path());
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("player.json"), "{}", lines[0]);
    }

    #[test]
    fn a_save_after_a_failed_one_is_still_written() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));
        let blocked = folder.path().join("player.json");
        fs::create_dir(&blocked).expect("a folder in the way");
        let saver = saver_writing_to(folder.path(), report.clone());
        saver.save(95);
        saver.flush();
        fs::remove_dir(&blocked).expect("the way clears");

        saver.save(90);
        saver.flush();

        assert_eq!(load(folder.path()).level, 90);
        let lines = error_lines_after_flush(&report, report_folder.path());
        assert_eq!(lines.len(), 1, "{lines:?}");
    }
}
