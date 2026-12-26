//! `cargo xtask ui-diff`: the comparison of the base commit's Layer A renders with the working
//! tree's.
//!
//! See `specs/021-pixel-hashes.md`, FR-7 to FR-12. This part finds the base, checks it out, draws
//! each side through a cargo step it is given and compares the two. It also builds the cargo
//! command of each step.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

use crate::hash_file;
use crate::render_diff::{self, DiffError};

const REMOTE_MAIN_REF: &str = "refs/remotes/origin/main";

// Relative, so `git` runs in the repository and no path has to be turned into text.
const CHECKOUT_FOLDER: &str = "target/ui-diff-base/checkout";
const BASE_BUILD_FOLDER: &str = "target/ui-diff-base/target";
/// The branch of the base checkout, which moves to each base.
const CHECKOUT_BRANCH: &str = "ui-diff-base";
const OUTPUT_FOLDER: &str = "target/ui-diff";
const WORKING_TREE: &str = "the working tree";
pub const RENDERS_VARIABLE: &str = "SHURIKEN_UI_RENDERS";
const UPDATE_VARIABLE: &str = "SHURIKEN_UPDATE_SNAPSHOTS";
const TARGET_VARIABLE: &str = "CARGO_TARGET_DIR";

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
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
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
    share_objects(root, &folder).map_err(step_failed)?;
    // Without them, git skips a `.git` that is no repository and checks out the repository above.
    // A branch of the clone's own, not a detached HEAD: tools that walk nested repositories, such
    // as ralph, refuse a detached one that holds `specs/`.
    run_git(
        &folder,
        &[
            "--git-dir=.git",
            "--work-tree=.",
            "checkout",
            "--force",
            "-B",
            CHECKOUT_BRANCH,
            base,
        ],
    )
    .map_err(step_failed)?;
    Ok(folder)
}

/// Points the checkout at the objects of the repository at `root` when the clone did not, as
/// `git clone --shared` does not for a shallow repository, so a later base is found in the
/// checkout too.
fn share_objects(root: &Path, checkout: &Path) -> Result<(), String> {
    let alternates = checkout.join(".git/objects/info/alternates");
    if alternates.exists() {
        return Ok(());
    }
    let objects = run_git(
        root,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "objects",
        ],
    )?;
    fs::create_dir_all(checkout.join(".git/objects/info"))
        .and_then(|()| fs::write(&alternates, format!("{objects}\n")))
        .map_err(|source| format!("cannot write {}: {source}", alternates.display()))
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
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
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

/// The command that runs `job` with `cargo`, in the folder of the job: the Layer A tests of the
/// `shuriken` package. A [`Stage::Build`] compiles them and runs none. A [`Stage::Draw`] runs them
/// with `SHURIKEN_UI_RENDERS` set to the folder of renders. A job with a build folder sets
/// `CARGO_TARGET_DIR` to it (FR-11). The command drops `SHURIKEN_UPDATE_SNAPSHOTS`, so a run never
/// changes a hash file, and sends its standard output to standard error, which leaves the
/// standard output to the summary.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[must_use]
pub fn job_command(job: &Job, cargo: &Path) -> Command {
    let mut command = Command::new(cargo);
    command
        .args(["test", "--package", "shuriken", "--test", "ui"])
        .current_dir(&job.folder)
        .env_remove(UPDATE_VARIABLE)
        .stdout(io::stderr());
    match job.stage {
        Stage::Build => {
            command.arg("--no-run");
        }
        Stage::Draw => {
            command.env(RENDERS_VARIABLE, &job.renders);
        }
    }
    if let Some(target) = &job.target {
        command.env(TARGET_VARIABLE, target);
    }
    command
}

