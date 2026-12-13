//! Reading and writing `progress.json`: the file survives a crash mid-write, a bad file never stops
//! startup, and saves run on their own thread.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use thiserror::Error;

use super::Store;
use crate::diag::Report;

const STORE_FILE: &str = "progress.json";
const BAD_FILE: &str = "progress.json.bad";
const TEMP_FILE: &str = "progress.json.tmp";
const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Error)]
pub enum ProgressError {
    #[error("cannot read the progress file {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot parse the progress file {}: {source}", path.display())]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("cannot move {} aside to {}: {source}", from.display(), to.display())]
    Move {
        from: PathBuf,
        to: PathBuf,
        source: io::Error,
    },
    #[error("cannot write progress to {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
}

/// How the progress file read at startup, as the `progress` report line names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadStatus {
    Ok,
    Missing,
    Unreadable,
}

impl LoadStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Missing => "missing",
            Self::Unreadable => "unreadable",
        }
    }
}

/// What `load_store` found: the store, how the file read, how long it took and what to report.
#[derive(Debug)]
pub struct Loaded {
    pub store: Store,
    pub status: LoadStatus,
    pub millis: u64,
    pub errors: Vec<ProgressError>,
}

/// Reads `progress.json` from `folder`. An unreadable or malformed file is moved aside as
/// `progress.json.bad`, replacing an older one, and the store starts empty.
#[must_use]
pub fn load_store(folder: &Path) -> Loaded {
    let started = Instant::now();
    let path = folder.join(STORE_FILE);
    let mut errors = Vec::new();
    let (store, status) = match fs::read(&path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(store) => (store, LoadStatus::Ok),
            Err(source) => {
                errors.push(ProgressError::Parse {
                    path: path.clone(),
                    source,
                });
                (Store::default(), LoadStatus::Unreadable)
            }
        },
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            (Store::default(), LoadStatus::Missing)
        }
        Err(source) => {
            errors.push(ProgressError::Read {
                path: path.clone(),
                source,
            });
            (Store::default(), LoadStatus::Unreadable)
        }
    };
    if status == LoadStatus::Unreadable {
        let bad = folder.join(BAD_FILE);
        if let Err(source) = fs::rename(&path, &bad) {
            errors.push(ProgressError::Move {
                from: path,
                to: bad,
                source,
            });
        }
    }
    Loaded {
        store,
        status,
        millis: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        errors,
    }
}

/// Writes `store` to `progress.json` in `folder`, creating the folder. The old file stays whole
/// until the new one is on disk, so a crash mid-write loses nothing.
pub fn write_store(folder: &Path, store: &Store) -> Result<(), ProgressError> {
    let temp = folder.join(TEMP_FILE);
    let written = write_through_temp(folder, &temp, store);
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

fn write_through_temp(folder: &Path, temp: &Path, store: &Store) -> Result<(), ProgressError> {
    let write_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source: io::Error| ProgressError::Write { path, source }
    };
    fs::create_dir_all(folder).map_err(write_error(folder))?;
    let json = serde_json::to_string_pretty(store)
        .map_err(io::Error::from)
        .map_err(write_error(temp))?;
    let mut file = File::create(temp).map_err(write_error(temp))?;
    file.write_all(json.as_bytes()).map_err(write_error(temp))?;
    file.sync_all().map_err(write_error(temp))?;
    let path = folder.join(STORE_FILE);
    fs::rename(temp, &path).map_err(write_error(&path))?;
    File::open(folder)
        .and_then(|directory| directory.sync_all())
        .map_err(write_error(folder))
}

/// Writes progress snapshots on the `progress` thread, so a save never waits on the disk.
#[derive(Debug)]
pub struct Saver {
    sender: mpsc::Sender<SaverMessage>,
}

#[derive(Debug)]
enum SaverMessage {
    Save(Arc<Store>),
    Flush(mpsc::Sender<()>),
}

