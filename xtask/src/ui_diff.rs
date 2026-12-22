//! `cargo xtask ui-diff`: the comparison of the base commit's Layer A renders with the working
//! tree's (`specs/021-pixel-hashes.md`, FR-7 to FR-12). This part finds the base, checks it out
//! and draws one side through a cargo step it is given.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

const REMOTE_MAIN_REF: &str = "refs/remotes/origin/main";

// Relative, so `git` runs in the repository and no path has to be turned into text.
const CHECKOUT_FOLDER: &str = "target/ui-diff-base/checkout";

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

impl UiDiffError {
    fn step(commit: &str, step: &str, reason: String) -> Self {
        Self::Step {
            commit: commit.to_owned(),
            step: step.to_owned(),
            reason,
        }
    }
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
    found.map_err(|reason| UiDiffError::step(named, "find the base", reason))
}

/// Puts the files of `base` in a checkout of its own under `<root>/target/ui-diff-base/` and
/// returns its folder (FR-11). The first call clones the repository there, sharing its objects, so
/// the repository's tree, index, branch and worktree list stay as they were. Each call moves the
/// checkout to `base`, discarding any change in it.
///
/// # Errors
///
/// Returns the step `check out the base` for `base`, when the clone or the checkout fails.
pub fn check_out(root: &Path, base: &str) -> Result<PathBuf, UiDiffError> {
    let folder = root.join(CHECKOUT_FOLDER);
    let step_failed = |reason| UiDiffError::step(base, "check out the base", reason);
    if !folder.join(".git").exists() {
        run_git(
            root,
            &["clone", "--shared", "--no-checkout", ".", CHECKOUT_FOLDER],
        )
        .map_err(step_failed)?;
    }
    run_git(&folder, &["checkout", "--force", "--detach", base]).map_err(step_failed)?;
    Ok(folder)
}

/// What one cargo command does for one side of the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Compile the Layer A tests and run none of them.
    Build,
    /// Run the Layer A tests, each writing its render to [`Job::renders`] (FR-7).
    Draw,
}

impl Stage {
    fn step(self, side: &str) -> String {
        match self {
            Self::Build => format!("build {side}"),
            Self::Draw => format!("draw {side}"),
        }
    }
}

/// One cargo command of [`draw`]: what it does, the folder it runs in, the folder the renders go
/// to and the build folder of the side, when it keeps one apart (FR-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub stage: Stage,
    pub folder: PathBuf,
    pub renders: PathBuf,
    pub target: Option<PathBuf>,
}

