mod clip;
mod demo;
mod demo_library;
mod flatpak;
mod release;
mod run;
mod steel_thread;
mod tool;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use demo::DemoError;
use flatpak::FlatpakError;
use run::RunError;
use steel_thread::CheckFailure;
use xtask::hygiene::{self, Failure, HygieneError};
use xtask::profiles::{self, DEFAULT_PROFILE, Profile};
use xtask::steps;
use xtask::ui_diff::{self, Job};

const UI_CHECK: &str = "ui-check";
const UI_EVIDENCE: &str = "ui-evidence";
const FLATPAK_SOURCES: &str = "flatpak-sources";
const FLATPAK: &str = "flatpak";
const RELEASE_ENTRY: &str = "release-entry";
const DEMO_LIBRARY: &str = "demo-library";
const DEMO: &str = "demo";
const UI_DIFF: &str = "ui-diff";
const HYGIENE: &str = "hygiene";

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  ui-check                   run the steel-thread steps in headless Gamescope at the default profile
  ui-evidence [<profile>...] take screenshots of every step at the named profiles, or at all of them
  ui-diff [<commit>]         draw every Layer A state at <commit>, or where the branch left main, and
                             at the working tree, and print what changed
  flatpak-sources            write the Flatpak crate list flatpak/cargo-sources.json from Cargo.lock
  flatpak                    build the Flatpak bundle of the checked-out commit and print its path
  release-entry <version> <date>
                             make <version> on <date> (YYYY-MM-DD) the metainfo's newest release
  demo-library [<folder>]    make the test library's files in <folder>, or in
                             ~/.cache/shuriken-demo, as short videos that play,
                             three full-length Gantz episodes with chapters,
                             and an English film whose subtitles do not show at first
  demo [<folder>]            build Shuriken and start it on the demo library in <folder>, or in
                             ~/.cache/shuriken-demo, with a data folder of its own
  hygiene                    check each source file's size against xtask/hygiene-baseline.txt,
                             and run the rules' rg searches";