/// Draws the Layer A states of the base and of the working tree at `root`, uncommitted changes
/// included, compares them and returns the text of the summary, which it also writes to
/// `<root>/target/ui-diff/summary.md` beside the images of each changed state (FR-7 to FR-12).
/// The base is `commit`, or where the branch left `origin/main`. `cargo` runs each [`Job`] and
/// gives its failure as text.
///
/// It first deletes `<root>/target/ui-diff/`, so no image of an earlier run stays. A base with no
/// hash files holds its renders as images, which are its before images, and is not drawn (FR-10).
/// Otherwise the base is built in a folder of its own, kept between runs (FR-11), and the states
/// whose render differs from the base's recorded hash are listed (FR-9).
///
/// # Errors
///
/// Returns the step `clear the earlier images` for the working tree when `target/ui-diff/` cannot
/// be deleted, and the step of [`base`], [`check_out`] or [`draw`] that fails. Returns the step
/// `compare the renders` or `write the summary` for the base when the renders cannot be compared
/// or the summary cannot be written.
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
pub fn run(
    root: &Path,
    commit: Option<&str>,
    cargo: &dyn Fn(&Job) -> Result<(), String>,
) -> Result<String, UiDiffError> {
    let output = root.join(OUTPUT_FOLDER);
    clear(&output)?;
    let base_commit = base(root, commit)?;
    let checkout = check_out(root, &base_commit)?;
    let compare_failed = |error: DiffError| {
        UiDiffError::step(&base_commit, "compare the renders", error.to_string())
    };

    let base_hashes = hash_file::folder(&checkout);
    let drawn_base: TempDir;
    let (before, drawn_differently) = if holds_hash_files(&base_hashes) {
        drawn_base = draw(
            cargo,
            &checkout,
            Some(&root.join(BASE_BUILD_FOLDER)),
            "the base",
            &base_commit,
        )?;
        let differing = render_diff::drawn_differently(&base_hashes, drawn_base.path())
            .map_err(compare_failed)?;
        (drawn_base.path(), differing)
    } else {
        (base_hashes.as_path(), Vec::new())
    };
    let working_tree = draw(cargo, root, None, WORKING_TREE, WORKING_TREE)?;

    let mut report =
        render_diff::compare(before, working_tree.path(), &output).map_err(compare_failed)?;
    report.undrawn = render_diff::undrawn(&hash_file::folder(root), working_tree.path())
        .map_err(compare_failed)?;
    report.drawn_differently = drawn_differently;
    let summary = report.summary(&base_commit);
    let file = output.join("summary.md");
    fs::create_dir_all(&output)
        .and_then(|()| fs::write(&file, &summary))
        .map_err(|source| {
            let reason = format!("cannot write {}: {source}", file.display());
            UiDiffError::step(&base_commit, "write the summary", reason)
        })?;
    Ok(summary)
}

fn clear(output: &Path) -> Result<(), UiDiffError> {
    match fs::remove_dir_all(output) {
        Err(source) if source.kind() != io::ErrorKind::NotFound => {
            let reason = format!("cannot delete {}: {source}", output.display());
            Err(UiDiffError::step(
                WORKING_TREE,
                "clear the earlier images",
                reason,
            ))
        }
        _ => Ok(()),
    }
}

