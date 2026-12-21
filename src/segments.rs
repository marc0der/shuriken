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
pub enum Kind {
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
#[must_use]
pub fn kind_of(title: &str) -> Option<Kind> {
    PATTERNS
        .iter()
        .find(|(_, regex)| regex.is_match(title).unwrap_or(false))
        .map(|&(kind, _)| kind)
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
}