#[expect(
    clippy::too_many_lines,
    reason = "debt: split each command's run into a function of its own"
)]
fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let Some((command, profiles)) = parse_command(&arguments) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if let (RELEASE_ENTRY, [version, date]) = (command, profiles) {
        return match release::record_in_repository(version, date) {
            Ok(recorded) => {
                println!("{recorded:?} the release {version} of {date}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{command}: {error}");
                ExitCode::FAILURE
            }
        };
    }
    // No handler here, so SIGINT and SIGTERM end xtask at once while `ffmpeg`, a Flatpak tool,
    // `rg` or the `cargo` of `ui-diff` runs.
    if command == HYGIENE {
        return run_hygiene();
    }
    if command == UI_DIFF {
        let root = match repository_root(command) {
            Ok(root) => root,
            Err(exit) => return exit,
        };
        let cargo = run::cargo_program(env::var_os("CARGO"));
        let commit = profiles.first().map(String::as_str);
        return match ui_diff::run(&root, commit, &cargo_job(&cargo)) {
            Ok(summary) => {
                print!("{summary}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{command}: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if command == DEMO_LIBRARY {
        let folder = demo_library::folder_named(
            profiles,
            env::var_os("HOME"),
            env::var_os("XDG_CACHE_HOME"),
        );
        let on_made = |path: &Path| println!("made {}", path.display());
        return match folder.and_then(|folder| demo_library::build(&folder, on_made)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{command}: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if command == FLATPAK_SOURCES || command == FLATPAK {
        let outcome = if command == FLATPAK {
            flatpak::build().map(|bundle| println!("{}", bundle.display()))
        } else {
            tool::run_visibly(flatpak::sources_command()).map_err(FlatpakError::from)
        };
        return match outcome {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{command}: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let interrupted = Arc::new(AtomicBool::new(false));
    let handler_flag = Arc::clone(&interrupted);
    if let Err(error) = ctrlc::set_handler(move || handler_flag.store(true, Ordering::Relaxed)) {
        eprintln!("{command}: cannot handle SIGINT and SIGTERM: {error}");
        return ExitCode::FAILURE;
    }
    // Ctrl-C reaches Shuriken too; the handler keeps xtask alive to end with Shuriken's status.
    if command == DEMO {
        let started = demo_library::folder_named(
            profiles,
            env::var_os("HOME"),
            env::var_os("XDG_CACHE_HOME"),
        )
        .map_err(DemoError::from)
        .and_then(|library| {
            demo::start(
                &library,
                run::build_shuriken_of_running_xtask,
                |mut shuriken| shuriken.status(),
            )
        });
        return match started {
            Ok(status) => ExitCode::from(demo::exit_code(status)),
            Err(error) => {
                eprintln!("{command}: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let outcome = if command == UI_CHECK {
        ui_check(|names| run::evidence(names, &interrupted))
    } else {
        run::evidence(profiles, &interrupted).map(|_| Vec::new())
    };
    match &outcome {
        Ok(failures) => {
            for failure in failures {
                eprintln!("{command}: {failure}");
            }
        }
        Err(error) => eprintln!("{command}: {error}"),
    }
    ExitCode::from(exit_status(&outcome))
}

/// The repository's root as an absolute path, or, once `command` has printed why it cannot find
/// it, the status to exit with.
fn repository_root(command: &str) -> Result<PathBuf, ExitCode> {
    Path::new(flatpak::REPOSITORY_ROOT)
        .canonicalize()
        .map_err(|error| {
            eprintln!(
                "{command}: cannot find the repository at {}: {error}",
                flatpak::REPOSITORY_ROOT
            );
            ExitCode::FAILURE
        })
}

/// Runs `cargo xtask hygiene` on the repository, printing each line of its report to standard
/// error, and exits with 0 when the report is empty and 1 otherwise.
fn run_hygiene() -> ExitCode {
    let root = match repository_root(HYGIENE) {
        Ok(root) => root,
        Err(exit) => return exit,
    };
    let report = hygiene_report(&hygiene::check(&root));
    for line in &report {
        eprintln!("{line}");
    }
    ExitCode::from(hygiene_status(&report))
}

/// The status `cargo xtask hygiene` exits with: 0 when its `report` is empty, and 1 otherwise.
fn hygiene_status(report: &[String]) -> u8 {
    if report.is_empty() { 0 } else { 1 }
}

/// The lines `cargo xtask hygiene` reports for the `outcome` of its check: one for each failure,
/// or one for the error that stopped it, each starting with `hygiene: `.
fn hygiene_report(outcome: &Result<Vec<Failure>, HygieneError>) -> Vec<String> {
    match outcome {
        Ok(failures) => failures
            .iter()
            .map(|failure| format!("{HYGIENE}: {failure}"))
            .collect(),
        Err(error) => vec![format!("{HYGIENE}: {error}")],
    }
}

/// The command `arguments` name and the profiles they pass it (for `release-entry`, its version
/// and date, for `demo-library` and `demo`, their folder, for `ui-diff`, its commit), or `None`
/// when they name no command, pass `ui-check`, `flatpak-sources`, `flatpak` or `hygiene`
/// anything, pass `release-entry` other than two values, pass `demo-library` or `demo` more than
/// one folder, or pass `ui-diff` more than one commit.
fn parse_command(arguments: &[String]) -> Option<(&'static str, &[String])> {
    match arguments.split_first()? {
        (command, []) if command == UI_CHECK => Some((UI_CHECK, &[])),
        (command, profiles) if command == UI_EVIDENCE => Some((UI_EVIDENCE, profiles)),
        (command, []) if command == FLATPAK_SOURCES => Some((FLATPAK_SOURCES, &[])),
        (command, []) if command == FLATPAK => Some((FLATPAK, &[])),
        (command, []) if command == HYGIENE => Some((HYGIENE, &[])),
        (command, arguments @ [_, _]) if command == RELEASE_ENTRY => {
            Some((RELEASE_ENTRY, arguments))
        }
        (command, arguments @ ([] | [_])) if command == DEMO_LIBRARY => {
            Some((DEMO_LIBRARY, arguments))
        }
        (command, arguments @ ([] | [_])) if command == DEMO => Some((DEMO, arguments)),
        (command, arguments @ ([] | [_])) if command == UI_DIFF => Some((UI_DIFF, arguments)),
        _ => None,
    }
}

/// The step `ui_diff::run` runs each [`Job`] with: the command of that job for `cargo`, shown as
/// it runs, which gives its failure as text.
fn cargo_job(cargo: &Path) -> impl Fn(&Job) -> Result<(), String> {
    move |job| {
        tool::run_visibly(ui_diff::job_command(job, cargo)).map_err(|error| error.to_string())
    }
}

/// Runs the repository steps at the default profile through `run`, which takes profile names
/// and returns each profile's evidence folder as [`run::evidence`] does, then checks that
/// evidence against UT-5 of `specs/005-browse-screen.md`, the clip's tracks of
/// `specs/006-playback-overlays.md` and the progress lines and file of UT-14 of
/// `specs/007-watch-progress.md`, returning every failed check.
fn ui_check(
    run: impl FnOnce(&[String]) -> Result<Vec<(&'static Profile, PathBuf)>, RunError>,
) -> Result<Vec<CheckFailure>, RunError> {
    let default = profiles::profile(DEFAULT_PROFILE)?;
    let steps = steps::repository()?;
    let evidence = run(&[default.name.to_owned()])?;
    Ok(evidence
        .iter()
        .flat_map(|(profile, folder)| steel_thread::check(profile, &steps, folder))
        .collect())
}

/// The shell's status for a run ended by SIGINT, which an interrupted run exits with.
const INTERRUPTED_STATUS: u8 = 130;

/// The status a command exits with: 0 when its run passed every check, [`INTERRUPTED_STATUS`]
/// when the run was interrupted, and 1 when a check or the run failed.
fn exit_status(outcome: &Result<Vec<CheckFailure>, RunError>) -> u8 {
    match outcome {
        Ok(failures) if failures.is_empty() => 0,
        Err(error) if error.is_interrupted() => INTERRUPTED_STATUS,
        Ok(_) | Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    use steel_thread::tests::{default_profile, evidence};
    use tempfile::TempDir;

    #[test]
    fn an_interrupted_run_exits_with_130() {
        assert_eq!(exit_status(&Err(RunError::Interrupted)), 130);
    }

    #[test]
    fn a_failed_run_exits_with_1() {
        let error = RunError::NotQuit {
            timeout: std::time::Duration::from_secs(5),
        };

        assert_eq!(exit_status(&Err(error)), 1);
    }

    #[test]
    fn a_run_failed_at_a_profile_exits_with_1() {
        let error = RunError::ProfilesFailed {
            profiles: vec!["tv-720"],
        };

        assert_eq!(exit_status(&Err(error)), 1);
    }

    /// An evidence folder with one screenshot for each repository step, filled with that step's
    /// value in `values`.
    fn repository_evidence(values: &[u8]) -> TempDir {
        evidence(&steps::repository().unwrap(), values)
    }

    /// What `ui_check` gives when the run leaves the evidence in `folder` at the default profile.
    fn ui_check_of(folder: &Path) -> Result<Vec<CheckFailure>, RunError> {
        ui_check(|_| Ok(vec![(default_profile(), folder.to_owned())]))
    }

    #[test]
    fn ui_check_asks_the_run_for_the_default_profile_only() {
        let mut asked = Vec::new();

        ui_check(|names| {
            asked = names.to_vec();
            Ok(Vec::new())
        })
        .unwrap();

        assert_eq!(asked, [DEFAULT_PROFILE]);
    }

    /// The text of each failure `ui_check` finds in `folder`.
    fn ui_check_texts(folder: &Path) -> Vec<String> {
        ui_check_of(folder)
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn ui_check_returns_the_failures_of_evidence_with_unchanged_screens() {
        let folder = repository_evidence(&[
            1, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
        ]);

        assert_eq!(
            ui_check_texts(folder.path()),
            ["`02-open-series.png` has the pixels of `01-start.png`"]
        );
    }

    #[test]
    fn ui_check_checks_the_screenshot_of_every_repository_step() {
        let folder =
            repository_evidence(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 1]);

        assert_eq!(
            ui_check_texts(folder.path()),
            ["`18-ask-quit.png` has the pixels of `01-start.png`"]
        );
    }

    #[test]
    fn ui_check_returns_the_failure_of_a_run_that_kept_no_progress_file() {
        let folder = repository_evidence(&[
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
        ]);
        let progress = folder.path().join(run::PROGRESS_FILE);
        std::fs::remove_file(&progress).unwrap();

        let failures = ui_check_of(folder.path()).unwrap();

        assert!(
            matches!(
                failures.as_slice(),
                [CheckFailure::UnreadableProgress { file, .. }] if *file == progress
            ),
            "{failures:?}"
        );
    }

    #[test]
    fn a_ui_check_with_check_failures_exits_with_1() {
        let folder = repository_evidence(&[
            1, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
        ]);

        assert_eq!(exit_status(&ui_check_of(folder.path())), 1);
    }

    #[test]
    fn a_ui_check_without_failures_exits_with_0() {
        let folder = repository_evidence(&[
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
        ]);

        assert_eq!(exit_status(&ui_check_of(folder.path())), 0);
    }

    #[test]
    fn an_interrupted_ui_check_exits_with_130() {
        let outcome = ui_check(|_| Err(RunError::Interrupted));

        assert_eq!(exit_status(&outcome), 130);
    }

    fn arguments(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn ui_check_takes_no_arguments() {
        assert_eq!(
            parse_command(&arguments(&["ui-check"])),
            Some((UI_CHECK, &[][..]))
        );
        assert_eq!(parse_command(&arguments(&["ui-check", "tv-720"])), None);
    }

    #[test]
    fn ui_evidence_passes_on_its_profiles() {
        let words = arguments(&["ui-evidence", "tv-720", "deck-lcd"]);

        assert_eq!(parse_command(&words), Some((UI_EVIDENCE, &words[1..])));
    }

    #[test]
    fn no_command_or_an_unknown_one_parses_to_nothing() {
        assert_eq!(parse_command(&[]), None);
        assert_eq!(parse_command(&arguments(&["ui-test"])), None);
    }

    #[test]
    fn flatpak_sources_takes_no_arguments() {
        assert_eq!(
            parse_command(&arguments(&["flatpak-sources"])),
            Some((FLATPAK_SOURCES, &[][..]))
        );
        assert_eq!(
            parse_command(&arguments(&["flatpak-sources", "Cargo.lock"])),
            None
        );
    }

    #[test]
    fn flatpak_takes_no_arguments() {
        assert_eq!(
            parse_command(&arguments(&["flatpak"])),
            Some((FLATPAK, &[][..]))
        );
        assert_eq!(parse_command(&arguments(&["flatpak", "--sandbox"])), None);
    }

    #[test]
    fn hygiene_takes_no_arguments() {
        assert_eq!(
            parse_command(&arguments(&["hygiene"])),
            Some((HYGIENE, &[][..]))
        );
        assert_eq!(parse_command(&arguments(&["hygiene", "src"])), None);
    }

    #[test]
    fn a_hygiene_check_without_failures_reports_nothing() {
        assert!(hygiene_report(&Ok(Vec::new())).is_empty());
    }

    #[test]
    fn a_hygiene_check_without_failures_exits_with_0() {
        assert_eq!(hygiene_status(&hygiene_report(&Ok(Vec::new()))), 0);
    }

    #[test]
    fn a_hygiene_check_with_a_failure_exits_with_1() {
        let failures = vec![Failure::Missing {
            file: PathBuf::from("src/gone.rs"),
            listed: 600,
        }];

        assert_eq!(hygiene_status(&hygiene_report(&Ok(failures))), 1);
    }

    #[test]
    fn a_hygiene_check_reports_each_failure_on_a_line_of_its_own() {
        let failures = vec![
            Failure::Missing {
                file: PathBuf::from("src/gone.rs"),
                listed: 600,
            },
            Failure::Search {
                rule: "rules/design.md",
                finding: "ui/main.slint:3:#ffffff".to_owned(),
            },
        ];

        assert_eq!(
            hygiene_report(&Ok(failures)),
            [
                "hygiene: xtask/hygiene-baseline.txt lists src/gone.rs with 600 production lines, \
                 but no counted file has that path",
                "hygiene: rules/design.md: ui/main.slint:3:#ffffff",
            ]
        );
    }

    #[test]
    fn a_hygiene_check_stopped_by_an_error_reports_it() {
        let error = HygieneError::RgFailed {
            rule: "rules/specs.md",
            stderr: "specs: No such file or directory".to_owned(),
        };

        assert_eq!(
            hygiene_report(&Err(error)),
            [
                "hygiene: rg failed on the search of rules/specs.md: specs: No such file or directory"
            ]
        );
    }

    #[test]
    fn release_entry_parses_with_its_version_and_date_only() {
        let words = arguments(&["release-entry", "0.1.1", "2026-12-20"]);
        assert_eq!(parse_command(&words), Some((RELEASE_ENTRY, &words[1..])));
        assert_eq!(parse_command(&arguments(&["release-entry", "0.1.1"])), None);
        assert_eq!(
            parse_command(&arguments(&["release-entry", "0.1.1", "2026-12-20", "x"])),
            None
        );
    }

    #[test]
    fn demo_library_parses_with_no_folder_or_one() {
        let no_folder = arguments(&["demo-library"]);
        assert_eq!(parse_command(&no_folder), Some((DEMO_LIBRARY, &[][..])));
        let one_folder = arguments(&["demo-library", "/tmp/demo"]);
        assert_eq!(
            parse_command(&one_folder),
            Some((DEMO_LIBRARY, &one_folder[1..]))
        );
    }

    #[test]
    fn demo_library_parses_to_nothing_with_two_folders() {
        assert_eq!(
            parse_command(&arguments(&["demo-library", "/tmp/demo", "/tmp/more"])),
            None
        );
    }

    #[test]
    fn demo_parses_with_no_folder_or_one() {
        let no_folder = arguments(&["demo"]);
        assert_eq!(parse_command(&no_folder), Some((DEMO, &[][..])));
        let one_folder = arguments(&["demo", "/tmp/demo"]);
        assert_eq!(parse_command(&one_folder), Some((DEMO, &one_folder[1..])));
    }

    #[test]
    fn demo_parses_to_nothing_with_two_folders() {
        assert_eq!(
            parse_command(&arguments(&["demo", "/tmp/demo", "/tmp/more"])),
            None
        );
    }

    #[test]
    fn ui_diff_parses_with_no_commit_or_one() {
        let no_commit = arguments(&["ui-diff"]);
        assert_eq!(parse_command(&no_commit), Some((UI_DIFF, &[][..])));
        let one_commit = arguments(&["ui-diff", "HEAD~3"]);
        assert_eq!(
            parse_command(&one_commit),
            Some((UI_DIFF, &one_commit[1..]))
        );
        assert_eq!(
            parse_command(&arguments(&["ui-diff", "HEAD~3", "main"])),
            None
        );
    }

    /// What `cargo_job` gives for a job of `stage` in `folder`, drawing to `renders`, when the
    /// `cargo` it is given is a script with the `body`.
    fn run_cargo_job(
        body: &str,
        stage: ui_diff::Stage,
        folder: &Path,
        renders: &Path,
    ) -> Result<(), String> {
        let cargo = tool::tests::write_script(folder, "cargo", body);
        let job = Job {
            stage,
            folder: folder.to_owned(),
            renders: renders.to_owned(),
            target: None,
        };

        cargo_job(&cargo)(&job)
    }

    #[test]
    fn a_job_runs_as_its_command_of_the_given_cargo_in_its_folder() {
        let folder = TempDir::new().unwrap();
        let renders = TempDir::new().unwrap();

        run_cargo_job(
            r#"printf '%s\n' "$(pwd -P)" "$*" "$SHURIKEN_UI_RENDERS" > ran.txt"#,
            ui_diff::Stage::Draw,
            folder.path(),
            renders.path(),
        )
        .unwrap();

        let ran = std::fs::read_to_string(folder.path().join("ran.txt")).unwrap();
        assert_eq!(
            ran.lines().collect::<Vec<_>>(),
            [
                folder.path().canonicalize().unwrap().to_str().unwrap(),
                "test --package shuriken --test ui",
                renders.path().to_str().unwrap(),
            ]
        );
    }

    #[test]
    fn a_job_whose_cargo_fails_gives_its_command_and_status() {
        let folder = TempDir::new().unwrap();
        let renders = TempDir::new().unwrap();

        let reason = run_cargo_job(
            "exit 3",
            ui_diff::Stage::Build,
            folder.path(),
            renders.path(),
        )
        .unwrap_err();

        assert!(
            reason.contains("cargo test --package shuriken --test ui --no-run"),
            "{reason}"
        );
        assert!(reason.contains("exit status: 3"), "{reason}");
    }

    #[test]
    fn usage_names_ui_check_and_ui_evidence() {
        assert!(USAGE.contains("ui-check"));
        assert!(USAGE.contains("ui-evidence"));
    }

    #[test]
    fn usage_names_flatpak_sources() {
        assert!(USAGE.contains("\n  flatpak-sources "));
    }

    #[test]
    fn usage_names_flatpak() {
        assert!(USAGE.contains("\n  flatpak "));
    }

    #[test]
    fn usage_names_demo_library() {
        assert!(USAGE.contains("\n  demo-library "));
    }

    fn usage_of_demo_library() -> &'static str {
        USAGE
            .split("\n  demo-library ")
            .nth(1)
            .and_then(|rest| rest.split("\n  demo ").next())
            .unwrap()
    }

    #[test]
    fn usage_names_the_demo_series_under_demo_library() {
        assert!(
            usage_of_demo_library().contains("three full-length Gantz episodes with chapters,")
        );
    }

    #[test]
    fn usage_names_the_demo_film_under_demo_library() {
        assert!(
            usage_of_demo_library()
                .contains("and an English film whose subtitles do not show at first")
        );
    }

    #[test]
    fn usage_names_demo() {
        assert!(USAGE.contains("\n  demo [<folder>] "));
    }

    #[test]
    fn usage_names_the_default_folder_of_both_demo_commands() {
        let demo_commands = USAGE
            .split("\n  demo-library ")
            .nth(1)
            .and_then(|rest| rest.split("\n  hygiene ").next())
            .unwrap();
        assert_eq!(demo_commands.matches("~/.cache/shuriken-demo").count(), 2);
    }

    #[test]
    fn usage_names_ui_diff() {
        assert!(USAGE.contains("\n  ui-diff [<commit>] "));
    }

    #[test]
    fn usage_names_hygiene() {
        assert!(USAGE.contains("\n  hygiene "));
    }
}