/// Builds the Layer A tests in `folder`, then runs them to draw every state into a new temporary
/// folder, which it returns (FR-7). `cargo` runs each of the two [`Job`]s and gives its failure as
/// text. `side` is `the base` or `the working tree`, and `commit` names what `folder` holds. The
/// folder of renders goes away with the returned value.
///
/// # Errors
///
/// Returns the step `build <side>` or `draw <side>` for `commit`, with the text `cargo` gave, when
/// that job fails. A failed build draws nothing. Returns the step `draw <side>` when the folder of
/// renders cannot be created.
pub fn draw(
    cargo: &dyn Fn(&Job) -> Result<(), String>,
    folder: &Path,
    target: Option<&Path>,
    side: &str,
    commit: &str,
) -> Result<TempDir, UiDiffError> {
    let renders = TempDir::new().map_err(|source| {
        let reason = format!("cannot create a folder for the renders: {source}");
        UiDiffError::step(commit, &Stage::Draw.step(side), reason)
    })?;
    for stage in [Stage::Build, Stage::Draw] {
        let job = Job {
            stage,
            folder: folder.to_owned(),
            renders: renders.path().to_owned(),
            target: target.map(Path::to_owned),
        };
        cargo(&job).map_err(|reason| UiDiffError::step(commit, &stage.step(side), reason))?;
    }
    Ok(renders)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::pixel_hash::{read_png, write_png};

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

    /// Writes `content` to `name`, commits that file alone and returns the new commit.
    fn commit_file(repository: &Path, name: &str, content: &str) -> String {
        fs::write(repository.join(name), content).expect("the file is written");
        git(repository, &["add", "--", name]);
        git(
            repository,
            &["commit", "--quiet", "--message", &format!("write {name}")],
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
    fn check_out_holds_the_files_of_the_base() {
        let repository = scratch_repository();
        let path = repository.path();
        let first = commit_file(path, "a.txt", "one");
        commit_file(path, "a.txt", "two");
        commit_file(path, "b.txt", "added later");

        let folder = check_out(path, &first).unwrap();

        assert_eq!(folder, path.join("target/ui-diff-base/checkout"));
        assert_eq!(fs::read_to_string(folder.join("a.txt")).unwrap(), "one");
        assert!(!folder.join("b.txt").exists());
        assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), first);
        let detached = git_command(&folder)
            .args(["symbolic-ref", "--quiet", "HEAD"])
            .status()
            .expect("git runs");
        assert!(!detached.success(), "HEAD is on a branch");
    }

    #[test]
    fn check_out_moves_to_a_second_base() {
        let repository = scratch_repository();
        let path = repository.path();
        let first = commit_file(path, "a.txt", "one");
        let folder = check_out(path, &first).unwrap();
        let second = commit_file(path, "a.txt", "two");
        commit_file(path, "b.txt", "added later");
        fs::write(folder.join("a.txt"), "edited in the checkout").unwrap();

        assert_eq!(check_out(path, &second).unwrap(), folder);
        assert_eq!(fs::read_to_string(folder.join("a.txt")).unwrap(), "two");
        assert!(!folder.join("b.txt").exists());
        assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), second);

        assert_eq!(check_out(path, &first).unwrap(), folder);
        assert_eq!(fs::read_to_string(folder.join("a.txt")).unwrap(), "one");
        assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), first);
    }

    #[test]
    fn check_out_leaves_the_repository_as_it_was() {
        let repository = scratch_repository();
        let path = repository.path();
        commit_file(path, ".gitignore", "/target/\n");
        let base = commit_file(path, "a.txt", "one");
        commit_file(path, "a.txt", "two");
        git(path, &["checkout", "--quiet", "-b", "feature"]);
        commit_file(path, "b.txt", "on the feature");
        fs::write(path.join("a.txt"), "edited").unwrap();
        fs::write(path.join("staged.txt"), "staged").unwrap();
        git(path, &["add", "--", "staged.txt"]);
        fs::write(path.join("untracked.txt"), "untracked").unwrap();
        let state = || {
            [
                git(path, &["status", "--porcelain"]),
                git(path, &["rev-parse", "HEAD"]),
                git(path, &["symbolic-ref", "HEAD"]),
                git(path, &["ls-files", "--stage"]),
                git(path, &["worktree", "list"]),
            ]
        };
        let before = state();
        assert!(before[0].contains("staged.txt"), "{}", before[0]);

        check_out(path, &base).unwrap();

        assert_eq!(state(), before);
        assert_eq!(fs::read_to_string(path.join("a.txt")).unwrap(), "edited");
    }

    #[test]
    fn a_base_the_repository_lacks_fails_the_step_check_out_the_base() {
        let repository = scratch_repository();
        commit_file(repository.path(), "a.txt", "one");
        let missing = "0123456789012345678901234567890123456789";

        let error = check_out(repository.path(), missing).unwrap_err();

        let text = error.to_string();
        let (commit, step, reason) = step_error(error);
        assert_eq!(commit, missing);
        assert_eq!(step, "check out the base");
        assert!(reason.contains("checkout"), "{reason}");
        assert!(text.contains(missing), "{text}");
        assert!(text.contains("check out the base"), "{text}");
    }

    #[test]
    fn a_folder_that_is_no_repository_fails_the_step_check_out_the_base() {
        let folder = TempDir::new().expect("a temporary folder");

        let error = check_out(folder.path(), "abc123").unwrap_err();

        let (commit, step, reason) = step_error(error);
        assert_eq!(commit, "abc123");
        assert_eq!(step, "check out the base");
        assert!(reason.contains("clone"), "{reason}");
        assert!(!folder.path().join("target").exists());
    }

    /// Stands in for cargo: a `Draw` writes a 1x1 render for each `<profile> <state> <grey>` line
    /// of `states.txt` in the job's folder, and a `Build` does nothing.
    fn fake_cargo(job: &Job) -> Result<(), String> {
        if job.stage == Stage::Build {
            return Ok(());
        }
        let states = fs::read_to_string(job.folder.join("states.txt"))
            .map_err(|source| format!("cannot read states.txt: {source}"))?;
        for line in states.lines() {
            let [profile, state, grey] = line.split_whitespace().collect::<Vec<_>>()[..] else {
                return Err(format!("not `<profile> <state> <grey>`: {line}"));
            };
            let grey: u8 = grey.parse().map_err(|source| format!("{line}: {source}"))?;
            let path = job.renders.join(profile).join(format!("{state}.png"));
            write_png(1, 1, &[grey, grey, grey, 255], &path).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    fn folder_with_states(states: &str) -> TempDir {
        let folder = TempDir::new().expect("a temporary folder");
        fs::write(folder.path().join("states.txt"), states).expect("states.txt is written");
        folder
    }

    fn grey_of(renders: &Path, profile: &str, state: &str) -> Vec<u8> {
        let path = renders.join(profile).join(format!("{state}.png"));
        read_png(&path).unwrap().rgba
    }

    #[test]
    fn draw_writes_the_renders_of_the_folder() {
        let folder = folder_with_states("tv-720 seasons 10\ntv-720 empty 200\nally seasons 77\n");
        let target = Path::new("/somewhere/target");
        let jobs = RefCell::new(Vec::new());
        let recording = |job: &Job| {
            jobs.borrow_mut().push(job.clone());
            fake_cargo(job)
        };

        let renders = draw(
            &recording,
            folder.path(),
            Some(target),
            "the base",
            "abc123",
        )
        .unwrap();

        assert_eq!(
            grey_of(renders.path(), "tv-720", "seasons"),
            [10, 10, 10, 255]
        );
        assert_eq!(
            grey_of(renders.path(), "tv-720", "empty"),
            [200, 200, 200, 255]
        );
        assert_eq!(
            grey_of(renders.path(), "ally", "seasons"),
            [77, 77, 77, 255]
        );
        let job = |stage| Job {
            stage,
            folder: folder.path().to_owned(),
            renders: renders.path().to_owned(),
            target: Some(target.to_owned()),
        };
        assert_eq!(
            jobs.into_inner(),
            [job(Stage::Build), job(Stage::Draw)],
            "the build comes first, then the draw"
        );
    }

    #[test]
    fn a_side_with_no_build_folder_gives_its_jobs_none() {
        let folder = folder_with_states("tv-720 seasons 10\n");
        let targets = RefCell::new(Vec::new());
        let recording = |job: &Job| {
            targets.borrow_mut().push(job.target.clone());
            fake_cargo(job)
        };

        draw(
            &recording,
            folder.path(),
            None,
            "the working tree",
            "the working tree",
        )
        .unwrap();

        assert_eq!(targets.into_inner(), [None, None]);
    }

    #[test]
    fn each_draw_gets_a_folder_of_its_own() {
        let folder = folder_with_states("tv-720 seasons 10\n");

        let first = draw(&fake_cargo, folder.path(), None, "the base", "abc123").unwrap();
        let second = draw(&fake_cargo, folder.path(), None, "the base", "abc123").unwrap();

        assert_ne!(first.path(), second.path());
        assert!(first.path().join("tv-720/seasons.png").is_file());
        assert!(second.path().join("tv-720/seasons.png").is_file());
    }

    #[test]
    fn draw_names_the_commit_and_step_of_a_failed_build() {
        let folder = folder_with_states("tv-720 seasons 10\n");
        for (side, commit) in [
            ("the base", "abc123"),
            ("the working tree", "the working tree"),
        ] {
            let jobs = RefCell::new(Vec::new());
            let failing_build = |job: &Job| {
                jobs.borrow_mut().push(job.clone());
                match job.stage {
                    Stage::Build => Err("error[E0432]: unresolved import".to_owned()),
                    Stage::Draw => fake_cargo(job),
                }
            };

            let error = draw(&failing_build, folder.path(), None, side, commit).unwrap_err();

            let text = error.to_string();
            let (named, step, reason) = step_error(error);
            assert_eq!(named, commit);
            assert_eq!(step, format!("build {side}"));
            assert_eq!(reason, "error[E0432]: unresolved import");
            assert!(text.contains(commit), "{text}");
            assert!(text.contains(&format!("build {side}")), "{text}");
            assert!(text.contains("unresolved import"), "{text}");
            let jobs = jobs.into_inner();
            assert_eq!(jobs.len(), 1, "a failed build draws nothing");
            assert!(
                !jobs[0].renders.exists(),
                "the folder of renders stays behind"
            );
        }
    }

    #[test]
    fn draw_names_the_commit_and_step_of_a_failed_draw() {
        let folder = folder_with_states("tv-720 seasons 10\n");
        for (side, commit) in [
            ("the base", "abc123"),
            ("the working tree", "the working tree"),
        ] {
            let renders = RefCell::new(None);
            let failing_draw = |job: &Job| {
                *renders.borrow_mut() = Some(job.renders.clone());
                match job.stage {
                    Stage::Build => Ok(()),
                    Stage::Draw => Err("test browse::ut1_empty failed".to_owned()),
                }
            };

            let error = draw(&failing_draw, folder.path(), None, side, commit).unwrap_err();

            let text = error.to_string();
            let (named, step, reason) = step_error(error);
            assert_eq!(named, commit);
            assert_eq!(step, format!("draw {side}"));
            assert_eq!(reason, "test browse::ut1_empty failed");
            assert!(text.contains(commit), "{text}");
            assert!(text.contains(&format!("draw {side}")), "{text}");
            assert!(text.contains("ut1_empty"), "{text}");
            let renders = renders.into_inner().expect("cargo ran");
            assert!(!renders.exists(), "the folder of renders stays behind");
        }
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
