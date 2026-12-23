//! Helpers that read the GitHub workflows, shared by the test crates that check them.

/// Whether the text has a line that, without its indent, is the given line.
pub(crate) fn has_line(text: &str, line: &str) -> bool {
    text.lines().any(|candidate| candidate.trim() == line)
}

/// The script of the named step of a workflow: the lines of its `run: |` block, without their
/// indent.
pub(crate) fn step_script(workflow: &str, name: &str) -> String {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let heading = format!("- name: {name}");
    let mut lines = workflow
        .lines()
        .skip_while(|line| line.trim() != heading)
        .skip_while(|line| line.trim() != "run: |");
    let Some(run) = lines.next() else {
        return String::new();
    };
    let block: Vec<&str> = lines
        .take_while(|line| line.trim().is_empty() || indent(line) > indent(run))
        .collect();
    let block_indent = block
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| indent(line))
        .min()
        .unwrap_or(0);
    block
        .iter()
        .map(|line| line.get(block_indent..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}
