//! Segments: what a file's chapter titles say its recap, intro and credits are
//! (`specs/019-skip-hints.md`).

use std::sync::LazyLock;

use fancy_regex::{Regex, RegexBuilder};

use crate::progress;
use crate::tracks::TrackProps;

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the seek pill names these chapters from the next change on"
    )
)]
pub(crate) mod chapters;

/// A part of a file as mpv reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
    /// The chapter's title; empty when the file gives none.
    pub title: String,
    /// Seconds from the start of the file.
    pub start: f64,
}

/// Reads the chapters of mpv's `chapter-list`, in the file's order. A chapter without a title is
/// read with an empty one, and a chapter whose time is missing, not finite or below 0 is left out
/// (`specs/019-skip-hints.md`, FR-7).
#[expect(
    clippy::too_long_first_doc_paragraph,
    reason = "debt: cut the first paragraph to one sentence under 200 characters"
)]
#[must_use]
pub fn read_chapter_list(props: &impl TrackProps) -> Vec<Chapter> {
    let count = props.int("chapter-list/count").unwrap_or(0);
    (0..count)
        .filter_map(|index| {
            let prefix = format!("chapter-list/{index}");
            let start = props
                .float(&format!("{prefix}/time"))
                .filter(|start| start.is_finite() && *start >= 0.0)?;
            let title = props.text(&format!("{prefix}/title")).unwrap_or_default();
            Some(Chapter { title, start })
        })
        .collect()
}

/// What a chapter's title says it is (`specs/019-skip-hints.md`, FR-1). A title of none of these
/// kinds has no kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Intro,
    Credits,
    Recap,
    Preview,
}

// The default patterns of the chapter analyzer of Jellyfin's Intro Skipper plugin 12.0.8, copied
// unchanged from `specs/019-skip-hints.md`, 'The patterns of FR-1'.
const INTRO: &str = r"(^[\s0-9.\u266A-]*|/\s*)((Intro|Introduction)(\s+Start)?:?$|(OP[0-9]*|Opening|Abertura|\u30AA\u30FC\u30D7\u30CB\u30F3\u30B0|(Main\s+)?Titles?)(\s+(Theme|Song|Music|Credits|Titles?|Sequences?|Start))?(?![\s:]+End)\s*($|[-\u2013\u2014/:(]))";
const CREDITS: &str = r"(^[0-9.\s\u266A]*|[+,;:]\s*)((The\s+)?Credits?|(Mixed\s+)?(ED[0-9]*(v[0-9]+)?|Ending)|Outro|Closing|Cast\s+List|Abspann|Encerramento|\u30A8\u30F3\u30C7\u30A3\u30F3\u30B0)(\s+(Theme|Song|Music|Start))?(?![\s:]+End)\s*($|:|[-\u2013\u2014]\s)|(^|[^a-z])(End|Ending|Closing|Early|Final)\s+(Credits?|Titles?)(?![a-z])(?![\s:]+End)";
const RECAP: &str = r"(^|[-\u2013\u2014|:.()\[\]])\s*(Recap(?![a-z])(?![\s:]+End)|(Last(\s+(time|week|episode|season))?|Catch[ -]?up),?\s+on(?![a-z])|(Summary|Previously|Previous\s+episode|Earlier|Last\s+(time|week|episode|season)|Catch[ -]?up|(The\s+)?(Story|Road)\s+so\s+far)(?![\s:]+End)\s*($|[-\u2013\u2014|:.()\[\]\u2026]))|(^|\s)Previously,?\s+(on|in)(?![a-z])";
const PREVIEW: &str = r"(^|\s)(Preview|PV|Sneak\s?Peek|Coming\s?(Up|Soon)|Next\s+(time|on|episode)|Extra|Teaser|Trailer)(?![\s:]+End)(\s|:|$)";

/// The patterns in the order that `kind_of` tries them.
static PATTERNS: LazyLock<Vec<(Kind, Regex)>> = LazyLock::new(|| {
    [
        (Kind::Intro, INTRO),
        (Kind::Credits, CREDITS),
        (Kind::Recap, RECAP),
        (Kind::Preview, PREVIEW),
    ]
    .into_iter()
    .filter_map(|(kind, pattern)| {
        // A pattern that fails to compile matches no title; the tests prove all four compile.
        let regex = RegexBuilder::new(pattern)
            .case_insensitive(true)
            .build()
            .ok()?;
        Some((kind, regex))
    })
    .collect()
});

/// The kind of a chapter title, ignoring case: the first of intro, credits, recap and preview
/// whose pattern matches anywhere in it (`specs/019-skip-hints.md`, FR-1).
fn kind_of(title: &str) -> Option<Kind> {
    PATTERNS
        .iter()
        .find(|(_, regex)| regex.is_match(title).unwrap_or(false))
        .map(|&(kind, _)| kind)
}

/// What a hint skips (`specs/019-skip-hints.md`, Terms, 'Segment').
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentKind {
    Recap,
    Intro,
    Credits,
    End,
}

/// A part of a file that gets a hint, in seconds from the start of the file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub kind: SegmentKind,
    pub start: f64,
    pub end: f64,
}

impl Segment {
    /// Whether the hint of this segment shows at a position in seconds: from its start until
    /// `HINT_LEAD_OUT_SECONDS` before its end (`specs/019-skip-hints.md`, FR-11).
    #[must_use]
    pub fn shows_hint_at(&self, position: f64) -> bool {
        self.start <= position && position < self.end - HINT_LEAD_OUT_SECONDS
    }

    /// The share of the count still to play at a position in seconds: 1 at the segment's start,
    /// 0 `HINT_LEAD_OUT_SECONDS` before its end (`specs/022-skip-countdown.md`, Terms).
    #[must_use]
    pub fn time_left_at(&self, position: f64) -> f64 {
        let count_end = self.end - HINT_LEAD_OUT_SECONDS;
        let count_length = count_end - self.start;
        if count_length <= 0.0 {
            return 0.0;
        }
        ((count_end - position) / count_length).clamp(0.0, 1.0)
    }
}

/// What `find` needs to know of a file besides its chapters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct File {
    /// Seconds; above 0.
    pub duration: f64,
    /// Whether the file is in a film series, where its film has no next episode.
    pub movies: bool,
    /// Whether the episode has a next episode in series order.
    pub has_next: bool,
}

/// Where a file's end comes from (`specs/019-skip-hints.md`, FR-5, FR-6 and FR-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndSource {
    Chapters,
    WatchedPoint,
    InnerCredits,
    None,
}

impl EndSource {
    /// The value of `end_source` in the session report.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chapters => "chapters",
            Self::WatchedPoint => "watched-point",
            Self::InnerCredits => "inner-credits",
            Self::None => "none",
        }
    }
}

/// The segments of a file, how many chapters it was found from and where its end comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Segments {
    pub list: Vec<Segment>,
    pub chapters: usize,
    pub end_source: EndSource,
}

impl Segments {
    /// The index in `list` of the segment whose hint shows at a position in seconds.
    #[must_use]
    pub fn hint_at(&self, position: f64) -> Option<usize> {
        self.list
            .iter()
            .position(|segment| segment.shows_hint_at(position))
    }

    /// What the session report says of the segments, in whole seconds.
    #[must_use]
    pub fn summary(&self) -> Summary {
        let spans_of = |kind: SegmentKind| {
            self.list
                .iter()
                .filter(move |segment| segment.kind == kind)
                .map(|&segment| Span::from(segment))
        };
        Summary {
            chapters: self.chapters,
            recap: spans_of(SegmentKind::Recap).next(),
            intro: spans_of(SegmentKind::Intro).next(),
            credits: spans_of(SegmentKind::Credits).collect(),
            end: spans_of(SegmentKind::End).next().map(|span| span.start),
            end_source: self.end_source,
        }
    }
}

/// A part of a file in whole seconds from its start, each time rounded down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl From<Segment> for Span {
    fn from(segment: Segment) -> Self {
        Self {
            start: clamped_seconds(segment.start),
            end: clamped_seconds(segment.end),
        }
    }
}

