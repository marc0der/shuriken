//! The session report: its line format, its folder and the values it records.

use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use thiserror::Error;

const SECONDS_PER_DAY: u64 = 24 * 60 * 60;

const REPORT_FILE: &str = "session-report.txt";
const MPV_LOG_FILE: &str = "mpv.log";
const FLUSH_TIMEOUT: Duration = Duration::from_millis(500);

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

/// The session report. Lines go to a writer thread, so no caller waits on the disk.
#[derive(Debug, Clone)]
pub struct Report {
    sender: mpsc::Sender<WriterMessage>,
}

#[derive(Debug)]
enum WriterMessage {
    Line(String),
    Error { text: String, line: String },
    Flush(mpsc::Sender<()>),
}

#[derive(Debug, Error)]
enum ReportError {
    #[error("no folder for the session report: XDG_DATA_HOME and HOME are unset")]
    NoFolder,
    #[error("{}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
}

impl ReportError {
    fn io(path: &Path, source: io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

impl Report {
    /// Replaces `session-report.txt` and `mpv.log` in `folder`, creating the folder first.
    ///
    /// Without a folder, or when a file cannot be written, errors still reach stderr.
    #[must_use]
    pub fn create(folder: Option<&Path>) -> Self {
        Self::create_with(folder, io::stderr())
    }

    fn create_with(folder: Option<&Path>, stderr: impl Write + Send + 'static) -> Self {
        let mut writer = ReportWriter::open(folder, stderr);
        let (sender, receiver) = mpsc::channel();
        let spawned = thread::Builder::new()
            .name("report".to_owned())
            .spawn(move || {
                for message in receiver {
                    writer.handle(message);
                }
            });
        if let Err(error) = spawned {
            eprintln!("Error: session report writer: {error}");
        }
        Self { sender }
    }

    /// Writes `<label>: key=value ...` with the current time.
    pub fn line<K: AsRef<str>, V: AsRef<str>>(&self, label: &str, fields: &[(K, V)]) {
        let line = format_line(now_unix_secs(), label, fields);
        let _ = self.sender.send(WriterMessage::Line(line));
    }

    /// Prints `Error: <text>` to stderr and writes an `error` line with key `message`.
    pub fn error(&self, text: &str) {
        let line = format_line(now_unix_secs(), "error", &[("message", text)]);
        let message = WriterMessage::Error {
            text: text.to_owned(),
            line,
        };
        if self.sender.send(message).is_err() {
            eprintln!("Error: {text}");
        }
    }

    /// Waits up to 500 ms for the writer to handle everything sent before this call.
    pub fn flush(&self) {
        let (done, finished) = mpsc::channel();
        if self.sender.send(WriterMessage::Flush(done)).is_ok() {
            let _ = finished.recv_timeout(FLUSH_TIMEOUT);
        }
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since_epoch| since_epoch.as_secs())
}

#[derive(Debug)]
struct ReportWriter<E> {
    report: Option<(PathBuf, File)>,
    stderr: E,
    failure_reported: bool,
}

impl<E: Write> ReportWriter<E> {
    fn open(folder: Option<&Path>, stderr: E) -> Self {
        let mut writer = Self {
            report: None,
            stderr,
            failure_reported: false,
        };
        match folder {
            Some(folder) => writer.create_files(folder),
            None => writer.report_failure(&ReportError::NoFolder),
        }
        writer
    }

    fn create_files(&mut self, folder: &Path) {
        if let Err(source) = fs::create_dir_all(folder) {
            self.report_failure(&ReportError::io(folder, source));
            return;
        }
        let report = folder.join(REPORT_FILE);
        match File::create(&report) {
            Ok(file) => self.report = Some((report, file)),
            Err(source) => self.report_failure(&ReportError::io(&report, source)),
        }
        let mpv_log = folder.join(MPV_LOG_FILE);
        if let Err(source) = File::create(&mpv_log) {
            self.report_failure(&ReportError::io(&mpv_log, source));
        }
    }

    fn handle(&mut self, message: WriterMessage) {
        match message {
            WriterMessage::Line(line) => self.write(&line),
            WriterMessage::Error { text, line } => {
                let _ = writeln!(self.stderr, "Error: {text}");
                self.write(&line);
            }
            WriterMessage::Flush(done) => {
                let _ = done.send(());
            }
        }
    }

    fn write(&mut self, line: &str) {
        let Some((path, file)) = &mut self.report else {
            return;
        };
        let written = file
            .write_all(format!("{line}\n").as_bytes())
            .and_then(|()| file.flush());
        if let Err(source) = written {
            let failure = ReportError::io(path, source);
            self.report_failure(&failure);
        }
    }

    fn report_failure(&mut self, failure: &ReportError) {
        if !self.failure_reported {
            self.failure_reported = true;
            let _ = writeln!(self.stderr, "Error: {failure}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone, Default)]
    struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

    impl SharedBuffer {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    impl Write for SharedBuffer {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn lines_without_time(report: &Path) -> Vec<String> {
        fs::read_to_string(report)
            .unwrap()
            .lines()
            .map(|line| {
                let (time, rest) = line.split_once("  ").unwrap();
                assert!(time.ends_with(" UTC"), "line without a time: {line}");
                rest.to_owned()
            })
            .collect()
    }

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

    #[test]
    fn report_writes_lines_in_order_into_a_new_folder() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("data/shuriken");
        let report = Report::create_with(Some(&folder), SharedBuffer::default());
        report.line("app", &[("version", "0.1.0")]);
        report.error("first failure");
        report.line("scan", &[("files", "3"), ("errors", "0")]);
        report.flush();
        assert_eq!(
            lines_without_time(&folder.join(REPORT_FILE)),
            vec![
                "app: version=0.1.0",
                "error: message=\"first failure\"",
                "scan: files=3 errors=0",
            ]
        );
    }

    #[test]
    fn report_creates_an_empty_mpv_log() {
        let folder = tempfile::tempdir().unwrap();
        let report = Report::create_with(Some(folder.path()), SharedBuffer::default());
        report.line("app", &[("version", "0.1.0")]);
        report.flush();
        assert_eq!(fs::read(folder.path().join(MPV_LOG_FILE)).unwrap(), b"");
    }

    #[test]
    fn report_replaces_the_previous_run_files() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join(REPORT_FILE), "old report\n").unwrap();
        fs::write(folder.path().join(MPV_LOG_FILE), "old log\n").unwrap();
        let report = Report::create_with(Some(folder.path()), SharedBuffer::default());
        report.line("app", &[("version", "0.1.0")]);
        report.flush();
        assert_eq!(
            lines_without_time(&folder.path().join(REPORT_FILE)),
            vec!["app: version=0.1.0"]
        );
        assert_eq!(fs::read(folder.path().join(MPV_LOG_FILE)).unwrap(), b"");
    }

    #[test]
    fn report_error_writes_error_line() {
        let folder = tempfile::tempdir().unwrap();
        let report = Report::create_with(Some(folder.path()), SharedBuffer::default());
        report.error("/media: No such file or directory (os error 2)");
        report.flush();
        let text = fs::read_to_string(folder.path().join(REPORT_FILE)).unwrap();
        assert!(
            text.contains("error: message=\"/media: No such file or directory (os error 2)\""),
            "report: {text}"
        );
    }

    #[test]
    fn report_error_prints_error_to_stderr() {
        let folder = tempfile::tempdir().unwrap();
        let stderr = SharedBuffer::default();
        let report = Report::create_with(Some(folder.path()), stderr.clone());
        report.error("usage: shuriken <media-folder>");
        report.flush();
        assert_eq!(stderr.text(), "Error: usage: shuriken <media-folder>\n");
    }

    #[test]
    fn report_without_folder_prints_the_failure_and_errors_to_stderr() {
        let stderr = SharedBuffer::default();
        let report = Report::create_with(None, stderr.clone());
        report.line("app", &[("version", "0.1.0")]);
        report.error("first");
        report.error("second");
        report.flush();
        assert_eq!(
            stderr.text(),
            "Error: no folder for the session report: XDG_DATA_HOME and HOME are unset\n\
             Error: first\n\
             Error: second\n"
        );
    }

    #[test]
    fn report_folder_that_cannot_be_created_is_printed_to_stderr() {
        let root = tempfile::tempdir().unwrap();
        let blocker = root.path().join("file");
        fs::write(&blocker, "").unwrap();
        let folder = blocker.join("shuriken");
        let stderr = SharedBuffer::default();
        let report = Report::create_with(Some(&folder), stderr.clone());
        report.line("app", &[("version", "0.1.0")]);
        report.error("next");
        report.flush();
        let text = stderr.text();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "stderr: {text}");
        assert!(
            lines[0].starts_with(&format!("Error: {}: ", folder.display())),
            "stderr: {text}"
        );
        assert_eq!(lines[1], "Error: next");
    }

    #[test]
    fn report_write_failure_is_printed_once() {
        let folder = tempfile::tempdir().unwrap();
        let report_path = folder.path().join(REPORT_FILE);
        std::os::unix::fs::symlink("/dev/full", &report_path).unwrap();
        let stderr = SharedBuffer::default();
        let report = Report::create_with(Some(folder.path()), stderr.clone());
        report.line("app", &[("version", "0.1.0")]);
        report.line("env", &[("DISPLAY", "unset")]);
        report.flush();
        assert_eq!(
            stderr.text(),
            format!(
                "Error: {}: No space left on device (os error 28)\n",
                report_path.display()
            )
        );
    }
}