// A folder that cannot be listed counts as holding none: comparing it then fails naming the folder.
fn holds_hash_files(hashes: &Path) -> bool {
    fs::read_dir(hashes).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| hash_file::is_hash_file(&entry.path()))
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::env;
    use std::ffi::OsStr;

    use tempfile::TempDir;

    use super::*;
    use crate::pixel_hash::{pixel_hash, read_png, write_png};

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

    /// What FR-11 says stays as it was: the status, the commit, the branch, the index and the
    /// worktrees of the repository.
    fn repository_state(repository: &Path) -> [String; 5] {
        [
            git(repository, &["status", "--porcelain"]),
            git(repository, &["rev-parse", "HEAD"]),
            git(repository, &["symbolic-ref", "HEAD"]),
            git(repository, &["ls-files", "--stage"]),
            git(repository, &["worktree", "list"]),
        ]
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
        assert_eq!(
            git(&folder, &["symbolic-ref", "--short", "HEAD"]).trim(),
            CHECKOUT_BRANCH
        );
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
        let before = repository_state(path);
        assert!(before[0].contains("staged.txt"), "{}", before[0]);

        check_out(path, &base).unwrap();

        assert_eq!(repository_state(path), before);
        assert_eq!(fs::read_to_string(path.join("a.txt")).unwrap(), "edited");
    }

    #[test]
    fn a_checkout_that_is_no_repository_leaves_the_repository_as_it_was() {
        let repository = scratch_repository();
        let path = repository.path();
        commit_file(path, ".gitignore", "/target/\n");
        let first = commit_file(path, "a.txt", "one");
        commit_file(path, "a.txt", "two");
        fs::write(path.join("a.txt"), "edited").unwrap();
        fs::create_dir_all(path.join("target/ui-diff-base/checkout/.git")).unwrap();
        let before = repository_state(path);

        let (_, step, _) = step_error(check_out(path, &first).unwrap_err());

        assert_eq!(step, "check out the base");
        assert_eq!(repository_state(path), before);
        assert_eq!(fs::read_to_string(path.join("a.txt")).unwrap(), "edited");
    }

    #[test]
    fn a_shallow_repository_checks_out_a_base_made_after_the_clone() {
        let repository = scratch_repository();
        commit_file(repository.path(), "a.txt", "one");
        commit_file(repository.path(), "a.txt", "two");
        let clones = TempDir::new().expect("a temporary folder");
        let url = format!("file://{}", repository.path().display());
        git(
            clones.path(),
            &["clone", "--quiet", "--depth", "1", &url, "shallow"],
        );
        let shallow = clones.path().join("shallow");
        let is_shallow = git(&shallow, &["rev-parse", "--is-shallow-repository"]);
        assert_eq!(is_shallow.trim(), "true");
        let first = git(&shallow, &["rev-parse", "HEAD"]).trim().to_owned();
        let folder = check_out(&shallow, &first).unwrap();
        let later = commit_file(&shallow, "b.txt", "made after the clone");

        assert_eq!(check_out(&shallow, &later).unwrap(), folder);

        assert_eq!(
            fs::read_to_string(folder.join("b.txt")).unwrap(),
            "made after the clone"
        );
        assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), later);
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

    fn grey_pixel(grey: u8) -> [u8; 4] {
        [grey, grey, grey, 255]
    }

    fn write_grey(repository: &Path, relative: &str, grey: u8) {
        write_png(1, 1, &grey_pixel(grey), &repository.join(relative)).unwrap();
    }

    /// Writes the hash file of `profile`, with the hash of a 1x1 grey render for each state.
    fn write_hash_lines(repository: &Path, profile: &str, lines: &[(&str, u8)]) {
        let lines = lines
            .iter()
            .map(|(state, grey)| ((*state).to_owned(), pixel_hash(1, 1, &grey_pixel(*grey))))
            .collect();
        let file = hash_file::path(repository, profile);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, hash_file::render(&lines)).unwrap();
    }

    /// Commits `paths`, written beforehand, and returns the new commit.
    fn commit_paths(repository: &Path, paths: &[&str]) -> String {
        git(repository, &[&["add", "--"], paths].concat());
        git(
            repository,
            &["commit", "--quiet", "--message", "commit the paths"],
        );
        git(repository, &["rev-parse", "HEAD"]).trim().to_owned()
    }

    type Recorded = RefCell<Vec<(Stage, PathBuf, Option<PathBuf>)>>;

    fn record(recorded: &Recorded, job: &Job) {
        recorded
            .borrow_mut()
            .push((job.stage, job.folder.clone(), job.target.clone()));
    }

    fn write_states(repository: &Path, states: &[(&str, u8)]) {
        let text: String = states
            .iter()
            .map(|(state, grey)| format!("tv-720 {state} {grey}\n"))
            .collect();
        fs::write(repository.join("states.txt"), text).unwrap();
    }

    /// A repository whose one commit holds `.gitignore`, a `states.txt` that draws `states` at
    /// `tv-720` and the hash file that records each state as drawn. Returns it and the commit.
    fn repository_drawing(states: &[(&str, u8)]) -> (TempDir, String) {
        let repository = scratch_repository();
        let path = repository.path();
        fs::write(path.join(".gitignore"), "/target/\n").unwrap();
        write_states(path, states);
        write_hash_lines(path, "tv-720", states);
        let base = commit_paths(path, &[".gitignore", "states.txt", "tests/snapshots"]);
        (repository, base)
    }

    /// The jobs of a run that draws the base in its checkout, then the working tree at `root`.
    fn jobs_of_both_sides(root: &Path) -> Vec<(Stage, PathBuf, Option<PathBuf>)> {
        let checkout = root.join("target/ui-diff-base/checkout");
        let base_build_folder = Some(root.join("target/ui-diff-base/target"));
        vec![
            (Stage::Build, checkout.clone(), base_build_folder.clone()),
            (Stage::Draw, checkout, base_build_folder),
            (Stage::Build, root.to_owned(), None),
            (Stage::Draw, root.to_owned(), None),
        ]
    }

    /// The summary of a base that draws `empty` 50, `gone` 90 and `seasons` 10 at `tv-720`, and a
    /// working tree that draws `empty` 60, `new` 5 and `seasons` 10, with a hash file that also
    /// holds a line of `stale`.
    fn summary_of_the_four_changes(base: &str) -> String {
        format!(
            "# ui-diff against {base}

## drawn differently on this machine (003 NFR-2)

none

## changed

- tv-720/empty: 1 of 1 pixels, 100.00%

## added

- tv-720/new

## removed

- tv-720/gone

## lines no state drew

- tv-720/stale
"
        )
    }

    /// Asserts that `output` holds the images that go with [`summary_of_the_four_changes`], and
    /// none for `seasons`, which did not change.
    fn assert_images_of_the_four_changes(output: &Path) {
        assert_eq!(grey_of(output, "tv-720", "empty.before"), grey_pixel(50));
        assert_eq!(grey_of(output, "tv-720", "empty.after"), grey_pixel(60));
        assert_eq!(grey_of(output, "tv-720", "empty.diff"), [255, 0, 0, 255]);
        assert_eq!(grey_of(output, "tv-720", "new.after"), grey_pixel(5));
        assert_eq!(grey_of(output, "tv-720", "gone.before"), grey_pixel(90));
        let mut images: Vec<_> = fs::read_dir(output.join("tv-720"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        images.sort();
        assert_eq!(
            images,
            [
                "empty.after.png",
                "empty.before.png",
                "empty.diff.png",
                "gone.before.png",
                "new.after.png"
            ]
        );
    }

    #[test]
    fn run_takes_the_images_of_a_base_without_hash_files() {
        let repository = scratch_repository();
        let path = repository.path();
        fs::write(path.join(".gitignore"), "/target/\n").unwrap();
        write_grey(path, "tests/snapshots/tv-720/seasons.png", 10);
        write_grey(path, "tests/snapshots/tv-720/empty.png", 50);
        write_grey(path, "tests/snapshots/tv-720/gone.png", 90);
        let base = commit_paths(path, &[".gitignore", "tests/snapshots"]);
        fs::write(
            path.join("states.txt"),
            "tv-720 seasons 10\ntv-720 empty 60\ntv-720 new 5\n",
        )
        .unwrap();
        write_hash_lines(
            path,
            "tv-720",
            &[("empty", 60), ("new", 5), ("seasons", 10), ("stale", 1)],
        );
        let jobs = Recorded::default();
        let cargo_of_the_working_tree = |job: &Job| {
            record(&jobs, job);
            if job.folder == path {
                fake_cargo(job)
            } else {
                Err(format!("cargo ran in {}", job.folder.display()))
            }
        };

        let summary = run(path, Some(&base), &cargo_of_the_working_tree).unwrap();

        assert_eq!(summary, summary_of_the_four_changes(&base));
        let output = path.join("target/ui-diff");
        assert_eq!(
            fs::read_to_string(output.join("summary.md")).unwrap(),
            summary
        );
        assert_images_of_the_four_changes(&output);
        assert_eq!(
            jobs.into_inner(),
            [
                (Stage::Build, path.to_owned(), None),
                (Stage::Draw, path.to_owned(), None)
            ],
            "the base is not drawn"
        );
    }

    #[test]
    fn run_builds_a_base_with_hash_files_in_a_folder_of_its_own() {
        let (repository, base) = repository_drawing(&[("seasons", 10)]);
        let path = repository.path();
        let jobs = Recorded::default();
        let recording = |job: &Job| {
            record(&jobs, job);
            fake_cargo(job)
        };

        let summary = run(path, Some(&base), &recording).unwrap();

        assert_eq!(jobs.into_inner(), jobs_of_both_sides(path));
        let empty_lists = summary.lines().filter(|line| *line == "none").count();
        assert_eq!(empty_lists, 5, "{summary}");
    }

    #[test]
    fn run_lists_a_changed_an_added_and_a_removed_state_and_an_undrawn_line() {
        let (repository, base) =
            repository_drawing(&[("empty", 50), ("gone", 90), ("seasons", 10)]);
        let path = repository.path();
        git(path, &["checkout", "--quiet", "-b", "feature"]);
        write_states(path, &[("empty", 60), ("new", 5), ("seasons", 10)]);
        write_hash_lines(
            path,
            "tv-720",
            &[("empty", 60), ("new", 5), ("seasons", 10), ("stale", 1)],
        );
        git(path, &["add", "--", "tests/snapshots"]);
        let states = fs::read_to_string(path.join("states.txt")).unwrap();
        let before = repository_state(path);
        assert!(before[0].contains(" M states.txt"), "{}", before[0]);
        assert!(
            before[0].contains("M  tests/snapshots/tv-720.txt"),
            "{}",
            before[0]
        );

        let summary = run(path, Some(&base), &fake_cargo).unwrap();

        assert_eq!(summary, summary_of_the_four_changes(&base));
        let output = path.join("target/ui-diff");
        assert_eq!(
            fs::read_to_string(output.join("summary.md")).unwrap(),
            summary
        );
        assert_images_of_the_four_changes(&output);
        assert_eq!(repository_state(path), before);
        assert_eq!(fs::read_to_string(path.join("states.txt")).unwrap(), states);
    }

    #[test]
    fn run_names_the_commit_and_step_of_a_missing_base() {
        let (repository, _) = repository_drawing(&[("seasons", 10)]);
        let path = repository.path();
        let jobs = Recorded::default();
        let recording = |job: &Job| {
            record(&jobs, job);
            fake_cargo(job)
        };

        let error = run(path, Some("no-such-commit"), &recording).unwrap_err();

        let text = error.to_string();
        let (commit, step, _) = step_error(error);
        assert_eq!(commit, "no-such-commit");
        assert_eq!(step, "find the base");
        assert!(text.contains("no-such-commit"), "{text}");
        assert!(text.contains("find the base"), "{text}");
        assert!(jobs.into_inner().is_empty());
        assert!(!path.join("target/ui-diff-base").exists());
        assert!(!path.join("target/ui-diff/summary.md").exists());
    }

    #[test]
    fn run_names_the_commit_and_step_of_a_base_that_does_not_build() {
        let (repository, base) = repository_drawing(&[("seasons", 10)]);
        let path = repository.path();
        let jobs = Recorded::default();
        let base_fails_to_build = |job: &Job| {
            record(&jobs, job);
            match (job.stage, job.folder == path) {
                (Stage::Build, false) => Err("error[E0432]: unresolved import".to_owned()),
                _ => fake_cargo(job),
            }
        };

        let error = run(path, Some(&base), &base_fails_to_build).unwrap_err();

        let text = error.to_string();
        let (commit, step, reason) = step_error(error);
        assert_eq!(commit, base);
        assert_eq!(step, "build the base");
        assert_eq!(reason, "error[E0432]: unresolved import");
        assert!(text.contains(&base), "{text}");
        assert!(text.contains("build the base"), "{text}");
        assert!(text.contains("unresolved import"), "{text}");
        assert_eq!(
            jobs.into_inner(),
            jobs_of_both_sides(path)[..1],
            "the working tree is not drawn"
        );
        assert!(!path.join("target/ui-diff/summary.md").exists());
    }

    #[test]
    fn run_names_the_step_of_a_working_tree_that_fails_to_draw() {
        let (repository, base) = repository_drawing(&[("seasons", 10)]);
        let path = repository.path();
        let jobs = Recorded::default();
        let working_tree_fails_to_draw = |job: &Job| {
            record(&jobs, job);
            match (job.stage, job.folder == path) {
                (Stage::Draw, true) => Err("test browse::ut1_empty failed".to_owned()),
                _ => fake_cargo(job),
            }
        };

        let error = run(path, Some(&base), &working_tree_fails_to_draw).unwrap_err();

        let text = error.to_string();
        let (commit, step, reason) = step_error(error);
        assert_eq!(commit, "the working tree");
        assert_eq!(step, "draw the working tree");
        assert_eq!(reason, "test browse::ut1_empty failed");
        assert!(text.contains("draw the working tree"), "{text}");
        assert!(text.contains("ut1_empty"), "{text}");
        assert_eq!(jobs.into_inner(), jobs_of_both_sides(path));
        assert!(!path.join("target/ui-diff/summary.md").exists());
    }

    #[test]
    fn run_deletes_the_images_of_an_earlier_run() {
        let (repository, base) = repository_drawing(&[("empty", 50), ("seasons", 10)]);
        let path = repository.path();
        let output = path.join("target/ui-diff");
        write_states(path, &[("empty", 60), ("seasons", 10)]);
        run(path, Some(&base), &fake_cargo).unwrap();
        assert!(output.join("tv-720/empty.diff.png").is_file());
        fs::write(output.join("notes.txt"), "left by hand").unwrap();
        write_states(path, &[("empty", 50), ("seasons", 10)]);

        let summary = run(path, Some(&base), &fake_cargo).unwrap();

        let mut left: Vec<_> = fs::read_dir(&output)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["summary.md"]);
        let empty_lists = summary.lines().filter(|line| *line == "none").count();
        assert_eq!(empty_lists, 5, "{summary}");
    }

    #[test]
    fn run_warns_first_when_the_base_draws_differently() {
        let (repository, _) = repository_drawing(&[("empty", 50), ("seasons", 10)]);
        let path = repository.path();
        write_hash_lines(path, "tv-720", &[("empty", 50), ("seasons", 99)]);
        let base = commit_paths(path, &["tests/snapshots"]);

        let summary = run(path, Some(&base), &fake_cargo).unwrap();

        let warning = "This machine does not draw the base as recorded (003 NFR-2).";
        assert_eq!(summary.lines().next(), Some(warning), "{summary}");
        let file = fs::read_to_string(path.join("target/ui-diff/summary.md")).unwrap();
        assert_eq!(file.lines().next(), Some(warning), "{file}");
        assert!(
            summary
                .contains("## drawn differently on this machine (003 NFR-2)\n\n- tv-720/seasons\n"),
            "{summary}"
        );
    }

    #[test]
    fn run_names_the_commit_and_step_of_a_hash_file_that_does_not_parse() {
        let repository = scratch_repository();
        let path = repository.path();
        fs::write(path.join(".gitignore"), "/target/\n").unwrap();
        write_grey(path, "tests/snapshots/tv-720/seasons.png", 10);
        let base = commit_paths(path, &[".gitignore", "tests/snapshots"]);
        fs::write(path.join("states.txt"), "tv-720 seasons 10\n").unwrap();
        fs::write(hash_file::path(path, "tv-720"), "seasons not-a-hash\n").unwrap();

        let error = run(path, Some(&base), &fake_cargo).unwrap_err();

        let text = error.to_string();
        let (commit, step, reason) = step_error(error);
        assert_eq!(commit, base);
        assert_eq!(step, "compare the renders");
        assert!(reason.contains("tv-720.txt, line 1"), "{reason}");
        assert!(text.contains("compare the renders"), "{text}");
        assert!(!path.join("target/ui-diff/summary.md").exists());
    }

    #[test]
    fn run_names_the_step_of_images_it_cannot_delete() {
        let repository = TempDir::new().expect("a temporary folder");
        let path = repository.path();
        fs::create_dir_all(path.join("target")).unwrap();
        fs::write(path.join("target/ui-diff"), "not a folder").unwrap();
        let jobs = Recorded::default();
        let recording = |job: &Job| {
            record(&jobs, job);
            Ok(())
        };

        let error = run(path, None, &recording).unwrap_err();

        let (commit, step, reason) = step_error(error);
        assert_eq!(commit, "the working tree");
        assert_eq!(step, "clear the earlier images");
        assert!(reason.contains("target/ui-diff"), "{reason}");
        assert!(jobs.into_inner().is_empty());
    }

    #[test]
    fn run_names_the_commit_and_step_of_a_summary_it_cannot_write() {
        let repository = scratch_repository();
        let path = repository.path();
        fs::write(path.join(".gitignore"), "/target/\n").unwrap();
        write_grey(path, "tests/snapshots/tv-720/seasons.png", 10);
        let base = commit_paths(path, &[".gitignore", "tests/snapshots"]);
        fs::write(path.join("states.txt"), "tv-720 seasons 10\n").unwrap();
        write_hash_lines(path, "tv-720", &[("seasons", 10)]);
        let blocking = |job: &Job| {
            fs::create_dir_all(path.join("target")).unwrap();
            fs::write(path.join("target/ui-diff"), "not a folder").unwrap();
            fake_cargo(job)
        };

        let error = run(path, Some(&base), &blocking).unwrap_err();

        let (commit, step, reason) = step_error(error);
        assert_eq!(commit, base);
        assert_eq!(step, "write the summary");
        assert!(reason.contains("summary.md"), "{reason}");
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

    const CARGO: &str = "/nix/store/rust/bin/cargo";
    const TEST_ARGUMENTS: [&str; 5] = ["test", "--package", "shuriken", "--test", "ui"];

    fn job_of(stage: Stage, target: Option<&str>) -> Job {
        Job {
            stage,
            folder: PathBuf::from("/checkout"),
            renders: PathBuf::from("/renders"),
            target: target.map(PathBuf::from),
        }
    }

    fn arguments_of(command: &Command) -> Vec<&str> {
        command
            .get_args()
            .map(|argument| argument.to_str().expect("an argument in UTF-8"))
            .collect()
    }

    /// What `command` does to the variable `name`: nothing, set to a value, or removed.
    #[derive(Debug, PartialEq, Eq)]
    enum Variable<'a> {
        Untouched,
        Set(&'a OsStr),
        Removed,
    }

    fn variable_of<'a>(command: &'a Command, name: &str) -> Variable<'a> {
        match command.get_envs().find(|(key, _)| *key == name) {
            None => Variable::Untouched,
            Some((_, Some(value))) => Variable::Set(value),
            Some((_, None)) => Variable::Removed,
        }
    }

    #[test]
    fn job_command_builds_without_running() {
        let job = job_of(Stage::Build, None);

        let command = job_command(&job, Path::new(CARGO));

        assert_eq!(command.get_program(), CARGO);
        let mut expected = TEST_ARGUMENTS.to_vec();
        expected.push("--no-run");
        assert_eq!(arguments_of(&command), expected);
        assert_eq!(command.get_current_dir(), Some(Path::new("/checkout")));
        assert_eq!(
            variable_of(&command, "SHURIKEN_UI_RENDERS"),
            Variable::Untouched
        );
    }

    #[test]
    fn job_command_draws_into_the_renders_folder() {
        let job = job_of(Stage::Draw, None);

        let command = job_command(&job, Path::new(CARGO));

        assert_eq!(command.get_program(), CARGO);
        assert_eq!(arguments_of(&command), TEST_ARGUMENTS);
        assert_eq!(command.get_current_dir(), Some(Path::new("/checkout")));
        assert_eq!(
            variable_of(&command, "SHURIKEN_UI_RENDERS"),
            Variable::Set(OsStr::new("/renders"))
        );
    }

    #[test]
    fn job_command_sets_the_build_folder_of_the_base() {
        for stage in [Stage::Build, Stage::Draw] {
            let base = job_of(stage, Some("/base/target"));
            let working_tree = job_of(stage, None);

            assert_eq!(
                variable_of(&job_command(&base, Path::new(CARGO)), "CARGO_TARGET_DIR"),
                Variable::Set(OsStr::new("/base/target")),
                "{stage:?}"
            );
            assert_eq!(
                variable_of(
                    &job_command(&working_tree, Path::new(CARGO)),
                    "CARGO_TARGET_DIR"
                ),
                Variable::Untouched,
                "{stage:?}"
            );
        }
    }

    #[test]
    fn a_job_drops_the_request_to_update_hashes() {
        for stage in [Stage::Build, Stage::Draw] {
            let command = job_command(&job_of(stage, None), Path::new(CARGO));

            assert_eq!(
                variable_of(&command, "SHURIKEN_UPDATE_SNAPSHOTS"),
                Variable::Removed,
                "{stage:?}"
            );
        }
    }

    #[test]
    fn a_job_prints_its_standard_output_on_standard_error() {
        let output = Command::new(env::current_exe().expect("the test executable"))
            .args(["--ignored", "--exact", ECHOING_JOB_TEST])
            .output()
            .expect("the test executable runs");

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{output:?}");
        assert!(
            stderr.contains("test --package shuriken --test ui --no-run"),
            "standard error: {stderr}"
        );
        assert!(!stdout.contains("--package"), "standard output: {stdout}");
    }

    const ECHOING_JOB_TEST: &str = "ui_diff::tests::an_echoing_job_for_its_parent_test";

    /// Runs the command of a job with `echo` for cargo. Only the test before it runs it, in a
    /// process whose standard output and standard error it can tell apart.
    #[test]
    #[ignore = "run by a_job_prints_its_standard_output_on_standard_error, in a process of its own"]
    fn an_echoing_job_for_its_parent_test() {
        let job = Job {
            folder: PathBuf::from("."),
            ..job_of(Stage::Build, None)
        };

        let status = job_command(&job, Path::new("echo"))
            .status()
            .expect("echo runs");

        assert!(status.success());
    }
}