/// The values of the `segments` line of the session report (`specs/019-skip-hints.md`, FR-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub chapters: usize,
    pub recap: Option<Span>,
    pub intro: Option<Span>,
    /// The inner credits segments, in order of their start.
    pub credits: Vec<Span>,
    /// Where the end starts.
    pub end: Option<u32>,
    pub end_source: EndSource,
}

/// Chapters shorter than this are left out before kinds and runs are worked out.
const MIN_CHAPTER_SECONDS: f64 = 1.0;
const MIN_SEGMENT_SECONDS: f64 = 20.0;
const MAX_RECAP_OR_INTRO_SECONDS: f64 = 120.0;
const MAX_CREDITS_SECONDS: f64 = 450.0;
const MAX_CREDITS_SECONDS_IN_MOVIES: f64 = 900.0;
/// A hint goes this long before the end of its segment, so it cannot go as it is pressed.
const HINT_LEAD_OUT_SECONDS: f64 = 3.0;

/// One chapter, or adjacent chapters of one kind taken together
/// (`specs/019-skip-hints.md`, FR-2).
#[derive(Debug)]
struct Run {
    kind: Option<Kind>,
    start: f64,
    end: f64,
}

impl Run {
    fn lasts_up_to(&self, longest: f64) -> bool {
        (MIN_SEGMENT_SECONDS..=longest).contains(&(self.end - self.start))
    }

    fn segment(&self, kind: SegmentKind) -> Segment {
        Segment {
            kind,
            start: self.start,
            end: self.end,
        }
    }
}

/// The chapters in order of their start, each with its end: the start of the next chapter, or
/// the end of the file.
///
/// A chapter under `MIN_CHAPTER_SECONDS` is left out.
fn lasting_chapters(chapters: &[Chapter], duration: f64) -> Vec<(&Chapter, f64)> {
    let mut sorted: Vec<&Chapter> = chapters.iter().collect();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let ends = sorted
        .iter()
        .skip(1)
        .map(|chapter| chapter.start)
        .chain(std::iter::once(duration));
    sorted
        .iter()
        .zip(ends)
        .filter(|&(chapter, end)| end - chapter.start >= MIN_CHAPTER_SECONDS)
        .map(|(&chapter, end)| (chapter, end))
        .collect()
}

/// The runs of a file, in order of their start. A chapter of no kind is a run of its own.
fn runs(chapters: &[Chapter], duration: f64) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (chapter, end) in lasting_chapters(chapters, duration) {
        let kind = kind_of(&chapter.title);
        match runs.last_mut() {
            Some(run) if kind.is_some() && run.kind == kind => run.end = end,
            _ => runs.push(Run {
                kind,
                start: chapter.start,
                end,
            }),
        }
    }
    runs
}

fn longest_credits_seconds(movies: bool) -> f64 {
    if movies {
        MAX_CREDITS_SECONDS_IN_MOVIES
    } else {
        MAX_CREDITS_SECONDS
    }
}

/// The credits runs that last from `MIN_SEGMENT_SECONDS` up to the longest credits and that a run
/// other than a preview follows (`specs/019-skip-hints.md`, FR-4).
fn inner_credits(runs: &[Run], movies: bool) -> impl Iterator<Item = Segment> + '_ {
    let longest = longest_credits_seconds(movies);
    runs.iter()
        .zip(runs.iter().skip(1))
        .filter(move |(run, next)| {
            run.kind == Some(Kind::Credits)
                && next.kind != Some(Kind::Preview)
                && run.lasts_up_to(longest)
        })
        .map(|(run, _)| run.segment(SegmentKind::Credits))
}

/// The end that the file's last runs give: the trailing runs of credits and previews, taken as
/// one run that lasts to the end of the file (`specs/019-skip-hints.md`, FR-5).
fn end_from_chapters(runs: &[Run], file: File) -> Option<Segment> {
    let first = runs
        .iter()
        .rev()
        .take_while(|run| matches!(run.kind, Some(Kind::Credits | Kind::Preview)))
        .last()?;
    let end_run = Run {
        kind: first.kind,
        start: first.start,
        end: file.duration,
    };
    end_run
        .lasts_up_to(longest_credits_seconds(file.movies))
        .then(|| end_run.segment(SegmentKind::End))
}

/// The end that an episode with a next episode gets when its chapters give none: from the
/// watched point, or from the last scene after credits when that starts later
/// (`specs/019-skip-hints.md`, FR-6).
fn end_from_watched_point(runs: &[Run], file: File) -> Option<(Segment, EndSource)> {
    if file.movies || !file.has_next {
        return None;
    }
    let watched_point = f64::from(progress::watched_point(clamped_seconds(file.duration))?);
    let (start, end_source) = match last_scene_after_credits(runs, file.duration) {
        Some(scene) if scene > watched_point => (scene, EndSource::InnerCredits),
        _ => (watched_point, EndSource::WatchedPoint),
    };
    let end = Segment {
        kind: SegmentKind::End,
        start,
        end: file.duration,
    };
    Some((end, end_source))
}

/// The start of the last run of no kind that credits come before, directly or over previews,
/// when it lies within the file.
fn last_scene_after_credits(runs: &[Run], duration: f64) -> Option<f64> {
    let without_previews: Vec<&Run> = runs
        .iter()
        .filter(|run| run.kind != Some(Kind::Preview))
        .collect();
    without_previews
        .windows(2)
        .filter(|pair| pair[0].kind == Some(Kind::Credits) && pair[1].kind.is_none())
        .map(|pair| pair[1].start)
        .rfind(|&start| start < duration)
}

/// Orders the segments by start and ends each at the start of the next when the two overlap, so
/// that at most one hint applies at any position (`specs/019-skip-hints.md`, FR-8).
fn settle_overlaps(list: &mut [Segment]) {
    list.sort_by(|a, b| a.start.total_cmp(&b.start));
    let next_starts: Vec<f64> = list.iter().skip(1).map(|segment| segment.start).collect();
    for (segment, next_start) in list.iter_mut().zip(next_starts) {
        segment.end = segment.end.min(next_start);
    }
}