impl Saver {
    /// Starts the `progress` thread, which writes each snapshot to `folder` in order.
    ///
    /// Only the run's first failed write goes to `report`. Later snapshots are still tried.
    pub fn spawn(folder: PathBuf, report: Report) -> io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("progress".to_owned())
            .spawn(move || {
                let mut failure_reported = false;
                for message in receiver {
                    match message {
                        SaverMessage::Save(snapshot) => {
                            if let Err(error) = write_store(&folder, &snapshot)
                                && !failure_reported
                            {
                                failure_reported = true;
                                report.error(&error.to_string());
                            }
                        }
                        SaverMessage::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            })?;
        Ok(Self { sender })
    }

    /// Queues `snapshot` for writing and returns at once.
    pub fn save(&self, snapshot: Arc<Store>) {
        let _ = self.sender.send(SaverMessage::Save(snapshot));
    }

    /// Waits up to 2 s for the writer to handle every snapshot queued before this call.
    pub fn flush(&self) {
        let (done, finished) = mpsc::channel();
        if self.sender.send(SaverMessage::Flush(done)).is_ok() {
            let _ = finished.recv_timeout(FLUSH_TIMEOUT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::Entry;

    fn store_of_two() -> Store {
        let mut store = Store::default();
        *store.entry_mut("Naruto/Season 1/Naruto - 05.mkv") = Entry {
            position: Some(754),
            duration: Some(1_420),
            watched: true,
            played: true,
            last_played: Some(1_765_540_000_123),
        };
        store.entry_mut("Paprika (2006).mkv").watched = true;
        store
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

    #[test]
    fn a_written_store_reads_back_with_status_ok() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let store = store_of_two();

        write_store(folder.path(), &store).expect("the store writes");
        let loaded = load_store(folder.path());

        assert_eq!(loaded.store, store);
        assert_eq!(loaded.status, LoadStatus::Ok);
        assert!(loaded.errors.is_empty());
    }

    #[test]
    fn an_empty_store_reads_back_with_status_ok() {
        let folder = tempfile::tempdir().expect("a temp folder");

        write_store(folder.path(), &Store::default()).expect("the store writes");
        let loaded = load_store(folder.path());

        assert!(loaded.store.is_empty());
        assert_eq!(loaded.status, LoadStatus::Ok);
    }

    #[test]
    fn a_write_creates_the_missing_folder() {
        let parent = tempfile::tempdir().expect("a temp folder");
        let folder = parent.path().join("share").join("shuriken");

        write_store(&folder, &store_of_two()).expect("the store writes");

        assert_eq!(names_in(&folder), ["progress.json"]);
    }

    #[test]
    fn a_write_replaces_the_older_file_and_leaves_no_temp_file() {
        let folder = tempfile::tempdir().expect("a temp folder");
        write_store(folder.path(), &store_of_two()).expect("the first write");
        let mut newer = Store::default();
        newer.entry_mut("Akira (1988).mkv").position = Some(60);

        write_store(folder.path(), &newer).expect("the second write");

        assert_eq!(load_store(folder.path()).store, newer);
        assert_eq!(names_in(folder.path()), ["progress.json"]);
    }

    #[test]
    fn a_written_file_is_pretty_json() {
        let folder = tempfile::tempdir().expect("a temp folder");

        write_store(folder.path(), &store_of_two()).expect("the store writes");

        let text = fs::read_to_string(folder.path().join("progress.json")).expect("the file reads");
        assert!(text.lines().count() > 1, "{text}");
    }

    #[test]
    fn a_missing_file_loads_an_empty_store_with_status_missing_and_nothing_to_report() {
        let folder = tempfile::tempdir().expect("a temp folder");

        let loaded = load_store(folder.path());

        assert!(loaded.store.is_empty());
        assert_eq!(loaded.status, LoadStatus::Missing);
        assert!(loaded.errors.is_empty());
        assert!(names_in(folder.path()).is_empty());
    }

    #[test]
    fn a_missing_folder_loads_as_missing() {
        let parent = tempfile::tempdir().expect("a temp folder");

        let loaded = load_store(&parent.path().join("never-created"));

        assert_eq!(loaded.status, LoadStatus::Missing);
        assert!(loaded.errors.is_empty());
    }

    #[test]
    fn a_malformed_file_loads_empty_and_is_moved_aside() {
        let folder = tempfile::tempdir().expect("a temp folder");
        fs::write(folder.path().join("progress.json"), "{ not json").expect("the file writes");

        let loaded = load_store(folder.path());

        assert!(loaded.store.is_empty());
        assert_eq!(loaded.status, LoadStatus::Unreadable);
        assert!(matches!(
            loaded.errors.as_slice(),
            [ProgressError::Parse { .. }]
        ));
        assert_eq!(names_in(folder.path()), ["progress.json.bad"]);
        assert_eq!(
            fs::read_to_string(folder.path().join("progress.json.bad")).expect("the .bad reads"),
            "{ not json"
        );
    }

    #[test]
    fn a_malformed_file_replaces_an_older_bad_file() {
        let folder = tempfile::tempdir().expect("a temp folder");
        fs::write(folder.path().join("progress.json.bad"), "older").expect("the older .bad writes");
        fs::write(folder.path().join("progress.json"), "newer").expect("the file writes");

        let loaded = load_store(folder.path());

        assert_eq!(loaded.status, LoadStatus::Unreadable);
        assert_eq!(names_in(folder.path()), ["progress.json.bad"]);
        assert_eq!(
            fs::read_to_string(folder.path().join("progress.json.bad")).expect("the .bad reads"),
            "newer"
        );
    }

    #[test]
    fn a_file_of_the_wrong_json_type_is_malformed() {
        let folder = tempfile::tempdir().expect("a temp folder");
        fs::write(folder.path().join("progress.json"), "[1, 2]").expect("the file writes");

        let loaded = load_store(folder.path());

        assert_eq!(loaded.status, LoadStatus::Unreadable);
        assert!(matches!(
            loaded.errors.as_slice(),
            [ProgressError::Parse { .. }]
        ));
    }

    #[test]
    fn a_file_that_cannot_be_read_is_reported_and_moved_aside() {
        let folder = tempfile::tempdir().expect("a temp folder");
        fs::create_dir(folder.path().join("progress.json")).expect("a folder in its place");

        let loaded = load_store(folder.path());

        assert!(loaded.store.is_empty());
        assert_eq!(loaded.status, LoadStatus::Unreadable);
        assert!(matches!(
            loaded.errors.as_slice(),
            [ProgressError::Read { .. }]
        ));
        assert_eq!(names_in(folder.path()), ["progress.json.bad"]);
    }

    #[test]
    fn a_failed_move_is_reported_after_the_parse_error() {
        let folder = tempfile::tempdir().expect("a temp folder");
        fs::write(folder.path().join("progress.json"), "{ not json").expect("the file writes");
        let bad = folder.path().join("progress.json.bad");
        fs::create_dir(&bad).expect("a folder in the way");
        fs::write(bad.join("keep"), "x").expect("the folder fills");

        let loaded = load_store(folder.path());

        assert_eq!(loaded.status, LoadStatus::Unreadable);
        assert!(matches!(
            loaded.errors.as_slice(),
            [ProgressError::Parse { .. }, ProgressError::Move { .. }]
        ));
    }

    #[test]
    fn a_write_into_a_folder_that_is_a_file_fails_with_a_write_error() {
        let parent = tempfile::tempdir().expect("a temp folder");
        let folder = parent.path().join("shuriken");
        fs::write(&folder, "not a folder").expect("the file writes");

        let error = write_store(&folder, &store_of_two()).expect_err("the write fails");

        assert!(matches!(&error, ProgressError::Write { path, .. } if path == &folder));
    }

    #[test]
    fn a_failed_rename_removes_its_temp_file() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let blocked = folder.path().join("progress.json");
        fs::create_dir(&blocked).expect("a folder in the way");

        let error = write_store(folder.path(), &store_of_two()).expect_err("the write fails");

        assert!(matches!(&error, ProgressError::Write { path, .. } if path == &blocked));
        assert_eq!(names_in(folder.path()), ["progress.json"]);
        assert!(blocked.is_dir());
    }

    #[test]
    fn a_failed_write_keeps_the_older_file() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let older = store_of_two();
        write_store(folder.path(), &older).expect("the first write");
        fs::create_dir(folder.path().join("progress.json.tmp")).expect("a folder in the way");

        write_store(folder.path(), &store_with_position(60)).expect_err("the second write fails");

        assert_eq!(load_store(folder.path()).store, older);
    }

    #[test]
    fn load_status_names_are_lower_case() {
        assert_eq!(LoadStatus::Ok.as_str(), "ok");
        assert_eq!(LoadStatus::Missing.as_str(), "missing");
        assert_eq!(LoadStatus::Unreadable.as_str(), "unreadable");
    }

    #[test]
    fn error_messages_name_the_path() {
        let folder = tempfile::tempdir().expect("a temp folder");
        fs::write(folder.path().join("progress.json"), "{").expect("the file writes");

        let loaded = load_store(folder.path());

        let message = loaded.errors[0].to_string();
        assert!(message.contains("progress.json"), "{message}");
        assert!(message.starts_with("cannot parse"), "{message}");
    }

    fn store_with_position(position: u32) -> Arc<Store> {
        let mut store = Store::default();
        store.entry_mut("Akira (1988).mkv").position = Some(position);
        Arc::new(store)
    }

    fn error_lines_after_flush(report: &Report, report_folder: &Path) -> Vec<String> {
        report.flush();
        fs::read_to_string(report_folder.join("session-report.txt"))
            .expect("the report reads")
            .lines()
            .filter(|line| line.contains("  error: "))
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn a_flushed_snapshot_is_on_disk() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let saver = Saver::spawn(
            folder.path().to_path_buf(),
            Report::create(Some(report_folder.path())),
        )
        .expect("the saver starts");
        let snapshot = store_with_position(754);

        saver.save(Arc::clone(&snapshot));
        saver.flush();

        assert_eq!(load_store(folder.path()).store, *snapshot);
    }

    #[test]
    fn snapshots_are_written_in_the_order_they_were_saved() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let saver = Saver::spawn(
            folder.path().to_path_buf(),
            Report::create(Some(report_folder.path())),
        )
        .expect("the saver starts");

        for position in [10, 20, 30] {
            saver.save(store_with_position(position));
        }
        saver.flush();

        assert_eq!(load_store(folder.path()).store, *store_with_position(30));
    }

    #[test]
    fn a_save_creates_the_missing_folder() {
        let parent = tempfile::tempdir().expect("a temp folder");
        let folder = parent.path().join("share").join("shuriken");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let saver = Saver::spawn(folder.clone(), Report::create(Some(report_folder.path())))
            .expect("the saver starts");

        saver.save(store_with_position(5));
        saver.flush();

        assert_eq!(names_in(&folder), ["progress.json"]);
    }

    #[test]
    fn two_failed_writes_give_one_error_line() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));
        fs::create_dir(folder.path().join("progress.json")).expect("a folder in the way");
        let saver =
            Saver::spawn(folder.path().to_path_buf(), report.clone()).expect("the saver starts");

        saver.save(store_with_position(10));
        saver.save(store_with_position(20));
        saver.flush();

        let lines = error_lines_after_flush(&report, report_folder.path());
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("progress.json"), "{}", lines[0]);
    }

    #[test]
    fn a_save_after_a_failed_one_is_still_written_and_not_reported_again() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));
        let blocked = folder.path().join("progress.json");
        fs::create_dir(&blocked).expect("a folder in the way");
        let saver =
            Saver::spawn(folder.path().to_path_buf(), report.clone()).expect("the saver starts");
        saver.save(store_with_position(10));
        saver.flush();
        fs::remove_dir(&blocked).expect("the way clears");

        saver.save(store_with_position(20));
        saver.flush();

        assert_eq!(load_store(folder.path()).store, *store_with_position(20));
        let lines = error_lines_after_flush(&report, report_folder.path());
        assert_eq!(lines.len(), 1, "{lines:?}");
    }

    #[test]
    fn a_second_failure_after_a_good_write_is_not_reported() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let report = Report::create(Some(report_folder.path()));
        let blocked = folder.path().join("progress.json");
        fs::create_dir(&blocked).expect("a folder in the way");
        let saver =
            Saver::spawn(folder.path().to_path_buf(), report.clone()).expect("the saver starts");
        saver.save(store_with_position(10));
        saver.flush();
        fs::remove_dir(&blocked).expect("the way clears");
        saver.save(store_with_position(20));
        saver.flush();
        fs::remove_file(&blocked).expect("the file clears");
        fs::create_dir(&blocked).expect("the way blocks again");

        saver.save(store_with_position(30));
        saver.flush();

        let lines = error_lines_after_flush(&report, report_folder.path());
        assert_eq!(lines.len(), 1, "{lines:?}");
    }

    #[test]
    fn flush_with_nothing_queued_returns() {
        let folder = tempfile::tempdir().expect("a temp folder");
        let report_folder = tempfile::tempdir().expect("a temp folder");
        let saver = Saver::spawn(
            folder.path().to_path_buf(),
            Report::create(Some(report_folder.path())),
        )
        .expect("the saver starts");

        saver.flush();

        assert!(names_in(folder.path()).is_empty());
    }
}
