//! Segments: what a file's chapter titles say its recap, intro and credits are
//! (`specs/019-skip-hints.md`).

use std::sync::LazyLock;

use fancy_regex::{Regex, RegexBuilder};

/// A part of a file as mpv reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
    /// The chapter's title; empty when the file gives none.
    pub title: String,
    /// Seconds from the start of the file.
    pub start: f64,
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

/// What `find` needs to know of a file besides its chapters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct File {
    /// Seconds; above 0.
    pub duration: f64,
    /// Whether the file is in Movies, where a film has no next episode.
    pub movies: bool,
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

/// The segments of a file, how many chapters it was found from and where its end comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Segments {
    pub list: Vec<Segment>,
    pub chapters: usize,
    pub end_source: EndSource,
}

impl Segments {
    /// The index in `list` of the segment whose hint shows at a position in seconds: from its
    /// start until `HINT_LEAD_OUT_SECONDS` before its end (`specs/019-skip-hints.md`, FR-11).
    #[must_use]
    pub fn hint_at(&self, position: f64) -> Option<usize> {
        self.list.iter().position(|segment| {
            segment.start <= position && position < segment.end - HINT_LEAD_OUT_SECONDS
        })
    }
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

/// The runs of a file, in order of their start. A chapter of no kind is a run of its own.
fn runs(chapters: &[Chapter], duration: f64) -> Vec<Run> {
    let mut sorted: Vec<&Chapter> = chapters.iter().collect();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let ends = sorted
        .iter()
        .skip(1)
        .map(|chapter| chapter.start)
        .chain(std::iter::once(duration));

    let mut runs: Vec<Run> = Vec::new();
    for (chapter, end) in sorted.iter().zip(ends) {
        if end - chapter.start < MIN_CHAPTER_SECONDS {
            continue;
        }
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

/// The credits runs that a chapter other than a preview follows: a preview after credits makes
/// them part of the end, and credits at the end of the file are the end itself.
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

/// The segments that a file's chapters give (`specs/019-skip-hints.md`, FR-2 to FR-5).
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
    let end_source = match end_from_chapters(&runs, file) {
        Some(end) => {
            list.push(end);
            EndSource::Chapters
        }
        None => EndSource::None,
    };

    Segments {
        list,
        chapters: chapters.len(),
        end_source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    const FILE: File = File {
        duration: 1440.0,
        movies: false,
        has_next: true,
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

        let mut list = find(&chapters, FILE).list;
        list.sort_by(|a, b| a.start.total_cmp(&b.start));

        assert_eq!(
            list,
            [
                segment(SegmentKind::Credits, 100.0, 160.0),
                segment(SegmentKind::Recap, 160.0, 200.0),
                segment(SegmentKind::Intro, 200.0, 260.0),
            ]
        );
    }

    fn segments_of(list: Vec<Segment>) -> Segments {
        Segments {
            list,
            chapters: 0,
            end_source: EndSource::None,
        }
    }

    /// The `End` segments and the end source that `find` gives for chapters of `(title, start)`.
    fn end_of(chapters: &[(&str, f64)], duration: f64, movies: bool) -> (Vec<Segment>, EndSource) {
        let chapters: Vec<_> = chapters
            .iter()
            .map(|&(title, start)| chapter(title, start))
            .collect();
        let file = File {
            duration,
            movies,
            ..FILE
        };

        let found = find(&chapters, file);

        let ends = found
            .list
            .into_iter()
            .filter(|segment| segment.kind == SegmentKind::End)
            .collect();
        (ends, found.end_source)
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
}