/// The segments that a file's chapters give (`specs/019-skip-hints.md`, FR-2 to FR-6 and FR-8).
#[must_use]
pub fn find(chapters: &[Chapter], file: File) -> Segments {
    let runs = runs(chapters, file.duration);
    let mut list: Vec<Segment> = [
        (Kind::Recap, SegmentKind::Recap),
        (Kind::Intro, SegmentKind::Intro),
    ]
    .into_iter()
    .filter_map(|(kind, segment_kind)| {
        let run = runs
            .iter()
            .find(|run| run.kind == Some(kind) && run.lasts_up_to(MAX_RECAP_OR_INTRO_SECONDS))?;
        Some(run.segment(segment_kind))
    })
    .collect();
    list.extend(inner_credits(&runs, file.movies));
    let end = end_from_chapters(&runs, file)
        .map(|end| (end, EndSource::Chapters))
        .or_else(|| end_from_watched_point(&runs, file));
    let end_source = match end {
        Some((end, end_source)) => {
            list.push(end);
            end_source
        }
        None => EndSource::None,
    };
    settle_overlaps(&mut list);

    Segments {
        list,
        chapters: chapters.len(),
        end_source,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounds down; NaN and negative seconds give 0, saturates at u32::MAX"
)]
fn clamped_seconds(seconds: f64) -> u32 {
    seconds as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamped_seconds_pins_every_input() {
        assert_eq!(clamped_seconds(90.9), 90);
        assert_eq!(clamped_seconds(f64::NAN), 0);
        assert_eq!(clamped_seconds(-1.0), 0);
        assert_eq!(clamped_seconds(f64::INFINITY), u32::MAX);
    }

    const INTRO_TITLES: &[&str] = &[
        "Opening",
        "OPENING",
        "OP",
        "OP2",
        "♪ OP",
        "Intro",
        "Intro:",
        "01 Intro",
        "Introduction",
        "Opening Theme",
        "Opening Credits",
        "Opening - Koi Kaze",
        "Main Titles",
        "Logos/Main Title",
        "Title Sequence",
        "Abertura",
        "オープニング",
    ];

    const CREDITS_TITLES: &[&str] = &[
        "Credits",
        "The Credits",
        "ED",
        "ED1",
        "ED2v2",
        "ED - Song",
        "Ending",
        "Ending Theme",
        "Outro",
        "Closing",
        "Closing Credits",
        "Cast List",
        "Abspann",
        "Encerramento",
        "エンディング",
        "End Credits",
        "END CREDITS",
        "End Titles",
        "Final Credits",
        "Epilogue/End Credits",
        "Main Episode; Credits",
    ];

    const RECAP_TITLES: &[&str] = &[
        "Recap",
        "(Recap)",
        "Show - Recap",
        "Show – Recap",
        "Chapter 01: Recap",
        "Previously",
        "Previously...",
        "Previously On",
        "Previously on Lost",
        "Previous Episode",
        "Summary",
        "Earlier",
        "Last Time",
        "Last time…",
        "Last season on Lost",
        "Catch Up",
        "The Story So Far",
        "The Road So Far",
    ];

    const PREVIEW_TITLES: &[&str] = &[
        "Preview",
        "PV",
        "Sneak Peek",
        "Coming Up",
        "Coming Soon",
        "Next Time",
        "Next On",
        "Next Episode",
        "Extra",
        "Teaser",
        "Trailer",
    ];

    const NO_KIND_TITLES: &[&str] = &[
        "",
        "Prologue",
        "Avant",
        "Part A",
        "Part B",
        "Main Theme",
        "Chapter 01",
        "Scene 4",
        "Opening Night",
        "Grand Opening",
        "Photo Op",
        "Tokyo OP",
        "Introduction to Tosca",
        "Happy Ending",
        "Alternate Ending",
        "Ed Gein",
        "Meet Ed",
        "Credit Card",
        "ED-209",
        "Post Credits Scene",
        "The Last Supper",
        "Earlier That Day",
        "2023 Recap",
        "Recapture",
        "Previously Unreleased",
        "Intro: End",
        "Credits: End",
        "Recap End",
        "Preview: End",
    ];

    fn kinds_matching(title: &str) -> Vec<Kind> {
        PATTERNS
            .iter()
            .filter(|(_, regex)| regex.is_match(title).unwrap_or(false))
            .map(|&(kind, _)| kind)
            .collect()
    }

    fn titles_not_of(
        titles: &[&'static str],
        expected: Option<Kind>,
    ) -> Vec<(&'static str, Option<Kind>)> {
        titles
            .iter()
            .map(|&title| (title, kind_of(title)))
            .filter(|&(_, kind)| kind != expected)
            .collect()
    }

    #[test]
    fn kind_of_gives_every_intro_title_of_the_spec_the_intro_kind() {
        assert_eq!(titles_not_of(INTRO_TITLES, Some(Kind::Intro)), []);
    }

    #[test]
    fn kind_of_gives_every_credits_title_of_the_spec_the_credits_kind() {
        assert_eq!(titles_not_of(CREDITS_TITLES, Some(Kind::Credits)), []);
    }

    #[test]
    fn kind_of_gives_every_recap_title_of_the_spec_the_recap_kind() {
        assert_eq!(titles_not_of(RECAP_TITLES, Some(Kind::Recap)), []);
    }

    #[test]
    fn kind_of_gives_every_preview_title_of_the_spec_the_preview_kind() {
        assert_eq!(titles_not_of(PREVIEW_TITLES, Some(Kind::Preview)), []);
    }

    #[test]
    fn kind_of_gives_every_title_that_only_looks_like_a_kind_no_kind() {
        assert_eq!(titles_not_of(NO_KIND_TITLES, None), []);
    }

    #[test]
    fn kind_of_gives_the_empty_title_no_kind() {
        assert_eq!(kind_of(""), None);
    }

    #[test]
    fn kind_of_ignores_the_case_of_a_title() {
        let lower = [
            "opening theme",
            "closing credits",
            "previously on lost",
            "sneak peek",
        ];
        let upper = [
            "INTRODUCTION",
            "ENDING THEME",
            "THE STORY SO FAR",
            "COMING SOON",
        ];
        let kinds = [Kind::Intro, Kind::Credits, Kind::Recap, Kind::Preview];

        for titles in [lower, upper] {
            let found: Vec<_> = titles.iter().map(|title| kind_of(title)).collect();
            assert_eq!(found, kinds.map(Some));
        }
    }

    #[test]
    fn kind_of_takes_the_first_matching_kind_in_the_order_of_the_spec() {
        let conflicts = [
            ("Opening / End Credits", Kind::Intro, Kind::Credits),
            ("Credits: Next Time", Kind::Credits, Kind::Preview),
            ("Ending - Previously", Kind::Credits, Kind::Recap),
            ("Recap - Preview", Kind::Recap, Kind::Preview),
        ];

        for (title, first, later) in conflicts {
            assert_eq!(kinds_matching(title), [first, later], "{title}");
            assert_eq!(kind_of(title), Some(first), "{title}");
        }
    }

    #[test]
    fn kind_of_has_a_compiled_pattern_for_every_kind() {
        let kinds: Vec<_> = PATTERNS.iter().map(|&(kind, _)| kind).collect();

        assert_eq!(
            kinds,
            [Kind::Intro, Kind::Credits, Kind::Recap, Kind::Preview]
        );
    }

    /// A 24-minute episode with no next episode, which FR-6 gives no end, so a test of FR-2 to
    /// FR-5 sees the segments of those alone.
    const FILE: File = File {
        duration: 1440.0,
        movies: false,
        has_next: false,
    };

    /// `FILE` with a next episode: its watched point is 1296 s.
    const EPISODE: File = File {
        has_next: true,
        ..FILE
    };

    fn chapter(title: &str, start: f64) -> Chapter {
        Chapter {
            title: title.to_string(),
            start,
        }
    }

    fn segment(kind: SegmentKind, start: f64, end: f64) -> Segment {
        Segment { kind, start, end }
    }

    /// The segments of a file whose only titled chapter is `title`, lasting `seconds`.
    fn found_from_one_chapter(title: &str, seconds: f64) -> Vec<Segment> {
        let chapters = [
            chapter("Prologue", 0.0),
            chapter(title, 100.0),
            chapter("Part A", 100.0 + seconds),
        ];
        find(&chapters, FILE).list
    }

    #[test]
    fn find_gives_the_recap_and_the_intro_from_their_chapters() {
        let chapters = [
            chapter("Previously On", 0.0),
            chapter("Prologue", 40.0),
            chapter("Opening", 60.0),
            chapter("Part A", 150.0),
            chapter("Part B", 1200.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(
            found.list,
            [
                segment(SegmentKind::Recap, 0.0, 40.0),
                segment(SegmentKind::Intro, 60.0, 150.0),
            ]
        );
    }

    #[test]
    fn find_gives_nothing_for_a_file_without_chapters() {
        let found = find(&[], FILE);

        assert_eq!(found.list, []);
        assert_eq!(found.chapters, 0);
    }

    #[test]
    fn find_gives_nothing_for_numbered_and_unnamed_chapters() {
        let chapters = [
            chapter("Chapter 01", 0.0),
            chapter("", 300.0),
            chapter("Scene 4", 600.0),
        ];

        assert_eq!(find(&chapters, FILE).list, []);
    }

    #[test]
    fn find_counts_every_chapter_it_was_given_including_those_left_out() {
        let chapters = [
            chapter("Opening", 0.0),
            chapter("Part A", 60.0),
            chapter("Part B", 60.0),
        ];

        assert_eq!(find(&chapters, FILE).chapters, 3);
    }

    #[test]
    fn find_joins_adjacent_intro_chapters_into_one_intro() {
        let chapters = [
            chapter("Opening Credits", 10.0),
            chapter("Title Sequence", 25.0),
            chapter("Part A", 40.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(found.list, [segment(SegmentKind::Intro, 10.0, 40.0)]);
    }

    #[test]
    fn find_does_not_join_intro_chapters_that_a_chapter_of_no_kind_parts() {
        let chapters = [
            chapter("Opening", 0.0),
            chapter("Part A", 15.0),
            chapter("Opening", 30.0),
            chapter("Part B", 45.0),
        ];

        assert_eq!(find(&chapters, FILE).list, []);
    }

    #[test]
    fn find_does_not_join_chapters_of_different_kinds() {
        let chapters = [
            chapter("Recap", 0.0),
            chapter("Opening", 30.0),
            chapter("Part A", 60.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(
            found.list,
            [
                segment(SegmentKind::Recap, 0.0, 30.0),
                segment(SegmentKind::Intro, 30.0, 60.0),
            ]
        );
    }

    #[test]
    fn find_runs_a_chapter_to_the_start_of_the_next_whatever_the_order_of_the_list() {
        let chapters = [
            chapter("Part A", 150.0),
            chapter("Opening", 60.0),
            chapter("Prologue", 0.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(found.list, [segment(SegmentKind::Intro, 60.0, 150.0)]);
    }

    #[test]
    fn find_runs_the_last_chapter_to_the_end_of_the_file() {
        let file = File {
            duration: 100.0,
            ..FILE
        };
        let chapters = [chapter("Opening", 0.0)];

        let found = find(&chapters, file);

        assert_eq!(found.list, [segment(SegmentKind::Intro, 0.0, 100.0)]);
    }

    #[test]
    fn find_lets_the_later_of_two_chapters_with_equal_starts_run_on() {
        let intro_second = [
            chapter("Prologue", 0.0),
            chapter("Part A", 60.0),
            chapter("Opening", 60.0),
            chapter("Part B", 120.0),
        ];
        let intro_first = [
            chapter("Prologue", 0.0),
            chapter("Opening", 60.0),
            chapter("Part A", 60.0),
            chapter("Part B", 120.0),
        ];

        assert_eq!(
            find(&intro_second, FILE).list,
            [segment(SegmentKind::Intro, 60.0, 120.0)]
        );
        assert_eq!(find(&intro_first, FILE).list, []);
    }

    #[test]
    fn runs_keep_adjacent_chapters_of_no_kind_apart() {
        let chapters = [
            chapter("Part A", 0.0),
            chapter("Part B", 30.0),
            chapter("Opening", 60.0),
            chapter("Opening Theme", 90.0),
        ];

        let found: Vec<_> = runs(&chapters, 120.0)
            .iter()
            .map(|run| (run.kind, run.start, run.end))
            .collect();

        assert_eq!(
            found,
            [
                (None, 0.0, 30.0),
                (None, 30.0, 60.0),
                (Some(Kind::Intro), 60.0, 120.0),
            ]
        );
    }

    #[test]
    fn find_leaves_out_a_chapter_under_one_second_and_joins_its_neighbours() {
        let chapters = [
            chapter("Opening", 0.0),
            chapter("Part A", 15.0),
            chapter("Title Sequence", 15.9),
            chapter("Part B", 30.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(found.list, [segment(SegmentKind::Intro, 0.0, 30.0)]);
    }

    #[test]
    fn find_keeps_a_chapter_of_one_second_between_two_intro_chapters() {
        let chapters = [
            chapter("Opening", 0.0),
            chapter("Part A", 15.0),
            chapter("Title Sequence", 16.0),
            chapter("Part B", 30.0),
        ];

        assert_eq!(find(&chapters, FILE).list, []);
    }

    #[test]
    fn find_leaves_out_a_chapter_mark_at_the_end_of_the_file() {
        let file = File {
            duration: 100.0,
            ..FILE
        };
        let chapters = [chapter("Opening", 0.0), chapter("Opening", 99.5)];

        let found = find(&chapters, file);

        assert_eq!(found.list, [segment(SegmentKind::Intro, 0.0, 99.5)]);
    }

    #[test]
    fn find_gives_an_intro_only_from_20_to_120_seconds() {
        let found = [19.9, 20.0, 120.0, 120.1]
            .map(|seconds| found_from_one_chapter("Opening", seconds).len());

        assert_eq!(found, [0, 1, 1, 0]);
    }

    #[test]
    fn find_gives_a_recap_only_from_20_to_120_seconds() {
        let found = [19.9, 20.0, 120.0, 120.1]
            .map(|seconds| found_from_one_chapter("Recap", seconds).len());

        assert_eq!(found, [0, 1, 1, 0]);
    }

    #[test]
    fn find_takes_the_first_run_that_fits_when_an_earlier_one_is_a_short_title_card() {
        let chapters = [
            chapter("Intro", 0.0),
            chapter("Part A", 10.0),
            chapter("Opening", 300.0),
            chapter("Part B", 390.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(found.list, [segment(SegmentKind::Intro, 300.0, 390.0)]);
    }

    #[test]
    fn find_gives_at_most_one_recap_and_one_intro() {
        let chapters = [
            chapter("Recap", 0.0),
            chapter("Part A", 30.0),
            chapter("Recap", 100.0),
            chapter("Part B", 140.0),
            chapter("Opening", 200.0),
            chapter("Part C", 260.0),
            chapter("Opening", 400.0),
            chapter("Part D", 460.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(
            found.list,
            [
                segment(SegmentKind::Recap, 0.0, 30.0),
                segment(SegmentKind::Intro, 200.0, 260.0),
            ]
        );
    }

    /// The credits segments of a file whose credits start at 100 s, last `seconds` and are
    /// followed by a chapter titled `next`, or by none.
    fn credits_found(next: Option<&str>, seconds: f64, movies: bool) -> Vec<Segment> {
        let mut chapters = vec![chapter("Part A", 0.0), chapter("End Credits", 100.0)];
        let mut duration = 100.0 + seconds;
        if let Some(title) = next {
            chapters.push(chapter(title, duration));
            duration += 100.0;
        }
        let file = File {
            duration,
            movies,
            ..FILE
        };

        find(&chapters, file)
            .list
            .into_iter()
            .filter(|segment| segment.kind == SegmentKind::Credits)
            .collect()
    }

    #[test]
    fn credits_before_a_scene_are_an_inner_credits_segment() {
        let found = credits_found(Some("Post Credits Scene"), 90.0, false);

        assert_eq!(found, [segment(SegmentKind::Credits, 100.0, 190.0)]);
    }

    #[test]
    fn credits_before_an_intro_or_a_recap_are_an_inner_credits_segment() {
        let found = ["Opening", "Recap"].map(|next| credits_found(Some(next), 90.0, false));

        assert_eq!(found, [[segment(SegmentKind::Credits, 100.0, 190.0)]; 2]);
    }

    #[test]
    fn credits_last_from_20_to_450_seconds_before_a_scene() {
        let found = [19.9, 20.0, 450.0, 450.1]
            .map(|seconds| credits_found(Some("Part B"), seconds, false).len());

        assert_eq!(found, [0, 1, 1, 0]);
    }

    #[test]
    fn credits_last_from_20_to_900_seconds_before_a_scene_in_movies() {
        let found = [19.9, 20.0, 450.1, 900.0, 900.1]
            .map(|seconds| credits_found(Some("Part B"), seconds, true).len());

        assert_eq!(found, [0, 1, 1, 1, 0]);
    }

    #[test]
    fn credits_before_a_preview_are_no_inner_credits_segment_of_any_length() {
        let found = [19.9, 20.0, 450.0, 450.1].map(|seconds| {
            (
                credits_found(Some("Preview"), seconds, false).len(),
                credits_found(Some("Preview"), seconds, true).len(),
            )
        });

        assert_eq!(found, [(0, 0); 4]);
    }

    #[test]
    fn credits_at_the_end_of_the_file_are_no_inner_credits_segment_of_any_length() {
        let found = [19.9, 20.0, 450.0, 450.1].map(|seconds| {
            (
                credits_found(None, seconds, false).len(),
                credits_found(None, seconds, true).len(),
            )
        });

        assert_eq!(found, [(0, 0); 4]);
    }

    #[test]
    fn credits_that_a_scene_parts_give_one_segment_each() {
        let chapters = [
            chapter("Part A", 0.0),
            chapter("Closing Credits", 100.0),
            chapter("Scene", 160.0),
            chapter("Credits", 300.0),
            chapter("Part B", 360.0),
            chapter("Preview", 400.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(
            found.list,
            [
                segment(SegmentKind::Credits, 100.0, 160.0),
                segment(SegmentKind::Credits, 300.0, 360.0),
            ]
        );
    }

    #[test]
    fn credits_chapters_join_before_their_length_is_checked() {
        let chapters = [
            chapter("Part A", 0.0),
            chapter("Closing Credits", 100.0),
            chapter("End Titles", 115.0),
            chapter("Part B", 130.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(found.list, [segment(SegmentKind::Credits, 100.0, 130.0)]);
    }

    #[test]
    fn credits_are_found_with_a_recap_and_an_intro() {
        let chapters = [
            chapter("Part A", 0.0),
            chapter("Credits", 100.0),
            chapter("Recap", 160.0),
            chapter("Opening", 200.0),
            chapter("Part B", 260.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(
            found.list,
            [
                segment(SegmentKind::Credits, 100.0, 160.0),
                segment(SegmentKind::Recap, 160.0, 200.0),
                segment(SegmentKind::Intro, 200.0, 260.0),
            ]
        );
    }

    fn segments_found(list: Vec<Segment>, chapters: usize, end_source: EndSource) -> Segments {
        Segments {
            list,
            chapters,
            end_source,
        }
    }

    fn segments_of(list: Vec<Segment>) -> Segments {
        segments_found(list, 0, EndSource::None)
    }

    /// What `find` gives for chapters of `(title, start)`.
    fn found_in(chapters: &[(&str, f64)], file: File) -> Segments {
        let chapters: Vec<_> = chapters
            .iter()
            .map(|&(title, start)| chapter(title, start))
            .collect();

        find(&chapters, file)
    }

    /// The `End` segments of `found`, and its end source.
    fn ends_in(found: Segments) -> (Vec<Segment>, EndSource) {
        let ends = found
            .list
            .into_iter()
            .filter(|segment| segment.kind == SegmentKind::End)
            .collect();
        (ends, found.end_source)
    }

    /// The `End` segments and the end source that `find` gives for chapters of `(title, start)`.
    fn end_of(chapters: &[(&str, f64)], duration: f64, movies: bool) -> (Vec<Segment>, EndSource) {
        let file = File {
            duration,
            movies,
            ..FILE
        };

        ends_in(found_in(chapters, file))
    }

    /// How many `End` segments a file gets whose last chapter is `title`, from 100 s to its end
    /// `seconds` later.
    fn ends_found_after(title: &str, seconds: f64, movies: bool) -> usize {
        let chapters = [("Part A", 0.0), (title, 100.0)];
        end_of(&chapters, 100.0 + seconds, movies).0.len()
    }

    #[test]
    fn end_starts_where_the_credits_at_the_end_of_the_file_start() {
        let chapters = [("Part A", 0.0), ("End Credits", 1300.0)];

        let found = end_of(&chapters, 1440.0, false);

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1300.0, 1440.0)],
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn end_starts_at_the_first_credits_chapter_when_a_preview_lies_between_credits() {
        let chapters = [
            ("Part A", 0.0),
            ("End Credits", 1300.0),
            ("Preview", 1360.0),
            ("Credits", 1400.0),
        ];

        let found = end_of(&chapters, 1440.0, false);

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1300.0, 1440.0)],
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn end_starts_at_credits_that_a_preview_follows() {
        let chapters = [("Part A", 0.0), ("Ending", 1300.0), ("Next Time", 1380.0)];

        let found = end_of(&chapters, 1440.0, false);

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1300.0, 1440.0)],
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn end_starts_at_a_preview_that_credits_follow() {
        let chapters = [
            ("Part A", 0.0),
            ("Preview", 1300.0),
            ("End Credits", 1380.0),
        ];

        let found = end_of(&chapters, 1440.0, false);

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1300.0, 1440.0)],
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn end_is_a_preview_alone_at_the_end_of_the_file() {
        let chapters = [("Part A", 0.0), ("Preview", 1400.0)];

        let found = end_of(&chapters, 1440.0, false);

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1400.0, 1440.0)],
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn end_is_not_found_from_credits_that_a_scene_follows() {
        let chapters = [
            ("Part A", 0.0),
            ("End Credits", 1300.0),
            ("Post Credits Scene", 1400.0),
        ];

        let found = end_of(&chapters, 1440.0, false);

        assert_eq!(found, (vec![], EndSource::None));
    }

    #[test]
    fn end_starts_at_the_last_credits_when_a_scene_lies_between_credits() {
        let chapters = [
            ("Part A", 0.0),
            ("Closing Credits", 1200.0),
            ("Scene", 1260.0),
            ("Credits", 1380.0),
        ];

        let found = end_of(&chapters, 1440.0, false);

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1380.0, 1440.0)],
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn end_leaves_out_credits_that_a_chapter_of_no_kind_parts_from_the_preview() {
        let chapters = [
            ("Part A", 0.0),
            ("Credits", 1200.0),
            ("Part B", 1260.0),
            ("Preview", 1380.0),
        ];

        let found = end_of(&chapters, 1440.0, false);

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1380.0, 1440.0)],
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn end_lasts_from_20_to_450_seconds_after_credits() {
        let found = [19.9, 20.0, 450.0, 450.1]
            .map(|seconds| ends_found_after("End Credits", seconds, false));

        assert_eq!(found, [0, 1, 1, 0]);
    }

    #[test]
    fn end_lasts_from_20_to_900_seconds_after_credits_in_movies() {
        let found = [19.9, 20.0, 450.1, 900.0, 900.1]
            .map(|seconds| ends_found_after("End Credits", seconds, true));

        assert_eq!(found, [0, 1, 1, 1, 0]);
    }

    #[test]
    fn end_lasts_from_20_to_450_seconds_as_a_preview_alone() {
        let found =
            [19.9, 20.0, 450.0, 450.1].map(|seconds| ends_found_after("Preview", seconds, false));

        assert_eq!(found, [0, 1, 1, 0]);
    }

    #[test]
    fn end_gives_the_source_none_when_its_length_is_out_of_bounds() {
        let chapters = [("Part A", 0.0), ("End Credits", 100.0)];

        let found = [19.9, 450.1].map(|seconds| end_of(&chapters, 100.0 + seconds, false));

        assert_eq!(
            found,
            [(vec![], EndSource::None), (vec![], EndSource::None)]
        );
    }

    #[test]
    fn end_joins_adjacent_credits_chapters_before_its_length_is_checked() {
        let chapters = [
            ("Part A", 0.0),
            ("Closing Credits", 1420.0),
            ("End Titles", 1430.0),
        ];

        let found = end_of(&chapters, 1440.0, false);

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1420.0, 1440.0)],
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn end_lasts_to_the_duration_when_a_chapter_mark_lies_just_before_it() {
        let chapters = [
            ("Part A", 0.0),
            ("End Credits", 1300.0),
            ("Credits", 1439.5),
        ];

        let found = end_of(&chapters, 1440.0, false);

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1300.0, 1440.0)],
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn end_is_not_found_in_a_file_without_chapters() {
        assert_eq!(end_of(&[], 1440.0, false), (vec![], EndSource::None));
    }

    #[test]
    fn end_comes_after_the_recap_the_intro_and_the_inner_credits() {
        let chapters = [
            chapter("Recap", 0.0),
            chapter("Prologue", 40.0),
            chapter("Opening", 60.0),
            chapter("Part A", 150.0),
            chapter("Ending", 1200.0),
            chapter("Part C", 1290.0),
            chapter("Preview", 1330.0),
        ];

        let found = find(&chapters, FILE);

        assert_eq!(
            found.list,
            [
                segment(SegmentKind::Recap, 0.0, 40.0),
                segment(SegmentKind::Intro, 60.0, 150.0),
                segment(SegmentKind::Credits, 1200.0, 1290.0),
                segment(SegmentKind::End, 1330.0, 1440.0),
            ]
        );
        assert_eq!(found.end_source, EndSource::Chapters);
    }

    #[test]
    fn segments_hint_at_shows_a_hint_from_the_start_of_its_segment() {
        let segments = segments_of(vec![segment(SegmentKind::Intro, 60.0, 150.0)]);

        let found = [59.99, 60.0, 60.01].map(|position| segments.hint_at(position));

        assert_eq!(found, [None, Some(0), Some(0)]);
    }

    #[test]
    fn segments_hint_at_ends_a_hint_3_seconds_before_the_end_of_its_segment() {
        let segments = segments_of(vec![segment(SegmentKind::Intro, 60.0, 150.0)]);

        let found = [146.99, 147.0, 150.0].map(|position| segments.hint_at(position));

        assert_eq!(found, [Some(0), None, None]);
    }

    #[test]
    fn segments_hint_at_gives_the_index_of_the_segment_that_the_position_is_in() {
        let segments = segments_of(vec![
            segment(SegmentKind::Recap, 0.0, 40.0),
            segment(SegmentKind::Intro, 60.0, 150.0),
            segment(SegmentKind::Credits, 300.0, 360.0),
        ]);

        let found = [10.0, 50.0, 70.0, 200.0, 310.0].map(|position| segments.hint_at(position));

        assert_eq!(found, [Some(0), None, Some(1), None, Some(2)]);
    }

    #[test]
    fn segments_hint_at_gives_no_index_for_a_segment_of_under_3_seconds() {
        let segments = segments_of(vec![segment(SegmentKind::End, 100.0, 102.0)]);

        let found = [100.0, 101.0, 102.0].map(|position| segments.hint_at(position));

        assert_eq!(found, [None; 3]);
    }

    #[test]
    fn segments_hint_at_gives_no_index_when_there_are_no_segments() {
        assert_eq!(segments_of(vec![]).hint_at(10.0), None);
    }

    /// An intro whose count runs from 60 s to 150 s, 3 s before its end.
    const COUNTED_INTRO: Segment = Segment {
        kind: SegmentKind::Intro,
        start: 60.0,
        end: 153.0,
    };

    #[test]
    fn time_left_at_is_1_at_the_start_of_the_segment() {
        assert_eq!(COUNTED_INTRO.time_left_at(60.0), 1.0);
    }

    #[test]
    fn time_left_at_is_a_half_halfway_through_the_count() {
        assert_eq!(COUNTED_INTRO.time_left_at(105.0), 0.5);
    }

    #[test]
    fn time_left_at_is_0_at_the_end_of_the_count() {
        assert_eq!(COUNTED_INTRO.time_left_at(150.0), 0.0);
    }

    #[test]
    fn time_left_at_is_never_above_1_before_the_segment() {
        assert_eq!(COUNTED_INTRO.time_left_at(30.0), 1.0);
    }

    #[test]
    fn time_left_at_is_never_below_0_after_the_count() {
        assert_eq!(COUNTED_INTRO.time_left_at(152.0), 0.0);
    }

    #[test]
    fn time_left_at_is_0_for_a_segment_of_3_seconds_or_less() {
        let found = [
            (103.0, 100.0),
            (103.0, 101.0),
            (102.0, 100.0),
            (102.0, 101.0),
        ]
        .map(|(end, position)| segment(SegmentKind::End, 100.0, end).time_left_at(position));

        assert_eq!(found, [0.0; 4]);
    }

    #[test]
    fn layout_a_cold_open_an_opening_parts_an_ending_and_a_preview() {
        let chapters = [
            ("Avant", 0.0),
            ("Opening", 90.0),
            ("Part A", 180.0),
            ("Part B", 700.0),
            ("Ending", 1300.0),
            ("Preview", 1380.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Intro, 90.0, 180.0),
                    segment(SegmentKind::End, 1300.0, 1440.0),
                ],
                6,
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn layout_a_scene_list_with_a_recap_a_short_title_card_and_end_credits() {
        let chapters = [
            ("Previously On", 0.0),
            ("Scene 1", 55.0),
            ("Title Sequence", 300.0),
            ("Scene 2", 310.0),
            ("Scene 3", 700.0),
            ("End Credits", 1350.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Recap, 0.0, 55.0),
                    segment(SegmentKind::End, 1350.0, 1440.0),
                ],
                6,
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn layout_a_sparse_list_with_only_an_intro_and_credits() {
        let chapters = [("", 0.0), ("Intro", 60.0), ("", 150.0), ("Credits", 1350.0)];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Intro, 60.0, 150.0),
                    segment(SegmentKind::End, 1350.0, 1440.0),
                ],
                4,
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn layout_adjacent_intro_chapters() {
        let chapters = [
            ("Cold Open", 0.0),
            ("Opening Credits", 60.0),
            ("Title Sequence", 100.0),
            ("Part A", 150.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Intro, 60.0, 150.0),
                    segment(SegmentKind::End, 1296.0, 1440.0),
                ],
                4,
                EndSource::WatchedPoint
            )
        );
    }

    #[test]
    fn layout_credits_a_preview_and_credits_again() {
        let chapters = [
            ("Part A", 0.0),
            ("End Credits", 1300.0),
            ("Preview", 1360.0),
            ("Credits", 1400.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![segment(SegmentKind::End, 1300.0, 1440.0)],
                4,
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn layout_credits_a_scene_then_credits() {
        let chapters = [
            ("Part A", 0.0),
            ("Closing Credits", 1200.0),
            ("Scene", 1260.0),
            ("Credits", 1380.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Credits, 1200.0, 1260.0),
                    segment(SegmentKind::End, 1380.0, 1440.0),
                ],
                4,
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn layout_a_preview_alone_at_the_end() {
        let chapters = [("Part A", 0.0), ("Preview", 1400.0)];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![segment(SegmentKind::End, 1400.0, 1440.0)],
                2,
                EndSource::Chapters
            )
        );
    }

    #[test]
    fn layout_chapters_that_start_at_the_same_time() {
        let chapters = [
            ("Prologue", 0.0),
            ("Part A", 60.0),
            ("Opening", 60.0),
            ("Part B", 150.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Intro, 60.0, 150.0),
                    segment(SegmentKind::End, 1296.0, 1440.0),
                ],
                4,
                EndSource::WatchedPoint
            )
        );
    }

    #[test]
    fn layout_numbered_and_unnamed_chapters() {
        let chapters = [("Chapter 01", 0.0), ("", 300.0), ("Scene 4", 600.0)];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![segment(SegmentKind::End, 1296.0, 1440.0)],
                3,
                EndSource::WatchedPoint
            )
        );
    }

    #[test]
    fn layout_no_chapters() {
        let found = found_in(&[], EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![segment(SegmentKind::End, 1296.0, 1440.0)],
                0,
                EndSource::WatchedPoint
            )
        );
    }

    #[test]
    fn fallback_starts_the_end_at_the_watched_point_of_the_duration() {
        let found = [1440.0, 3600.0].map(|duration| {
            let file = File {
                duration,
                ..EPISODE
            };
            ends_in(found_in(&[], file))
        });

        assert_eq!(
            found,
            [
                (
                    vec![segment(SegmentKind::End, 1296.0, 1440.0)],
                    EndSource::WatchedPoint
                ),
                (
                    vec![segment(SegmentKind::End, 3300.0, 3600.0)],
                    EndSource::WatchedPoint
                ),
            ]
        );
    }

    #[test]
    fn fallback_gives_an_end_run_under_20_seconds_the_watched_point() {
        let found = [1421.0, 1420.0].map(|start| {
            ends_in(found_in(
                &[("Part A", 0.0), ("End Credits", start)],
                EPISODE,
            ))
        });

        assert_eq!(
            found,
            [
                (
                    vec![segment(SegmentKind::End, 1296.0, 1440.0)],
                    EndSource::WatchedPoint
                ),
                (
                    vec![segment(SegmentKind::End, 1420.0, 1440.0)],
                    EndSource::Chapters
                ),
            ]
        );
    }

    #[test]
    fn fallback_gives_an_end_run_over_450_seconds_the_watched_point() {
        let chapters = [("Part A", 0.0), ("End Credits", 989.0)];

        let found = ends_in(found_in(&chapters, EPISODE));

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1296.0, 1440.0)],
                EndSource::WatchedPoint
            )
        );
    }

    #[test]
    fn fallback_gives_a_film_no_end() {
        let film = File {
            movies: true,
            ..EPISODE
        };
        let credits_over_900_seconds = [("Part A", 0.0), ("End Credits", 500.0)];

        let found = [
            ends_in(found_in(&[], film)),
            ends_in(found_in(&credits_over_900_seconds, film)),
        ];

        assert_eq!(
            found,
            [(vec![], EndSource::None), (vec![], EndSource::None)]
        );
    }

    #[test]
    fn fallback_gives_the_last_episode_of_a_series_no_end() {
        let last = File {
            has_next: false,
            ..EPISODE
        };

        assert_eq!(ends_in(found_in(&[], last)), (vec![], EndSource::None));
    }

    #[test]
    fn fallback_gives_a_file_without_a_duration_no_end() {
        let file = File {
            duration: 0.0,
            ..EPISODE
        };

        assert_eq!(ends_in(found_in(&[], file)), (vec![], EndSource::None));
    }

    #[test]
    fn fallback_starts_the_end_at_a_scene_after_credits_when_it_starts_later() {
        let chapters = [
            ("Part A", 0.0),
            ("End Credits", 1300.0),
            ("Post Credits Scene", 1400.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Credits, 1300.0, 1400.0),
                    segment(SegmentKind::End, 1400.0, 1440.0),
                ],
                3,
                EndSource::InnerCredits
            )
        );
    }

    #[test]
    fn fallback_starts_the_end_at_a_scene_after_credits_of_any_length() {
        let found = [10.0, 500.0].map(|credits_seconds| {
            let chapters = [
                ("Part A", 0.0),
                ("End Credits", 1400.0 - credits_seconds),
                ("Post Credits Scene", 1400.0),
            ];
            found_in(&chapters, EPISODE)
        });

        let after_credits = || {
            segments_found(
                vec![segment(SegmentKind::End, 1400.0, 1440.0)],
                3,
                EndSource::InnerCredits,
            )
        };
        assert_eq!(found, [after_credits(), after_credits()]);
    }

    #[test]
    fn fallback_starts_the_end_at_a_scene_that_a_preview_parts_from_the_credits() {
        let chapters = [
            ("Part A", 0.0),
            ("End Credits", 1200.0),
            ("Preview", 1260.0),
            ("Scene", 1300.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![segment(SegmentKind::End, 1300.0, 1440.0)],
                4,
                EndSource::InnerCredits
            )
        );
    }

    #[test]
    fn fallback_starts_the_end_at_the_last_scene_that_credits_precede() {
        let chapters = [
            ("Part A", 0.0),
            ("Credits", 1250.0),
            ("Scene", 1280.0),
            ("Closing Credits", 1300.0),
            ("Scene 2", 1350.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Credits, 1250.0, 1280.0),
                    segment(SegmentKind::Credits, 1300.0, 1350.0),
                    segment(SegmentKind::End, 1350.0, 1440.0),
                ],
                5,
                EndSource::InnerCredits
            )
        );
    }

    #[test]
    fn fallback_starts_the_end_at_the_watched_point_when_the_scene_starts_before_it() {
        let chapters = [("Part A", 0.0), ("Credits", 1100.0), ("Scene", 1200.0)];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Credits, 1100.0, 1200.0),
                    segment(SegmentKind::End, 1296.0, 1440.0),
                ],
                3,
                EndSource::WatchedPoint
            )
        );
    }

    #[test]
    fn fallback_names_the_watched_point_as_the_source_when_the_scene_starts_at_it() {
        let chapters = [("Part A", 0.0), ("Credits", 1200.0), ("Scene", 1296.0)];

        let found = ends_in(found_in(&chapters, EPISODE));

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1296.0, 1440.0)],
                EndSource::WatchedPoint
            )
        );
    }

    #[test]
    fn fallback_ignores_a_chapter_of_no_kind_that_a_recap_parts_from_the_credits() {
        let chapters = [
            ("Part A", 0.0),
            ("Credits", 1000.0),
            ("Recap", 1050.0),
            ("Part B", 1100.0),
            ("Part C", 1320.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Credits, 1000.0, 1050.0),
                    segment(SegmentKind::Recap, 1050.0, 1100.0),
                    segment(SegmentKind::End, 1296.0, 1440.0),
                ],
                5,
                EndSource::WatchedPoint
            )
        );
    }

    #[test]
    fn fallback_ignores_a_chapter_of_no_kind_that_follows_the_scene_after_credits() {
        let chapters = [
            ("Part A", 0.0),
            ("Credits", 1100.0),
            ("Scene", 1150.0),
            ("Scene 2", 1320.0),
        ];

        let found = ends_in(found_in(&chapters, EPISODE));

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 1296.0, 1440.0)],
                EndSource::WatchedPoint
            )
        );
    }

    #[test]
    fn fallback_ignores_a_scene_that_starts_after_the_file_ends() {
        let file = File {
            duration: 1000.0,
            ..EPISODE
        };
        let chapters = [
            ("Part A", 0.0),
            ("Credits", 800.0),
            ("Scene", 1100.0),
            ("Scene 2", 1200.0),
        ];

        let found = ends_in(found_in(&chapters, file));

        assert_eq!(
            found,
            (
                vec![segment(SegmentKind::End, 900.0, 1000.0)],
                EndSource::WatchedPoint
            )
        );
    }

    #[test]
    fn overlap_orders_the_segments_by_their_start() {
        let mut list = vec![
            segment(SegmentKind::End, 300.0, 400.0),
            segment(SegmentKind::Recap, 0.0, 40.0),
            segment(SegmentKind::Intro, 60.0, 150.0),
        ];

        settle_overlaps(&mut list);

        assert_eq!(
            list,
            [
                segment(SegmentKind::Recap, 0.0, 40.0),
                segment(SegmentKind::Intro, 60.0, 150.0),
                segment(SegmentKind::End, 300.0, 400.0),
            ]
        );
    }

    #[test]
    fn overlap_ends_a_segment_where_the_next_one_starts() {
        let mut list = vec![
            segment(SegmentKind::Credits, 100.0, 200.0),
            segment(SegmentKind::End, 150.0, 300.0),
        ];

        settle_overlaps(&mut list);

        assert_eq!(
            list,
            [
                segment(SegmentKind::Credits, 100.0, 150.0),
                segment(SegmentKind::End, 150.0, 300.0),
            ]
        );
    }

    #[test]
    fn overlap_ends_a_segment_that_holds_the_next_one_where_the_next_one_starts() {
        let mut list = vec![
            segment(SegmentKind::Credits, 100.0, 400.0),
            segment(SegmentKind::Recap, 150.0, 200.0),
            segment(SegmentKind::End, 250.0, 500.0),
        ];

        settle_overlaps(&mut list);

        assert_eq!(
            list,
            [
                segment(SegmentKind::Credits, 100.0, 150.0),
                segment(SegmentKind::Recap, 150.0, 200.0),
                segment(SegmentKind::End, 250.0, 500.0),
            ]
        );
    }

    #[test]
    fn overlap_leaves_segments_that_touch_or_lie_apart_as_they_are() {
        let mut list = vec![
            segment(SegmentKind::Recap, 0.0, 40.0),
            segment(SegmentKind::Intro, 40.0, 100.0),
            segment(SegmentKind::End, 300.0, 400.0),
        ];
        let before = list.clone();

        settle_overlaps(&mut list);

        assert_eq!(list, before);
    }

    #[test]
    fn overlap_lets_the_later_listed_of_two_equal_starts_run_on() {
        let mut list = vec![
            segment(SegmentKind::Intro, 60.0, 150.0),
            segment(SegmentKind::End, 60.0, 200.0),
        ];

        settle_overlaps(&mut list);

        assert_eq!(
            list,
            [
                segment(SegmentKind::Intro, 60.0, 60.0),
                segment(SegmentKind::End, 60.0, 200.0),
            ]
        );
    }

    #[test]
    fn overlap_settles_the_end_at_the_watched_point_with_the_segments_around_it() {
        let chapters = [
            ("Part A", 0.0),
            ("Credits", 1250.0),
            ("Recap", 1300.0),
            ("Part B", 1340.0),
        ];

        let found = found_in(&chapters, EPISODE);

        assert_eq!(
            found,
            segments_found(
                vec![
                    segment(SegmentKind::Credits, 1250.0, 1296.0),
                    segment(SegmentKind::End, 1296.0, 1300.0),
                    segment(SegmentKind::Recap, 1300.0, 1340.0),
                ],
                4,
                EndSource::WatchedPoint
            )
        );
    }

    mod summary_cases {
        use super::*;

        #[test]
        fn every_segment_found_is_given_as_a_range_and_the_end_as_its_start() {
            let chapters = [
                ("Previously On", 0.0),
                ("Part A", 40.0),
                ("Opening", 60.0),
                ("Part B", 150.0),
                ("Ending", 600.0),
                ("Epilogue", 690.0),
                ("End Credits", 1200.0),
            ];

            let summary = found_in(&chapters, EPISODE).summary();

            assert_eq!(
                summary,
                Summary {
                    chapters: 7,
                    recap: Some(Span { start: 0, end: 40 }),
                    intro: Some(Span {
                        start: 60,
                        end: 150
                    }),
                    credits: vec![Span {
                        start: 600,
                        end: 690
                    }],
                    end: Some(1200),
                    end_source: EndSource::Chapters,
                }
            );
        }

        #[test]
        fn nothing_found_is_given_as_absent_with_the_count_of_chapters() {
            let chapters = [("Chapter 01", 0.0), ("Chapter 02", 600.0)];

            let summary = found_in(&chapters, FILE).summary();

            assert_eq!(
                summary,
                Summary {
                    chapters: 2,
                    recap: None,
                    intro: None,
                    credits: Vec::new(),
                    end: None,
                    end_source: EndSource::None,
                }
            );
        }

        #[test]
        fn two_inner_credits_are_listed_in_order_of_their_start() {
            let chapters = [
                ("Part A", 0.0),
                ("Ending", 300.0),
                ("Part B", 400.0),
                ("Ending", 1100.0),
                ("Part C", 1320.0),
            ];

            let summary = found_in(&chapters, EPISODE).summary();

            assert_eq!(
                summary.credits,
                [
                    Span {
                        start: 300,
                        end: 400
                    },
                    Span {
                        start: 1100,
                        end: 1320
                    }
                ]
            );
            assert_eq!(summary.end, Some(1320));
            assert_eq!(summary.end_source, EndSource::InnerCredits);
        }

        #[test]
        fn every_time_is_rounded_down_to_a_whole_second() {
            let found = segments_found(
                vec![
                    segment(SegmentKind::Recap, 0.9, 40.99),
                    segment(SegmentKind::Intro, 60.5, 150.01),
                    segment(SegmentKind::Credits, 600.999, 690.5),
                    segment(SegmentKind::End, 1296.99, 1440.0),
                ],
                4,
                EndSource::WatchedPoint,
            );

            let summary = found.summary();

            assert_eq!(summary.recap, Some(Span { start: 0, end: 40 }));
            assert_eq!(
                summary.intro,
                Some(Span {
                    start: 60,
                    end: 150
                })
            );
            assert_eq!(
                summary.credits,
                [Span {
                    start: 600,
                    end: 690
                }]
            );
            assert_eq!(summary.end, Some(1296));
            assert_eq!(summary.end_source, EndSource::WatchedPoint);
        }

        #[test]
        fn the_end_source_is_named_as_the_report_names_it() {
            let names = [
                (EndSource::Chapters, "chapters"),
                (EndSource::WatchedPoint, "watched-point"),
                (EndSource::InnerCredits, "inner-credits"),
                (EndSource::None, "none"),
            ];

            for (end_source, name) in names {
                assert_eq!(end_source.as_str(), name);
            }
        }
    }

    /// The `chapter-list` of an mpv that reports each chapter's optional title and time; a
    /// `None` count reports no `chapter-list/count`.
    #[derive(Debug)]
    struct ListedChapters {
        count: Option<i64>,
        chapters: Vec<(Option<&'static str>, Option<f64>)>,
    }

    impl ListedChapters {
        fn of(chapters: Vec<(Option<&'static str>, Option<f64>)>) -> Self {
            ListedChapters {
                count: i64::try_from(chapters.len()).ok(),
                chapters,
            }
        }

        fn chapter_and_key<'a>(&self, name: &'a str) -> Option<(usize, &'a str)> {
            let (index, key) = name.strip_prefix("chapter-list/")?.split_once('/')?;
            Some((index.parse().ok()?, key))
        }
    }

    impl TrackProps for ListedChapters {
        fn text(&self, name: &str) -> Option<String> {
            let (index, key) = self.chapter_and_key(name)?;
            let (title, _) = self.chapters.get(index)?;
            title.filter(|_| key == "title").map(str::to_owned)
        }

        fn int(&self, name: &str) -> Option<i64> {
            self.count.filter(|_| name == "chapter-list/count")
        }

        fn float(&self, name: &str) -> Option<f64> {
            let (index, key) = self.chapter_and_key(name)?;
            let (_, time) = self.chapters.get(index)?;
            time.filter(|_| key == "time")
        }

        fn flag(&self, _name: &str) -> Option<bool> {
            None
        }
    }

    #[test]
    fn chapter_list_is_read_in_the_order_of_the_file() {
        let listed = ListedChapters::of(vec![
            (Some("Recap"), Some(0.0)),
            (Some("Opening"), Some(40.5)),
            (Some("Part A"), Some(130.0)),
        ]);

        assert_eq!(
            read_chapter_list(&listed),
            [
                chapter("Recap", 0.0),
                chapter("Opening", 40.5),
                chapter("Part A", 130.0)
            ]
        );
    }

    #[test]
    fn chapter_list_reads_a_chapter_without_a_title_with_an_empty_one() {
        let listed = ListedChapters::of(vec![(None, Some(0.0)), (Some("Part A"), Some(90.0))]);

        assert_eq!(
            read_chapter_list(&listed),
            [chapter("", 0.0), chapter("Part A", 90.0)]
        );
    }

    #[test]
    fn chapter_list_leaves_out_a_chapter_without_a_time_that_is_finite_and_at_least_0() {
        let listed = ListedChapters::of(vec![
            (Some("Missing"), None),
            (Some("Not a number"), Some(f64::NAN)),
            (Some("Unending"), Some(f64::INFINITY)),
            (Some("Before the start"), Some(-0.5)),
            (Some("Kept"), Some(12.0)),
        ]);

        assert_eq!(read_chapter_list(&listed), [chapter("Kept", 12.0)]);
    }

    #[test]
    fn chapter_list_reads_a_chapter_after_a_left_out_one_from_its_own_index() {
        let listed = ListedChapters::of(vec![
            (Some("Recap"), Some(0.0)),
            (Some("Missing"), None),
            (Some("Opening"), Some(60.0)),
        ]);

        assert_eq!(
            read_chapter_list(&listed),
            [chapter("Recap", 0.0), chapter("Opening", 60.0)]
        );
    }

    #[test]
    fn chapter_list_is_empty_when_mpv_reports_no_count() {
        let listed = ListedChapters {
            count: None,
            chapters: vec![(Some("Recap"), Some(0.0))],
        };

        assert_eq!(read_chapter_list(&listed), []);
    }

    #[test]
    fn chapter_list_is_empty_for_a_file_without_chapters() {
        assert_eq!(read_chapter_list(&ListedChapters::of(Vec::new())), []);
    }
}
