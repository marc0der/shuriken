//! The demo library's build: every file of the test library's list made as a short video that
//! plays, with its picture, sound and subtitles encoded by `ffmpeg` and its size padded to the
//! listed one, and a rerun that makes only the files still missing or of the wrong size
//! (`specs/016-demo-library.md`, FR-1, FR-2, FR-6 and FR-7). The demo series' episodes are made
//! full-length and unpadded, with their chapters, and only when missing
//! (`specs/022-skip-countdown.md`, FR-8 to FR-11), and so is the demo film, with its English audio
//! (`specs/027-chapter-seeks.md`, FR-24).

use std::collections::BTreeSet;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{self, Path, PathBuf};
use std::process::Command;

use xtask::demo_media::{
    self, CHAPTERS_FILE, INTER_FILE, MADE_FILE, NOTO_SANS_JP_FILE, PARTIAL_FOLDER, STATE_FOLDER,
    SUBTITLES_FILE, Unlisted,
};
use xtask::library::{self, Entry, MalformedLine};
use xtask::preflight::{self, PreflightError};

use crate::clip::{self, ClipError, FFMPEG};
use crate::tool::{self, ToolError};

/// The demo library's folder below the cache folder.
const DEMO_FOLDER: &str = "shuriken-demo";

/// Attached to each demo file, so mpv draws its Japanese subtitles without a system font.
const NOTO_SANS_JP: &[u8] = include_bytes!("../../ui/fonts/NotoSansJP-Regular.otf");

#[derive(Debug, thiserror::Error)]
pub(crate) enum DemoLibraryError {
    #[error(transparent)]
    MissingTool(#[from] PreflightError),
    #[error(transparent)]
    List(#[from] MalformedLine),
    #[error("HOME is unset or empty; name the demo library's folder as an argument")]
    NoHome,
    #[error("cannot resolve {} to an absolute path: {source}", path.display())]
    Resolve { path: PathBuf, source: io::Error },
    #[error("{} holds files demo-library did not make, such as {}; name another folder", folder.display(), file.display())]
    Foreign { folder: PathBuf, file: PathBuf },
    #[error("cannot read {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot write {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("cannot encode {}: {source}", path.display())]
    Encode { path: PathBuf, source: ToolError },
    #[error("cannot pad {}: {source}", path.display())]
    Pad { path: PathBuf, source: ClipError },
}

impl DemoLibraryError {
    fn read(path: &Path) -> impl FnOnce(io::Error) -> Self {
        let path = path.to_owned();
        move |source| Self::Read { path, source }
    }

    fn write(path: &Path) -> impl FnOnce(io::Error) -> Self {
        let path = path.to_owned();
        move |source| Self::Write { path, source }
    }
}

/// The demo library's folder when the command names none: `shuriken-demo` in `cache_home`, an
/// `XDG_CACHE_HOME` value, when that is an absolute path, else in `.cache` below `home`, a `HOME`
/// value.
///
/// # Errors
///
/// Returns [`DemoLibraryError::NoHome`] when `cache_home` is no absolute path and `home` is unset
/// or empty.
pub(crate) fn default_folder(
    home: Option<OsString>,
    cache_home: Option<OsString>,
) -> Result<PathBuf, DemoLibraryError> {
    let absolute_cache_home = cache_home
        .map(PathBuf::from)
        .filter(|cache_home| cache_home.is_absolute());
    if let Some(cache_home) = absolute_cache_home {
        return Ok(cache_home.join(DEMO_FOLDER));
    }
    match home {
        Some(home) if !home.is_empty() => Ok(Path::new(&home).join(".cache").join(DEMO_FOLDER)),
        _ => Err(DemoLibraryError::NoHome),
    }
}

/// The demo library's folder that the command's `arguments` name, else the [`default_folder`] of
/// `home` and `cache_home`.
///
/// # Errors
///
/// Returns [`DemoLibraryError::NoHome`] when `arguments` name no folder and [`default_folder`]
/// finds none.
pub(crate) fn folder_named(
    arguments: &[String],
    home: Option<OsString>,
    cache_home: Option<OsString>,
) -> Result<PathBuf, DemoLibraryError> {
    match arguments {
        [folder] => Ok(PathBuf::from(folder)),
        _ => default_folder(home, cache_home),
    }
}

/// Makes each file of the test library's list below `folder` that is missing or of the wrong
/// size, and each missing file of [`demo_media::UNLISTED`], as [`build_with`] does, with the
/// `ffmpeg` the `PATH` of this process finds.
///
/// # Errors
///
/// Returns [`DemoLibraryError::List`] when the list is malformed, and what [`build_with`] returns.
pub(crate) fn build(folder: &Path, on_made: impl FnMut(&Path)) -> Result<(), DemoLibraryError> {
    let path = env::var_os("PATH").unwrap_or_default();
    build_with(
        &path,
        folder,
        &library::entries()?,
        &demo_media::UNLISTED,
        on_made,
    )
}

/// Makes the file of each of `entries` below `folder` that is missing or not of its entry's size,
/// then each of `unlisted` that has no file at its path, creating `folder` and its parents, and
/// calls `on_made` with the path of each file it makes once it is in place. It finds `ffmpeg` in
/// `path`, a `PATH` value, and checks that `folder` holds no file the build did not make, before
/// it writes anything. Each file of `entries` lasts [`demo_media::seconds`] of its path and has
/// the size of its entry. A file of `unlisted` lasts [`Unlisted::seconds`] and keeps the size its
/// encoding gives it: an episode has its chapters, a film English audio. It removes the
/// [`PARTIAL_FOLDER`] of `folder`, which an earlier run may have left, encodes there one master for
/// each length it still needs, and removes it again after the last file. It moves a file to its
/// path only when finished, after it records the file in the demo library's record of made files.
///
/// # Errors
///
/// Returns [`DemoLibraryError::MissingTool`] when `path` holds no `ffmpeg`,
/// [`DemoLibraryError::Foreign`] when `folder` holds a file that is not in the record of made
/// files, then the first error of reading, writing, encoding or padding, naming the file it was
/// making: the path of an entry's file or an unlisted one, else the shared file or folder in the
/// [`PARTIAL_FOLDER`].
pub(crate) fn build_with(
    path: &OsStr,
    folder: &Path,
    entries: &[Entry],
    unlisted: &[Unlisted],
    mut on_made: impl FnMut(&Path),
) -> Result<(), DemoLibraryError> {
    let ffmpeg = locate_ffmpeg(path)?;
    refuse_foreign_files(folder)?;
    let partial = folder.join(STATE_FOLDER).join(PARTIAL_FOLDER);
    remove_partial(&partial)?;
    let missing = missing_entries(folder, entries)?;
    let missing_unlisted = missing_unlisted(folder, unlisted)?;
    fs::create_dir_all(&partial).map_err(DemoLibraryError::write(&partial))?;
    for (file, contents) in [(INTER_FILE, clip::INTER), (NOTO_SANS_JP_FILE, NOTO_SANS_JP)] {
        let file = partial.join(file);
        fs::write(&file, contents).map_err(DemoLibraryError::write(&file))?;
    }
    let mut lengths: BTreeSet<u32> = missing
        .iter()
        .map(|(_, entry)| demo_media::seconds(&entry.path))
        .collect();
    lengths.extend(missing_unlisted.iter().map(|(_, file)| file.seconds()));
    for seconds in lengths {
        let master = partial.join(demo_media::master_file(seconds));
        run_ffmpeg(&ffmpeg, &partial, demo_media::master_arguments(seconds)).map_err(|source| {
            DemoLibraryError::Encode {
                path: master,
                source,
            }
        })?;
    }
    for (index, entry) in missing {
        let made = make_file(&ffmpeg, folder, &partial, index, entry)?;
        on_made(&made);
    }
    for (index, file) in missing_unlisted {
        let made = make_unlisted_file(&ffmpeg, folder, &partial, index, file)?;
        on_made(&made);
    }
    remove_partial(&partial)
}

/// Stops with [`DemoLibraryError::Foreign`] when `folder` holds a file that the record of made
/// files lacks. The [`STATE_FOLDER`], and so the partial files below it, is no part of the walk.
fn refuse_foreign_files(folder: &Path) -> Result<(), DemoLibraryError> {
    let record = folder.join(STATE_FOLDER).join(MADE_FILE);
    let made = demo_media::made(folder).map_err(DemoLibraryError::read(&record))?;
    let foreign =
        demo_media::foreign_file(folder, &made).map_err(DemoLibraryError::read(folder))?;
    match foreign {
        Some(file) => Err(DemoLibraryError::Foreign {
            folder: folder.to_owned(),
            file,
        }),
        None => Ok(()),
    }
}

fn remove_partial(partial: &Path) -> Result<(), DemoLibraryError> {
    match fs::remove_dir_all(partial) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(DemoLibraryError::write(partial)(error))
        }
        _ => Ok(()),
    }
}

