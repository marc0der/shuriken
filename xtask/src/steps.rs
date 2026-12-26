//! The steps Layer B plays and takes a screenshot after (`specs/003-ui-test-harness.md`, FR-14).

/// On each line a step name, then the `xdotool` key names it presses, split on spaces.
const STEPS_FILE: &str = include_str!("../ui-steps.txt");

/// A step of a Layer B run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub name: String,
    /// The `xdotool` key names to press, in order; empty for a step that presses none.
    pub keys: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum StepsError {
    #[error("ui-steps.txt line {line}: the step `{name}` is already on line {first_line}")]
    RepeatedName {
        line: usize,
        first_line: usize,
        name: String,
    },
}

/// The steps of `ui-steps.txt`, in the order of the file.
///
/// # Errors
///
/// Returns [`StepsError::RepeatedName`] when two lines name the same step.
pub fn repository() -> Result<Vec<Step>, StepsError> {
    parse(STEPS_FILE)
}

/// Reads one step per line, skipping blank lines and lines that start with `#`.
///
/// # Errors
///
/// Returns [`StepsError::RepeatedName`] naming the line that repeats a step name, and the line
/// that first gave it.
pub fn parse(text: &str) -> Result<Vec<Step>, StepsError> {
    let mut steps: Vec<(usize, Step)> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line_number = index + 1;
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else {
            continue;
        };
        if name.starts_with('#') {
            continue;
        }
        if let Some((first_line, _)) = steps.iter().find(|(_, step)| step.name == name) {
            return Err(StepsError::RepeatedName {
                line: line_number,
                first_line: *first_line,
                name: name.to_owned(),
            });
        }
        let step = Step {
            name: name.to_owned(),
            keys: words.map(str::to_owned).collect(),
        };
        steps.push((line_number, step));
    }
    Ok(steps.into_iter().map(|(_, step)| step).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(name: &str, keys: &[&str]) -> Step {
        Step {
            name: name.to_owned(),
            keys: keys.iter().map(|key| (*key).to_owned()).collect(),
        }
    }

    #[test]
    fn parse_reads_a_name_then_its_keys_on_each_line() {
        let steps = parse("open\nscroll Down Down Page_Down\n").unwrap();

        assert_eq!(
            steps,
            [
                step("open", &[]),
                step("scroll", &["Down", "Down", "Page_Down"])
            ]
        );
    }

    #[test]
    fn parse_skips_blank_lines_and_comments() {
        let steps =
            parse("# the steps\n\nopen\n   \n  # an indented comment\nback Escape\n").unwrap();

        assert_eq!(steps, [step("open", &[]), step("back", &["Escape"])]);
    }

    #[test]
    fn parse_rejects_a_repeated_step_name_naming_its_line() {
        let error = parse("# the steps\nopen\nback Escape\n\nopen Return\n").unwrap_err();

        assert_eq!(
            error,
            StepsError::RepeatedName {
                line: 5,
                first_line: 2,
                name: "open".to_owned(),
            }
        );
        assert_eq!(
            error.to_string(),
            "ui-steps.txt line 5: the step `open` is already on line 2"
        );
    }

    #[test]
    fn repository_holds_browse_playback_and_progress_steps_then_to_continue_and_ask_quit() {
        assert_eq!(
            repository().unwrap(),
            [
                step("start", &[]),
                step("open-series", &["Right", "Return"]),
                step("to-seasons", &["Up"]),
                step("back", &["Escape"]),
                step(
                    "to-long-season",
                    &["Page_Down", "Page_Down", "Right", "Return"]
                ),
                step("page-down", &["Page_Down"]),
                step("to-films", &["Escape", "Down"]),
                step("to-last-page", &["Up", "Page_Down", "Page_Down"]),
                step("play", &["Return", "Return"]),
                step("pause", &["space", "space"]),
                step("pause-info", &["y", "Down"]),
                step("seek", &["Right"]),
                step("resume", &["space", "Escape"]),
                step("stop", &["Escape"]),
                step("mark", &["w"]),
                step("unmark", &["w"]),
                step("to-continue", &["Escape", "Up"]),
                step("ask-quit", &["Escape"]),
            ]
        );
    }
}
