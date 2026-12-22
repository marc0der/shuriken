//! `cargo xtask ui-diff`: the comparison of the base commit's Layer A renders with the working
//! tree's (`specs/021-pixel-hashes.md`, FR-7 to FR-12). This part finds the base.

use std::path::Path;
use std::process::Command;

const REMOTE_MAIN_REF: &str = "refs/remotes/origin/main";

#[derive(Debug, thiserror::Error)]
pub enum UiDiffError {
    /// A step failed for a commit, so the message names both (FR-12).
    #[error("cannot {step} at {commit}: {reason}")]
    Step {
        commit: String,
        step: String,
        reason: String,
    },
}

/// A `git` command that runs in `repository`. It drops the variables a Git hook sets, so a run
/// from a hook cannot reach the repository of the hook.
fn git_command(repository: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(repository)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    command
}

/// The trimmed standard output of `git` with `arguments` in `repository`, or why it failed.
fn run_git(repository: &Path, arguments: &[&str]) -> Result<String, String> {
    let output = git_command(repository)
        .args(arguments)
        .output()
        .map_err(|source| format!("cannot start `git`: {source}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        let error = error.trim();
        let mut reason = format!("`git {}` failed ({})", arguments.join(" "), output.status);
        if !error.is_empty() {
            reason = format!("{reason}: {error}");
        }
        return Err(reason);
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// The hash of the commit the working tree is compared with (FR-7): `commit` when given, or else
/// where the branch left `origin/main`, or `main` when the repository has no `origin/main`.
///
/// # Errors
///
/// Returns the step `find the base`, for `commit` or for the branch it looked for, when no such
/// commit exists or `git` fails.
pub fn base(root: &Path, commit: Option<&str>) -> Result<String, UiDiffError> {
    let (named, found) = match commit {
        Some(commit) => (
            commit,
            run_git(
                root,
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    &format!("{commit}^{{commit}}"),
                ],
            ),
        ),
        None => {
            let main =
                if run_git(root, &["rev-parse", "--verify", "--quiet", REMOTE_MAIN_REF]).is_ok() {
                    "origin/main"
                } else {
                    "main"
                };
            (main, run_git(root, &["merge-base", "HEAD", main]))
        }
    };
    found.map_err(|reason| UiDiffError::Step {
        commit: named.to_owned(),
        step: "find the base".to_owned(),
        reason,
    })
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    /// The standard output of a Git command in the given repository, which must pass.
    fn git(repository: &Path, arguments: &[&str]) -> String {
        let output = git_command(repository)
            .args([
                "-c",
                "user.name=Shuriken Tests",
                "-c",
                "user.email=tests@shuriken.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "tag.gpgsign=false",
            ])
            .args(arguments)
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {arguments:?}: {output:?}");
        String::from_utf8(output.stdout).expect("git prints UTF-8")
    }

    fn scratch_repository() -> TempDir {
        let repository = TempDir::new().expect("a temporary folder");
        git(
            repository.path(),
            &["init", "--quiet", "--initial-branch", "main"],
        );
        repository
    }

    /// Commits nothing but a message on the checked-out branch and returns the new commit.
    fn commit(repository: &Path, message: &str) -> String {
        git(
            repository,
            &["commit", "--quiet", "--allow-empty", "--message", message],
        );
        git(repository, &["rev-parse", "HEAD"]).trim().to_owned()
    }

    fn step_error(error: UiDiffError) -> (String, String, String) {
        let UiDiffError::Step {
            commit,
            step,
            reason,
        } = error;
        (commit, step, reason)
    }

    #[test]
    fn base_prefers_origin_main_when_it_is_ahead_of_main() {
        let repository = scratch_repository();
        let path = repository.path();
        commit(path, "on main");
        let origin_main = commit(path, "on origin/main");
        git(path, &["update-ref", REMOTE_MAIN_REF, &origin_main]);
        git(path, &["checkout", "--quiet", "-b", "feature"]);
        commit(path, "on the feature");
        git(path, &["branch", "--force", "main", "HEAD~2"]);

        assert_eq!(base(path, None).unwrap(), origin_main);
    }

    #[test]
    fn base_falls_back_to_main() {
        let repository = scratch_repository();
        let path = repository.path();
        let left_main = commit(path, "where the feature left main");
        git(path, &["checkout", "--quiet", "-b", "feature"]);
        commit(path, "on the feature");
        git(path, &["checkout", "--quiet", "main"]);
        commit(path, "later on main");
        git(path, &["checkout", "--quiet", "feature"]);

        assert_eq!(base(path, None).unwrap(), left_main);
    }

    #[test]
    fn base_is_the_given_commit() {
        let repository = scratch_repository();
        let path = repository.path();
        let first = commit(path, "first");
        let second = commit(path, "second");
        git(
            path,
            &["tag", "--annotate", "--message", "a tag", "v1", &first],
        );

        assert_eq!(base(path, Some(&first)).unwrap(), first);
        assert_eq!(base(path, Some(&first[..8])).unwrap(), first);
        assert_eq!(base(path, Some("HEAD~1")).unwrap(), first);
        assert_eq!(base(path, Some("v1")).unwrap(), first);
        assert_eq!(base(path, Some("HEAD")).unwrap(), second);
    }

    #[test]
    fn base_names_a_missing_commit() {
        let repository = scratch_repository();
        commit(repository.path(), "first");

        let error = base(repository.path(), Some("no-such-commit")).unwrap_err();

        let text = error.to_string();
        let (commit, step, reason) = step_error(error);
        assert_eq!(commit, "no-such-commit");
        assert_eq!(step, "find the base");
        assert!(reason.contains("rev-parse"), "{reason}");
        assert!(text.contains("no-such-commit"), "{text}");
        assert!(text.contains("find the base"), "{text}");
        assert!(text.contains(&reason), "{text}");
    }

    #[test]
    fn the_default_base_names_main_when_there_is_no_main_branch() {
        let repository = TempDir::new().expect("a temporary folder");
        let path = repository.path();
        git(path, &["init", "--quiet", "--initial-branch", "trunk"]);
        commit(path, "first");

        let (commit, step, reason) = step_error(base(path, None).unwrap_err());

        assert_eq!(commit, "main");
        assert_eq!(step, "find the base");
        assert!(reason.contains("merge-base"), "{reason}");
    }

    #[test]
    fn a_git_command_drops_the_variables_a_hook_sets() {
        let command = git_command(Path::new("."));

        let mut dropped: Vec<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect();
        dropped.sort();
        assert_eq!(dropped, ["GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"]);
    }
}