/// The entries whose file below `folder` is absent or not of its listed size, each with its index
/// in `entries`, which names its file in the partial folder.
fn missing_entries<'a>(
    folder: &Path,
    entries: &'a [Entry],
) -> Result<Vec<(usize, &'a Entry)>, DemoLibraryError> {
    let mut missing = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let target = folder.join(&entry.path);
        let in_place = match fs::metadata(&target) {
            Ok(metadata) => metadata.is_file() && metadata.len() == entry.size,
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => return Err(DemoLibraryError::read(&target)(error)),
        };
        if !in_place {
            missing.push((index, entry));
        }
    }
    Ok(missing)
}

/// The files of `unlisted` with no file at their path below `folder`, each with its index in
/// `unlisted`, which names its file in the partial folder. A file of any size is in place.
fn missing_unlisted<'a>(
    folder: &Path,
    unlisted: &'a [Unlisted],
) -> Result<Vec<(usize, &'a Unlisted)>, DemoLibraryError> {
    let mut missing = Vec::new();
    for (index, file) in unlisted.iter().enumerate() {
        let target = folder.join(file.path());
        let in_place = match fs::metadata(&target) {
            Ok(metadata) => metadata.is_file(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => return Err(DemoLibraryError::read(&target)(error)),
        };
        if !in_place {
            missing.push((index, file));
        }
    }
    Ok(missing)
}

/// The absolute path of the `ffmpeg` that `path`, a `PATH` value, holds. It runs in another
/// folder, where a relative path to it would lead elsewhere.
fn locate_ffmpeg(path: &OsStr) -> Result<PathBuf, DemoLibraryError> {
    let found = preflight::find(FFMPEG, path)?;
    path::absolute(&found).map_err(|source| DemoLibraryError::Resolve {
        path: found,
        source,
    })
}

/// Makes the file of `entry` as `<index>.mkv` in `partial`, then moves it to its path below
/// `folder` and returns that path.
fn make_file(
    ffmpeg: &Path,
    folder: &Path,
    partial: &Path,
    index: usize,
    entry: &Entry,
) -> Result<PathBuf, DemoLibraryError> {
    let target = folder.join(&entry.path);
    let seconds = demo_media::seconds(&entry.path);
    let name = entry.path.file_stem().unwrap_or_default().to_string_lossy();
    fs::write(
        partial.join(SUBTITLES_FILE),
        demo_media::subtitles(&name, seconds),
    )
    .map_err(DemoLibraryError::write(&target))?;
    let output = format!("{index}.mkv");
    let arguments = demo_media::mux_arguments(seconds, Path::new(&output));
    run_ffmpeg(ffmpeg, partial, arguments).map_err(|source| DemoLibraryError::Encode {
        path: target.clone(),
        source,
    })?;
    let finished = partial.join(output);
    pad(&finished, entry.size, &target)?;
    move_into_place(folder, &finished, &entry.path)
}

/// Makes `file` in `partial` with no padding, then moves it to its path below `folder` and
/// returns that path. An episode is `series-<index>.mkv` there, with its chapters and cues, and a
/// film `film-<index>.mkv`, with its cues: the name keeps it from the `<index>.mkv` of an entry.
fn make_unlisted_file(
    ffmpeg: &Path,
    folder: &Path,
    partial: &Path,
    index: usize,
    file: &Unlisted,
) -> Result<PathBuf, DemoLibraryError> {
    let target = folder.join(file.path());
    let (inputs, output, arguments) = match file {
        Unlisted::Episode(episode) => {
            let output = format!("series-{index}.mkv");
            let arguments = demo_media::series_mux_arguments(Path::new(&output));
            let inputs = vec![
                (SUBTITLES_FILE, demo_media::series_subtitles(episode)),
                (CHAPTERS_FILE, demo_media::chapters_metadata(episode)),
            ];
            (inputs, output, arguments)
        }
        Unlisted::Film(_) => {
            let output = format!("film-{index}.mkv");
            let arguments = demo_media::film_mux_arguments(Path::new(&output));
            let inputs = vec![(SUBTITLES_FILE, demo_media::film_subtitles())];
            (inputs, output, arguments)
        }
    };
    for (input, contents) in inputs {
        fs::write(partial.join(input), contents).map_err(DemoLibraryError::write(&target))?;
    }
    run_ffmpeg(ffmpeg, partial, arguments).map_err(|source| DemoLibraryError::Encode {
        path: target.clone(),
        source,
    })?;
    move_into_place(folder, &partial.join(output), file.path())
}

/// Records `path`, relative to `folder`, as made, then moves the `finished` file to it and
/// returns the path below `folder`.
fn move_into_place(
    folder: &Path,
    finished: &Path,
    path: &Path,
) -> Result<PathBuf, DemoLibraryError> {
    let target = folder.join(path);
    demo_media::record_made(folder, path).map_err(DemoLibraryError::write(&target))?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(DemoLibraryError::write(parent))?;
    }
    fs::rename(finished, &target).map_err(DemoLibraryError::write(&target))?;
    Ok(target)
}

