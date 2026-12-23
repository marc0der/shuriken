//! Running an external program, such as `xdotool` or `ffmpeg`, to its end.

use std::io;
use std::iter;
use std::process::{Command, ExitStatus, Stdio};

#[derive(Debug, thiserror::Error)]
pub(crate) enum ToolError {
    #[error("cannot start `{command}`: {source}")]
    NotStarted { command: String, source: io::Error },
    #[error("`{command}` failed ({status}): {stderr}")]
    Failed {
        command: String,
        status: ExitStatus,
        stderr: String,
    },
    #[error("`{command}` failed ({status})")]
    Ended { command: String, status: ExitStatus },
}

/// The program and arguments of `command`, joined by spaces.
fn command_text(command: &Command) -> String {
    iter::once(command.get_program())
        .chain(command.get_args())
        .map(|word| word.to_string_lossy())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Runs `command` without input and returns its output, failing when it exits non-zero.
pub(crate) fn run(mut command: Command) -> Result<String, ToolError> {
    let command_text = command_text(&command);
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|source| ToolError::NotStarted {
            command: command_text.clone(),
            source,
        })?;
    if !output.status.success() {
        return Err(ToolError::Failed {
            command: command_text,
            status: output.status,
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Runs `command` without input, its output going where this process's goes, failing when it
/// exits non-zero.
pub(crate) fn run_visibly(mut command: Command) -> Result<(), ToolError> {
    let command_text = command_text(&command);
    let status = command
        .stdin(Stdio::null())
        .status()
        .map_err(|source| ToolError::NotStarted {
            command: command_text.clone(),
            source,
        })?;
    if !status.success() {
        return Err(ToolError::Ended {
            command: command_text,
            status,
        });
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;
    use std::path::{Path, PathBuf};

    pub(crate) fn shell(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    /// Writes an executable `sh` script named `name` into `folder`. A child `sh` writes it: a write
    /// handle held here leaks into other tests' forks and fails its run with `ExecutableFileBusy`.
    pub(crate) fn write_script(folder: &Path, name: &str, body: &str) -> PathBuf {
        let script = folder.join(name);
        let mut writer = Command::new("sh")
            .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "write_script"])
            .arg(&script)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = writer.stdin.take().unwrap();
        stdin
            .write_all(format!("#!/bin/sh\n{body}\n").as_bytes())
            .unwrap();
        drop(stdin);
        assert!(writer.wait().unwrap().success(), "{}", script.display());
        script
    }

    #[test]
    fn a_tool_gives_what_it_prints() {
        assert_eq!(run(shell("echo 6291460")).unwrap(), "6291460\n");
    }

    #[test]
    fn a_failing_tool_is_named_with_its_error_output() {
        let error = run(shell("echo no window >&2; exit 1")).unwrap_err();

        let ToolError::Failed {
            command,
            status,
            stderr,
        } = &error
        else {
            panic!("expected a failed tool, got {error:?}");
        };
        assert_eq!(command, "sh -c echo no window >&2; exit 1");
        assert_eq!(status.code(), Some(1));
        assert_eq!(stderr, "no window");
    }

    #[test]
    fn a_visible_tool_that_succeeds_gives_nothing() {
        run_visibly(shell("exit 0")).unwrap();
    }

    #[test]
    fn a_visible_tool_that_fails_is_named_with_its_status() {
        let error = run_visibly(shell("exit 3")).unwrap_err();

        let ToolError::Ended { command, status } = &error else {
            panic!("expected an ended tool, got {error:?}");
        };
        assert_eq!(command, "sh -c exit 3");
        assert_eq!(status.code(), Some(3));
    }

    #[test]
    fn a_visible_tool_that_cannot_start_is_named() {
        let error = run_visibly(Command::new("/nonexistent/flatpak-builder")).unwrap_err();

        assert!(
            matches!(&error, ToolError::NotStarted { command, .. } if command == "/nonexistent/flatpak-builder"),
            "{error:?}"
        );
    }

    #[test]
    fn a_tool_that_cannot_start_is_named() {
        let error = run(Command::new("/nonexistent/xdotool")).unwrap_err();

        assert!(
            matches!(&error, ToolError::NotStarted { command, .. } if command == "/nonexistent/xdotool"),
            "{error:?}"
        );
    }
}