/// Pads the file at `finished` to `listed` bytes with an EBML Void element, as `clip::install`
/// does, naming `target`, the path it will move to, in an error.
fn pad(finished: &Path, listed: u64, target: &Path) -> Result<(), DemoLibraryError> {
    let size = fs::metadata(finished)
        .map_err(DemoLibraryError::write(target))?
        .len();
    let header = clip::void_header(size, listed).map_err(|source| DemoLibraryError::Pad {
        path: target.to_owned(),
        source,
    })?;
    clip::append_padding(finished, &header, listed).map_err(DemoLibraryError::write(target))
}

fn run_ffmpeg(
    ffmpeg: &Path,
    working_folder: &Path,
    arguments: Vec<OsString>,
) -> Result<(), ToolError> {
    let mut command = Command::new(ffmpeg);
    command.current_dir(working_folder).args(arguments);
    tool::run(command).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    use tempfile::TempDir;

    use crate::clip::tests::read_at;
    use crate::tool::tests::write_script;

    const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/fonts");
    const STAND_IN_OUTPUT: &[u8] = b"stand-in";
    const VOID_HEADER_LEN: u64 = 9;
    const MIB: u64 = 1024 * 1024;

    fn entry(size: u64, path: &str) -> Entry {
        Entry {
            size,
            path: PathBuf::from(path),
        }
    }

    const FILM: &str = "Films/Akira (1988).mkv";
    const EPISODE: &str = "Anime/葬送のフリーレン/葬送のフリーレン 第01話 冒険の終わり.mkv";
    const YEAR_FILM: &str = "Films/Spirited Away (2001)/Spirited Away (2001).mp4";
    /// The files of the test library's list that last 5 minutes; every other one is an episode.
    const LISTED_FILMS: [&str; 7] = [
        "Films/Akira (1988).mkv",
        "Films/Paprika (2006).mp4",
        "Films/Tokyo Godfathers (2003).mkv",
        "Films/Amélie (2001)/Amélie (2001).mkv",
        "Films/Perfect Blue (1997)/Perfect Blue (1997).mkv",
        "Films/Spirited Away (2001)/Spirited Away (2001).mkv",
        "Films/My.Neighbor.Totoro.1988.1080p.BluRay.X264-AMIABLE.mkv",
    ];

    fn entries() -> Vec<Entry> {
        vec![
            entry(4096, FILM),
            entry(8192, EPISODE),
            entry(5000, YEAR_FILM),
        ]
    }

    /// A folder holding an `ffmpeg` that, for each run, appends to `ffmpeg.log` beside it the
    /// folder it ran in, the files there, whether the fonts there are the repository's, its
    /// arguments, the subtitles and the chapters there, then writes `stand-in` to its last
    /// argument.
    struct StandIn {
        folder: TempDir,
    }

    impl StandIn {
        fn new() -> Self {
            Self::running("printf stand-in > \"$last\"")
        }

        fn running(last_step: &str) -> Self {
            let folder = TempDir::new().unwrap();
            let log = folder.path().join("ffmpeg.log");
            let body = format!(
                "echo \"run in $PWD\" >> '{log}'\n\
                 echo files $(ls) >> '{log}'\n\
                 echo \"fonts $(cmp -s Inter-Regular.ttf '{fonts}/Inter-Regular.ttf' && echo inter) \
                 $(cmp -s NotoSansJP-Regular.otf '{fonts}/NotoSansJP-Regular.otf' && echo noto)\" >> '{log}'\n\
                 echo \"arguments $*\" >> '{log}'\n\
                 cat subtitles.ass >> '{log}' 2>/dev/null\n\
                 cat chapters.txt >> '{log}' 2>/dev/null\n\
                 for last; do :; done\n\
                 {last_step}",
                log = log.display(),
                fonts = FONTS,
            );
            write_script(folder.path(), "ffmpeg", &body);
            Self { folder }
        }

        fn path(&self) -> &OsStr {
            self.folder.path().as_os_str()
        }

        fn log(&self) -> String {
            fs::read_to_string(self.folder.path().join("ffmpeg.log")).unwrap_or_default()
        }

        fn lines_starting(&self, start: &str) -> Vec<String> {
            self.log()
                .lines()
                .filter(|line| line.starts_with(start))
                .map(str::to_owned)
                .collect()
        }

        /// The last argument of each run, the file it writes, in the order they ran.
        fn outputs(&self) -> Vec<String> {
            self.lines_starting("arguments ")
                .iter()
                .map(|line| line.rsplit(' ').next().unwrap().to_owned())
                .collect()
        }

        /// Each chapter the runs logged from `chapters.txt`, as `<start>-<end> <title>`, in the
        /// order they ran.
        fn chapters(&self) -> Vec<String> {
            let values = |field: &str| -> Vec<String> {
                let prefix = format!("{field}=");
                self.lines_starting(&prefix)
                    .iter()
                    .map(|line| line[prefix.len()..].to_owned())
                    .collect()
            };
            let (starts, ends, titles) = (values("START"), values("END"), values("title"));
            starts
                .iter()
                .zip(&ends)
                .zip(&titles)
                .map(|((start, end), title)| format!("{start}-{end} {title}"))
                .collect()
        }

        /// The master and the output file of each run that muxes a file, in the order they ran.
        fn muxes(&self) -> Vec<(String, String)> {
            self.lines_starting("arguments ")
                .iter()
                .filter(|line| line.contains(" -attach "))
                .map(|line| {
                    let words: Vec<&str> = line.split(' ').collect();
                    let master = words.iter().position(|word| *word == "-i").unwrap() + 1;
                    (
                        words[master].to_owned(),
                        (*words.last().unwrap()).to_owned(),
                    )
                })
                .collect()
        }
    }

    fn partial(library: &Path) -> PathBuf {
        library.join(".shuriken-demo/partial")
    }

    #[test]
    fn build_with_runs_every_ffmpeg_in_the_partial_folder_that_holds_the_fonts() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();

        build_with(stand_in.path(), library.path(), &entries(), &[], |_| {}).unwrap();

        let expected_folder = format!("run in {}", partial(library.path()).display());
        assert_eq!(stand_in.lines_starting("run in "), vec![expected_folder; 5]);
        assert_eq!(
            stand_in.lines_starting("fonts "),
            vec!["fonts inter noto"; 5]
        );
    }

    #[test]
    fn build_with_encodes_one_master_for_each_length_before_it_muxes_any_file() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();

        build_with(stand_in.path(), library.path(), &entries(), &[], |_| {}).unwrap();

        assert_eq!(
            stand_in.outputs(),
            [
                "master-180.mkv",
                "master-300.mkv",
                "0.mkv",
                "1.mkv",
                "2.mkv"
            ]
        );
    }

    #[test]
    fn build_with_gives_each_file_a_cue_of_its_name_without_extension_for_its_length() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();

        build_with(stand_in.path(), library.path(), &entries(), &[], |_| {}).unwrap();

        assert_eq!(
            stand_in.lines_starting("Dialogue: "),
            [
                "Dialogue: 0,0:00:00.00,0:05:00.00,Default,,0,0,0,,Akira (1988)",
                "Dialogue: 0,0:00:00.00,0:03:00.00,Default,,0,0,0,,葬送のフリーレン 第01話 冒険の終わり",
                "Dialogue: 0,0:00:00.00,0:05:00.00,Default,,0,0,0,,Spirited Away (2001)",
            ]
        );
    }

    #[test]
    fn build_with_moves_each_file_to_its_path_records_it_and_reports_it_in_order() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let mut reported = Vec::new();

        build_with(stand_in.path(), library.path(), &entries(), &[], |path| {
            reported.push(path.to_owned());
        })
        .unwrap();

        let expected: Vec<PathBuf> = [FILM, EPISODE, YEAR_FILM]
            .map(|path| library.path().join(path))
            .into();
        assert_eq!(reported, expected);
        assert!(expected.iter().all(|path| path.is_file()));
        assert_eq!(
            demo_media::made(library.path()).unwrap(),
            [FILM, EPISODE, YEAR_FILM]
                .map(PathBuf::from)
                .into_iter()
                .collect::<HashSet<_>>()
        );
        assert!(!partial(library.path()).join("0.mkv").exists());
    }

    #[test]
    fn build_with_pads_each_file_with_a_void_header_after_its_encoded_video() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();

        build_with(stand_in.path(), library.path(), &entries(), &[], |_| {}).unwrap();

        let file = library.path().join(EPISODE);
        let output_len = STAND_IN_OUTPUT.len() as u64;
        let mut header = vec![0xEC, 0x01];
        header.extend_from_slice(&(8192 - output_len - VOID_HEADER_LEN).to_be_bytes()[1..]);
        assert_eq!(fs::metadata(&file).unwrap().len(), 8192);
        assert_eq!(read_at(&file, 0, STAND_IN_OUTPUT.len()), STAND_IN_OUTPUT);
        assert_eq!(read_at(&file, output_len, 9), header);
    }

    #[test]
    fn build_with_refuses_a_file_too_large_for_its_size_and_leaves_nothing_at_its_path() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let entries = [entry(4096, FILM), entry(10, EPISODE)];

        let error = build_with(stand_in.path(), library.path(), &entries, &[], |_| {}).unwrap_err();

        assert!(
            matches!(&error, DemoLibraryError::Pad { path, source: ClipError::TooLarge { .. } }
                if *path == library.path().join(EPISODE)),
            "{error:?}"
        );
        assert!(library.path().join(FILM).is_file());
        assert!(!library.path().join(EPISODE).exists());
    }

    #[test]
    fn build_with_names_the_master_it_cannot_encode_and_makes_no_file() {
        let stand_in = StandIn::running("exit 1");
        let library = TempDir::new().unwrap();

        let error =
            build_with(stand_in.path(), library.path(), &entries(), &[], |_| {}).unwrap_err();

        assert!(
            matches!(&error, DemoLibraryError::Encode { path, .. }
                if *path == partial(library.path()).join("master-180.mkv")),
            "{error:?}"
        );
        assert!(demo_media::made(library.path()).unwrap().is_empty());
    }

    #[test]
    fn build_with_records_a_file_before_it_moves_it() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let blocked = library.path().join(FILM);
        fs::create_dir_all(&blocked).unwrap();

        let error =
            build_with(stand_in.path(), library.path(), &entries(), &[], |_| {}).unwrap_err();

        assert!(
            matches!(&error, DemoLibraryError::Write { path, .. } if *path == blocked),
            "{error:?}"
        );
        assert!(
            demo_media::made(library.path())
                .unwrap()
                .contains(Path::new(FILM))
        );
    }

    #[test]
    fn default_folder_of_an_unset_cache_home_is_shuriken_demo_in_the_cache_folder_of_home() {
        let folder = default_folder(Some("/home/marco".into()), None).unwrap();

        assert_eq!(folder, PathBuf::from("/home/marco/.cache/shuriken-demo"));
    }

    #[test]
    fn default_folder_of_an_absolute_cache_home_is_shuriken_demo_in_it() {
        let folder =
            default_folder(Some("/home/marco".into()), Some("/var/tmp/cache".into())).unwrap();

        assert_eq!(folder, PathBuf::from("/var/tmp/cache/shuriken-demo"));
    }

    #[test]
    fn default_folder_of_an_absolute_cache_home_needs_no_home() {
        let folder = default_folder(None, Some("/var/tmp/cache".into())).unwrap();

        assert_eq!(folder, PathBuf::from("/var/tmp/cache/shuriken-demo"));
    }

    #[test]
    fn default_folder_of_a_relative_cache_home_is_the_one_below_home() {
        let folder = default_folder(Some("/home/marco".into()), Some("cache".into())).unwrap();

        assert_eq!(folder, PathBuf::from("/home/marco/.cache/shuriken-demo"));
    }

    #[test]
    fn default_folder_of_an_empty_cache_home_is_the_one_below_home() {
        let folder = default_folder(Some("/home/marco".into()), Some("".into())).unwrap();

        assert_eq!(folder, PathBuf::from("/home/marco/.cache/shuriken-demo"));
    }

    #[test]
    fn default_folder_of_an_unset_home_asks_for_a_folder_argument() {
        let error = default_folder(None, None).unwrap_err();

        assert!(matches!(error, DemoLibraryError::NoHome), "{error:?}");
        assert!(error.to_string().contains("as an argument"), "{error}");
    }

    #[test]
    fn default_folder_of_an_empty_home_asks_for_a_folder_argument() {
        let error = default_folder(Some(OsString::new()), None).unwrap_err();

        assert!(matches!(error, DemoLibraryError::NoHome), "{error:?}");
    }

    #[test]
    fn default_folder_of_a_relative_cache_home_without_a_home_asks_for_a_folder_argument() {
        let error = default_folder(None, Some("cache".into())).unwrap_err();

        assert!(matches!(error, DemoLibraryError::NoHome), "{error:?}");
    }

    #[test]
    fn folder_named_is_the_argument_even_without_a_home() {
        let folder = folder_named(&["/tmp/demo".to_owned()], None, None).unwrap();

        assert_eq!(folder, PathBuf::from("/tmp/demo"));
    }

    #[test]
    fn folder_named_is_the_argument_even_with_a_cache_home() {
        let folder = folder_named(
            &["/tmp/demo".to_owned()],
            Some("/home/marco".into()),
            Some("/var/tmp/cache".into()),
        )
        .unwrap();

        assert_eq!(folder, PathBuf::from("/tmp/demo"));
    }

    #[test]
    fn folder_named_without_an_argument_is_the_default_folder() {
        let folder = folder_named(
            &[],
            Some("/home/marco".into()),
            Some("/var/tmp/cache".into()),
        )
        .unwrap();

        assert_eq!(folder, PathBuf::from("/var/tmp/cache/shuriken-demo"));
    }

    #[test]
    fn folder_named_without_an_argument_or_a_home_asks_for_a_folder() {
        let error = folder_named(&[], None, None).unwrap_err();

        assert!(matches!(error, DemoLibraryError::NoHome), "{error:?}");
    }

    #[test]
    fn locate_ffmpeg_makes_a_relative_folder_of_path_absolute() {
        let stand_in = StandIn::new();
        let working_folder = env::current_dir().unwrap();
        let up: PathBuf = working_folder.components().skip(1).map(|_| "..").collect();
        let relative = up.join(stand_in.folder.path().strip_prefix("/").unwrap());

        let ffmpeg = locate_ffmpeg(relative.as_os_str()).unwrap();

        assert_eq!(ffmpeg, working_folder.join(relative).join("ffmpeg"));
    }

    fn is_listed_film(entry: &Entry) -> bool {
        LISTED_FILMS
            .iter()
            .any(|film| entry.path == Path::new(film))
    }

    #[test]
    fn first_build_makes_every_file_of_the_test_library_at_its_listed_path_and_size() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let listed = library::entries().unwrap();
        let mut reported = Vec::new();

        build_with(stand_in.path(), library.path(), &listed, &[], |path| {
            reported.push(path.to_owned());
        })
        .unwrap();

        let expected: Vec<(PathBuf, u64)> = listed
            .iter()
            .map(|entry| (library.path().join(&entry.path), entry.size))
            .collect();
        let made: Vec<(PathBuf, u64)> = reported
            .into_iter()
            .map(|path| {
                let size = fs::metadata(&path).unwrap().len();
                (path, size)
            })
            .collect();
        assert_eq!(made, expected);
        assert_eq!(
            demo_media::made(library.path()).unwrap().len(),
            listed.len()
        );
    }

    #[test]
    fn first_build_takes_under_4_mib_of_disk_for_all_listed_files_together() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let listed = library::entries().unwrap();

        build_with(stand_in.path(), library.path(), &listed, &[], |_| {}).unwrap();

        let space: u64 = listed
            .iter()
            .map(|entry| fs::metadata(library.path().join(&entry.path)).unwrap())
            .map(|metadata| library::disk_space(&metadata))
            .sum();
        assert!(space < 4 * MIB, "{space} bytes of disk");
    }

    #[test]
    fn first_build_gives_films_300_seconds_and_episodes_180_in_master_and_cue() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let listed = library::entries().unwrap();
        let films = listed.iter().filter(|entry| is_listed_film(entry)).count();
        assert_eq!(films, LISTED_FILMS.len());

        build_with(stand_in.path(), library.path(), &listed, &[], |_| {}).unwrap();

        let expected_muxes: Vec<(String, String)> = listed
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let master = if is_listed_film(entry) {
                    "master-300.mkv"
                } else {
                    "master-180.mkv"
                };
                (master.to_owned(), format!("{index}.mkv"))
            })
            .collect();
        let expected_cue_ends: Vec<&str> = listed
            .iter()
            .map(|entry| {
                if is_listed_film(entry) {
                    "0:05:00.00"
                } else {
                    "0:03:00.00"
                }
            })
            .collect();
        let cue_ends: Vec<String> = stand_in
            .lines_starting("Dialogue: ")
            .iter()
            .map(|cue| cue.split(',').nth(2).unwrap().to_owned())
            .collect();
        assert_eq!(stand_in.muxes(), expected_muxes);
        assert_eq!(cue_ends, expected_cue_ends);
    }

    #[test]
    fn first_build_with_an_empty_path_names_shell_nix_and_creates_no_folder() {
        let parent = TempDir::new().unwrap();
        let folder = parent.path().join(".cache/shuriken-demo");
        let mut reported = 0;

        let error = build_with(
            OsStr::new(""),
            &folder,
            &library::entries().unwrap(),
            &[],
            |_| reported += 1,
        )
        .unwrap_err();

        assert!(
            matches!(
                &error,
                DemoLibraryError::MissingTool(PreflightError::MissingTool { tool: "ffmpeg" })
            ),
            "{error:?}"
        );
        assert!(error.to_string().contains("shell.nix"), "{error}");
        assert_eq!(reported, 0);
        assert!(fs::read_dir(parent.path()).unwrap().next().is_none());
    }

    #[test]
    fn first_build_names_the_listed_path_of_the_file_it_cannot_encode_and_leaves_no_file_there() {
        let stand_in = StandIn::running("printf stand-in > \"$last\"\n[ \"$last\" != 3.mkv ]");
        let library = TempDir::new().unwrap();
        let listed = library::entries().unwrap();
        let failing = library.path().join(&listed[3].path);
        let mut reported = Vec::new();

        let error = build_with(stand_in.path(), library.path(), &listed, &[], |path| {
            reported.push(path.to_owned());
        })
        .unwrap_err();

        assert!(
            matches!(&error, DemoLibraryError::Encode { path, .. } if *path == failing),
            "{error:?}"
        );
        assert!(!failing.exists());
        let finished: Vec<PathBuf> = listed[..3]
            .iter()
            .map(|entry| library.path().join(&entry.path))
            .collect();
        assert_eq!(reported, finished);
        assert!(finished.iter().all(|path| path.is_file()));
        assert!(!library.path().join(&listed[4].path).exists());
    }

    fn mux(master: &str, output: &str) -> (String, String) {
        (master.to_owned(), output.to_owned())
    }

    /// A library that a first build made from [`entries`], with its own stand-in.
    fn built_library() -> TempDir {
        let library = TempDir::new().unwrap();
        build_with(
            StandIn::new().path(),
            library.path(),
            &entries(),
            &[],
            |_| {},
        )
        .unwrap();
        library
    }

    fn resize(file: &Path, size: u64) {
        fs::OpenOptions::new()
            .write(true)
            .open(file)
            .unwrap()
            .set_len(size)
            .unwrap();
    }

    #[test]
    fn rebuild_remakes_only_the_deleted_file_and_the_resized_one() {
        let library = built_library();
        fs::remove_file(library.path().join(FILM)).unwrap();
        resize(&library.path().join(EPISODE), 100);
        let stand_in = StandIn::new();
        let mut reported = Vec::new();

        build_with(stand_in.path(), library.path(), &entries(), &[], |path| {
            reported.push(path.to_owned());
        })
        .unwrap();

        assert_eq!(
            stand_in.muxes(),
            [
                mux("master-300.mkv", "0.mkv"),
                mux("master-180.mkv", "1.mkv")
            ]
        );
        assert_eq!(
            reported,
            [FILM, EPISODE].map(|path| library.path().join(path))
        );
        for (path, size) in [(FILM, 4096), (EPISODE, 8192), (YEAR_FILM, 5000)] {
            assert_eq!(
                fs::metadata(library.path().join(path)).unwrap().len(),
                size,
                "{path}"
            );
        }
    }

    #[test]
    fn rebuild_remakes_a_file_smaller_or_larger_than_its_listed_size() {
        for wrong_size in [100, 9000] {
            let library = built_library();
            resize(&library.path().join(EPISODE), wrong_size);
            let stand_in = StandIn::new();

            build_with(stand_in.path(), library.path(), &entries(), &[], |_| {}).unwrap();

            assert_eq!(
                stand_in.muxes(),
                [mux("master-180.mkv", "1.mkv")],
                "{wrong_size}"
            );
            assert_eq!(
                fs::metadata(library.path().join(EPISODE)).unwrap().len(),
                8192,
                "{wrong_size}"
            );
        }
    }

    #[test]
    fn rebuild_encodes_masters_only_for_the_lengths_of_the_files_it_makes() {
        let library = built_library();
        fs::remove_file(library.path().join(EPISODE)).unwrap();
        let stand_in = StandIn::new();

        build_with(stand_in.path(), library.path(), &entries(), &[], |_| {}).unwrap();

        assert_eq!(stand_in.outputs(), ["master-180.mkv", "1.mkv"]);
    }

    #[test]
    fn rebuild_with_every_file_in_place_runs_no_ffmpeg_and_reports_nothing() {
        let library = built_library();
        let stand_in = StandIn::new();
        let mut reported = 0;

        build_with(stand_in.path(), library.path(), &entries(), &[], |_| {
            reported += 1
        })
        .unwrap();

        assert_eq!(stand_in.log(), "");
        assert_eq!(reported, 0);
    }

    #[test]
    fn rebuild_stops_on_a_stranger_file_before_any_write_or_ffmpeg_run() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let stranger = library.path().join("Holiday/clip.mp4");
        fs::create_dir(stranger.parent().unwrap()).unwrap();
        fs::write(&stranger, "mine").unwrap();
        let mut reported = 0;

        let error = build_with(stand_in.path(), library.path(), &entries(), &[], |_| {
            reported += 1;
        })
        .unwrap_err();

        assert!(
            matches!(&error, DemoLibraryError::Foreign { folder, file }
                if folder == library.path() && file == Path::new("Holiday/clip.mp4")),
            "{error:?}"
        );
        let message = error.to_string();
        assert!(
            message.contains(&library.path().display().to_string()),
            "{message}"
        );
        assert!(message.contains("did not make"), "{message}");
        assert_eq!(stand_in.log(), "");
        assert_eq!(reported, 0);
        assert!(!library.path().join(STATE_FOLDER).exists());
        assert!(!library.path().join(FILM).exists());
        assert_eq!(fs::read(&stranger).unwrap(), b"mine");
    }

    #[test]
    fn rebuild_leaves_a_file_at_a_listed_path_that_it_did_not_make() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let stranger = library.path().join(FILM);
        fs::create_dir_all(stranger.parent().unwrap()).unwrap();
        fs::write(&stranger, "mine").unwrap();

        let error =
            build_with(stand_in.path(), library.path(), &entries(), &[], |_| {}).unwrap_err();

        assert!(
            matches!(&error, DemoLibraryError::Foreign { file, .. } if file == Path::new(FILM)),
            "{error:?}"
        );
        assert_eq!(fs::read(&stranger).unwrap(), b"mine");
        assert_eq!(stand_in.log(), "");
    }

    #[test]
    fn rebuild_removes_a_leftover_partial_file_before_it_encodes() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let leftover = partial(library.path()).join("0.mkv");
        fs::create_dir_all(leftover.parent().unwrap()).unwrap();
        fs::write(&leftover, "half-written").unwrap();

        build_with(stand_in.path(), library.path(), &entries(), &[], |_| {}).unwrap();

        let first_files = &stand_in.lines_starting("files ")[0];
        assert!(!first_files.contains("0.mkv"), "{first_files}");
    }

    #[test]
    fn rebuild_removes_the_partial_folder_after_the_last_file_and_keeps_the_record() {
        let library = built_library();

        assert!(!partial(library.path()).exists());
        assert_eq!(demo_media::made(library.path()).unwrap().len(), 3);
    }

    #[test]
    fn rebuild_removes_a_leftover_partial_folder_when_every_file_is_in_place() {
        let library = built_library();
        fs::create_dir_all(partial(library.path())).unwrap();
        fs::write(
            partial(library.path()).join("master-180.mkv"),
            "half-written",
        )
        .unwrap();

        build_with(
            StandIn::new().path(),
            library.path(),
            &entries(),
            &[],
            |_| {},
        )
        .unwrap();

        assert!(!partial(library.path()).exists());
    }

    #[test]
    fn rebuild_keeps_a_made_file_that_the_list_no_longer_names() {
        let library = built_library();
        fs::remove_file(library.path().join(EPISODE)).unwrap();
        let shorter = [entry(4096, FILM), entry(8192, EPISODE)];
        let stand_in = StandIn::new();

        build_with(stand_in.path(), library.path(), &shorter, &[], |_| {}).unwrap();

        assert_eq!(stand_in.muxes(), [mux("master-180.mkv", "1.mkv")]);
        assert_eq!(
            fs::metadata(library.path().join(YEAR_FILM)).unwrap().len(),
            5000
        );
    }

    #[test]
    fn demo_series_episodes_are_made_at_their_paths_unpadded() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let mut reported = Vec::new();

        build_with(
            stand_in.path(),
            library.path(),
            &[],
            &demo_media::DEMO_SERIES.map(Unlisted::Episode),
            |path| reported.push(path.to_owned()),
        )
        .unwrap();

        let paths = demo_media::DEMO_SERIES.map(|episode| episode.path);
        let expected: Vec<PathBuf> = paths.map(|path| library.path().join(path)).into();
        assert_eq!(reported, expected);
        for file in &expected {
            assert_eq!(fs::read(file).unwrap(), STAND_IN_OUTPUT, "{file:?}");
        }
        assert_eq!(
            stand_in.outputs(),
            [
                "master-1372.mkv",
                "series-0.mkv",
                "series-1.mkv",
                "series-2.mkv"
            ]
        );
        assert_eq!(
            stand_in.muxes(),
            [
                mux("master-1372.mkv", "series-0.mkv"),
                mux("master-1372.mkv", "series-1.mkv"),
                mux("master-1372.mkv", "series-2.mkv"),
            ]
        );
        let chapter_maps = stand_in
            .lines_starting("arguments ")
            .iter()
            .filter(|line| line.contains(" -map_chapters 2 "))
            .count();
        assert_eq!(chapter_maps, 3);
        assert_eq!(
            demo_media::made(library.path()).unwrap(),
            paths.map(PathBuf::from).into_iter().collect::<HashSet<_>>()
        );
        assert!(!partial(library.path()).exists());
    }

    fn series_paths(library: &Path) -> [PathBuf; 3] {
        demo_media::DEMO_SERIES.map(|episode| library.join(episode.path))
    }

    /// A library that a first build made from [`entries`] and the demo series, with its own
    /// stand-in.
    fn built_library_with_series() -> TempDir {
        let library = TempDir::new().unwrap();
        build_with(
            StandIn::new().path(),
            library.path(),
            &entries(),
            &demo_media::DEMO_SERIES.map(Unlisted::Episode),
            |_| {},
        )
        .unwrap();
        library
    }

    #[test]
    fn demo_series_follows_the_listed_files() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let listed = library::entries().unwrap();
        let mut reported = Vec::new();

        build_with(
            stand_in.path(),
            library.path(),
            &listed,
            &demo_media::DEMO_SERIES.map(Unlisted::Episode),
            |path| reported.push(path.to_owned()),
        )
        .unwrap();

        let listed_paths: Vec<PathBuf> = listed
            .iter()
            .map(|entry| library.path().join(&entry.path))
            .collect();
        let series_paths = series_paths(library.path());
        assert_eq!(reported, [listed_paths, series_paths.to_vec()].concat());
        for entry in &listed {
            let size = fs::metadata(library.path().join(&entry.path))
                .unwrap()
                .len();
            assert_eq!(size, entry.size, "{:?}", entry.path);
        }
        for episode in &series_paths {
            assert_eq!(fs::read(episode).unwrap(), STAND_IN_OUTPUT, "{episode:?}");
        }
        let muxes = stand_in.muxes();
        let (listed_muxes, series_muxes) = muxes.split_at(listed.len());
        let listed_outputs: Vec<String> = (0..listed.len())
            .map(|index| format!("{index}.mkv"))
            .collect();
        assert_eq!(
            listed_muxes
                .iter()
                .map(|(_, output)| output.clone())
                .collect::<Vec<_>>(),
            listed_outputs
        );
        assert_eq!(
            series_muxes,
            [
                mux("master-1372.mkv", "series-0.mkv"),
                mux("master-1372.mkv", "series-1.mkv"),
                mux("master-1372.mkv", "series-2.mkv"),
            ]
        );
        assert_eq!(
            stand_in.outputs()[..3],
            ["master-180.mkv", "master-300.mkv", "master-1372.mkv"]
        );
        assert_eq!(
            demo_media::made(library.path()).unwrap().len(),
            listed.len() + series_paths.len()
        );
    }

    #[test]
    fn demo_series_gets_its_chapters_and_cues() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();

        build_with(
            stand_in.path(),
            library.path(),
            &[],
            &demo_media::DEMO_SERIES.map(Unlisted::Episode),
            |_| {},
        )
        .unwrap();

        assert_eq!(
            stand_in.chapters(),
            [
                "0-90 Opening",
                "90-674 Part A",
                "674-1265 Part B",
                "1265-1355 Ending",
                "1355-1372 Preview",
                "0-90 Opening",
                "90-640 Part A",
                "640-1265 Part B",
                "1265-1355 Ending",
                "1355-1372 Preview",
                "0-90 Opening",
                "90-717 Part A",
                "717-1265 Part B",
                "1265-1355 Ending",
                "1355-1372 Preview",
            ]
        );
        assert_eq!(
            stand_in.lines_starting("Dialogue: "),
            [
                "Dialogue: 0,0:00:00.00,0:01:30.00,Default,,0,0,0,,Gantz - S01E01 · Opening",
                "Dialogue: 0,0:01:30.00,0:11:14.00,Default,,0,0,0,,Gantz - S01E01 · Part A",
                "Dialogue: 0,0:11:14.00,0:21:05.00,Default,,0,0,0,,Gantz - S01E01 · Part B",
                "Dialogue: 0,0:21:05.00,0:22:35.00,Default,,0,0,0,,Gantz - S01E01 · Ending",
                "Dialogue: 0,0:22:35.00,0:22:52.00,Default,,0,0,0,,Gantz - S01E01 · Preview",
                "Dialogue: 0,0:00:00.00,0:01:30.00,Default,,0,0,0,,Gantz - S01E02 · Opening",
                "Dialogue: 0,0:01:30.00,0:10:40.00,Default,,0,0,0,,Gantz - S01E02 · Part A",
                "Dialogue: 0,0:10:40.00,0:21:05.00,Default,,0,0,0,,Gantz - S01E02 · Part B",
                "Dialogue: 0,0:21:05.00,0:22:35.00,Default,,0,0,0,,Gantz - S01E02 · Ending",
                "Dialogue: 0,0:22:35.00,0:22:52.00,Default,,0,0,0,,Gantz - S01E02 · Preview",
                "Dialogue: 0,0:00:00.00,0:01:30.00,Default,,0,0,0,,Gantz - S01E03 · Opening",
                "Dialogue: 0,0:01:30.00,0:11:57.00,Default,,0,0,0,,Gantz - S01E03 · Part A",
                "Dialogue: 0,0:11:57.00,0:21:05.00,Default,,0,0,0,,Gantz - S01E03 · Part B",
                "Dialogue: 0,0:21:05.00,0:22:35.00,Default,,0,0,0,,Gantz - S01E03 · Ending",
                "Dialogue: 0,0:22:35.00,0:22:52.00,Default,,0,0,0,,Gantz - S01E03 · Preview",
            ]
        );
    }

    #[test]
    fn demo_series_rebuild_keeps_a_resized_episode_and_makes_a_deleted_one() {
        for resized_to in [100, 9000] {
            let library = built_library_with_series();
            let [resized, deleted, untouched] = series_paths(library.path());
            resize(&resized, resized_to);
            fs::remove_file(&deleted).unwrap();
            let stand_in = StandIn::new();
            let mut reported = Vec::new();

            build_with(
                stand_in.path(),
                library.path(),
                &entries(),
                &demo_media::DEMO_SERIES.map(Unlisted::Episode),
                |path| reported.push(path.to_owned()),
            )
            .unwrap();

            assert_eq!(reported, std::slice::from_ref(&deleted), "{resized_to}");
            assert_eq!(
                stand_in.outputs(),
                ["master-1372.mkv", "series-1.mkv"],
                "{resized_to}"
            );
            assert_eq!(fs::metadata(&resized).unwrap().len(), resized_to);
            assert_eq!(fs::read(&deleted).unwrap(), STAND_IN_OUTPUT);
            assert_eq!(fs::read(&untouched).unwrap(), STAND_IN_OUTPUT);
        }
    }

    #[test]
    fn demo_series_names_the_episode_it_cannot_mux_and_leaves_no_file_there() {
        let stand_in =
            StandIn::running("printf stand-in > \"$last\"\n[ \"$last\" != series-1.mkv ]");
        let library = TempDir::new().unwrap();
        let [first, failing, third] = series_paths(library.path());
        let mut reported = Vec::new();

        let error = build_with(
            stand_in.path(),
            library.path(),
            &[],
            &demo_media::DEMO_SERIES.map(Unlisted::Episode),
            |path| reported.push(path.to_owned()),
        )
        .unwrap_err();

        assert!(
            matches!(&error, DemoLibraryError::Encode { path, .. } if *path == failing),
            "{error:?}"
        );
        assert!(!failing.exists());
        assert_eq!(reported, std::slice::from_ref(&first));
        assert_eq!(fs::read(&first).unwrap(), STAND_IN_OUTPUT);
        assert!(!third.exists());
    }

    #[test]
    fn demo_series_rebuild_with_every_episode_in_place_runs_no_ffmpeg() {
        let library = built_library_with_series();
        let stand_in = StandIn::new();
        let mut reported = 0;

        build_with(
            stand_in.path(),
            library.path(),
            &entries(),
            &demo_media::DEMO_SERIES.map(Unlisted::Episode),
            |_| reported += 1,
        )
        .unwrap();

        assert_eq!(stand_in.log(), "");
        assert_eq!(reported, 0);
    }

    #[test]
    fn demo_series_stops_on_a_gantz_file_it_did_not_make() {
        for stranger in [
            demo_media::DEMO_SERIES[0].path,
            "Anime/Gantz/Gantz - S01E04.mkv",
        ] {
            let stand_in = StandIn::new();
            let library = TempDir::new().unwrap();
            let stranger_file = library.path().join(stranger);
            fs::create_dir_all(stranger_file.parent().unwrap()).unwrap();
            fs::write(&stranger_file, "mine").unwrap();
            let mut reported = 0;

            let error = build_with(
                stand_in.path(),
                library.path(),
                &entries(),
                &demo_media::DEMO_SERIES.map(Unlisted::Episode),
                |_| reported += 1,
            )
            .unwrap_err();

            assert!(
                matches!(&error, DemoLibraryError::Foreign { folder, file }
                    if folder == library.path() && file == Path::new(stranger)),
                "{stranger}: {error:?}"
            );
            assert_eq!(stand_in.log(), "", "{stranger}");
            assert_eq!(reported, 0, "{stranger}");
            assert!(!library.path().join(STATE_FOLDER).exists(), "{stranger}");
            assert_eq!(fs::read(&stranger_file).unwrap(), b"mine", "{stranger}");
            assert_eq!(
                fs::read_dir(stranger_file.parent().unwrap())
                    .unwrap()
                    .count(),
                1
            );
            assert!(!library.path().join(FILM).exists(), "{stranger}");
        }
    }

    const DEMO_FILM: [Unlisted; 1] = [Unlisted::Film(demo_media::DEMO_FILM)];

    #[test]
    fn the_demo_film_is_made_at_its_path_unpadded() {
        let stand_in = StandIn::new();
        let library = TempDir::new().unwrap();
        let mut reported = Vec::new();

        build_with(stand_in.path(), library.path(), &[], &DEMO_FILM, |path| {
            reported.push(path.to_owned())
        })
        .unwrap();

        let film = library.path().join("Films/Arrival (2016).mkv");
        assert_eq!(reported, std::slice::from_ref(&film));
        assert_eq!(fs::read(&film).unwrap(), STAND_IN_OUTPUT);
        assert_eq!(stand_in.outputs(), ["master-300.mkv", "film-0.mkv"]);
        assert_eq!(stand_in.muxes(), [mux("master-300.mkv", "film-0.mkv")]);
        let mux_line = &stand_in.lines_starting("arguments ")[1];
        for words in [
            " -metadata:s:a:0 language=eng ",
            " -metadata:s:s:0 language=eng -metadata:s:s:0 title=Full Subtitles ",
            " -disposition:s:0 0 ",
        ] {
            assert!(mux_line.contains(words), "{words}: {mux_line}");
        }
        assert!(!mux_line.contains("-map_chapters"), "{mux_line}");
        let cues = stand_in.lines_starting("Dialogue: ");
        assert_eq!(cues.len(), 100);
        assert_eq!(
            cues[34],
            "Dialogue: 0,0:01:42.00,0:01:45.00,Default,,0,0,0,,Arrival (2016) · 1:42"
        );
        assert_eq!(
            demo_media::made(library.path()).unwrap(),
            HashSet::from([PathBuf::from(demo_media::DEMO_FILM)])
        );
        assert!(!partial(library.path()).exists());
    }

    #[test]
    fn a_rebuild_keeps_the_demo_film_resized_and_runs_no_ffmpeg() {
        for resized_to in [100, 9000] {
            let library = TempDir::new().unwrap();
            build_with(
                StandIn::new().path(),
                library.path(),
                &entries(),
                &DEMO_FILM,
                |_| {},
            )
            .unwrap();
            let film = library.path().join(demo_media::DEMO_FILM);
            resize(&film, resized_to);
            let stand_in = StandIn::new();
            let mut reported = 0;

            build_with(
                stand_in.path(),
                library.path(),
                &entries(),
                &DEMO_FILM,
                |_| reported += 1,
            )
            .unwrap();

            assert_eq!(stand_in.log(), "", "{resized_to}");
            assert_eq!(reported, 0, "{resized_to}");
            assert_eq!(fs::metadata(&film).unwrap().len(), resized_to);
        }
    }

    #[test]
    fn the_demo_film_is_not_in_the_test_library_list() {
        let listed = library::entries().unwrap();

        assert!(!listed.is_empty());
        assert!(
            listed
                .iter()
                .all(|entry| entry.path != Path::new(demo_media::DEMO_FILM))
        );
    }
}
