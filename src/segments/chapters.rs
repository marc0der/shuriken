//! The chapters that Up and Down move between (`specs/027-chapter-seeks.md`, Terms, FR-6 and
//! FR-7).

use super::{Chapter, lasting_chapters};

/// A chapter or a leading stretch longer than this is no place to land, so the file has no
/// chapters (`specs/027-chapter-seeks.md`, Decisions, 'Chapters on Up and Down').
const MAX_CHAPTER_SECONDS: f64 = 900.0;
/// Up skips a chapter that starts this close after the position, as a seek can land just short
/// of the start it asked for.
const NEXT_MARGIN_SECONDS: f64 = 1.0;
/// Down within this long of a chapter's start goes to the chapter before.
const RESTART_SECONDS: f64 = 3.0;

/// The chapters of a file with chapters, in order of their start.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chapters {
    list: Vec<Chapter>,
}

impl Chapters {
    /// The chapters of a file of `duration` seconds, or `None` when the file has no chapters.
    ///
    /// Chapters under 1 s are left out, as for segments. A file has no chapters with fewer than
    /// two, or with a chapter or a stretch before the first one longer than
    /// `MAX_CHAPTER_SECONDS`.
    #[must_use]
    pub(crate) fn of(chapters: &[Chapter], duration: f64) -> Option<Self> {
        let lasting = lasting_chapters(chapters, duration);
        let leading_stretch = lasting.first()?.0.start;
        let ends = lasting
            .iter()
            .skip(1)
            .map(|(chapter, _)| chapter.start)
            .chain(std::iter::once(duration));
        let longest_stretch = lasting
            .iter()
            .zip(ends)
            .map(|((chapter, _), end)| end - chapter.start)
            .fold(leading_stretch, f64::max);
        (lasting.len() >= 2 && longest_stretch <= MAX_CHAPTER_SECONDS).then(|| Self {
            list: lasting
                .into_iter()
                .map(|(chapter, _)| chapter.clone())
                .collect(),
        })
    }

    /// The index of the first chapter that starts more than `NEXT_MARGIN_SECONDS` after
    /// `position`.
    #[must_use]
    pub(crate) fn next(&self, position: f64) -> Option<usize> {
        self.list
            .iter()
            .position(|chapter| chapter.start > position + NEXT_MARGIN_SECONDS)
    }

    /// The index of the last chapter that starts at least `RESTART_SECONDS` before `position`.
    #[must_use]
    pub(crate) fn previous(&self, position: f64) -> Option<usize> {
        self.list
            .iter()
            .rposition(|chapter| chapter.start <= position - RESTART_SECONDS)
    }

    /// The index of the chapter that `position` is in, or `None` before the first chapter.
    #[must_use]
    pub(crate) fn at(&self, position: f64) -> Option<usize> {
        self.list
            .iter()
            .rposition(|chapter| chapter.start <= position)
    }

    /// The start in seconds of the chapter at `index`.
    #[must_use]
    pub(crate) fn start(&self, index: usize) -> Option<f64> {
        self.list.get(index).map(|chapter| chapter.start)
    }

    /// The name of the chapter at `index`: its title, or `Chapter <n>` from 1 for a title that
    /// holds no letter of any script.
    #[must_use]
    pub(crate) fn name(&self, index: usize) -> Option<String> {
        let chapter = self.list.get(index)?;
        if chapter.title.chars().any(char::is_alphabetic) {
            Some(chapter.title.clone())
        } else {
            Some(format!("Chapter {}", index + 1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::chapters_of;

    /// The four chapters of the spec's acceptance criteria, in a file of 24 minutes.
    fn four_chapters() -> Chapters {
        let chapters = chapters_of(&[
            ("Prologue", 0.0),
            ("Part A", 90.0),
            ("Part B", 674.0),
            ("Epilogue", 1265.0),
        ]);
        Chapters::of(&chapters, 1440.0).expect("four chapters of under 900 s")
    }

    fn starts_of(chapters: &Chapters) -> Vec<f64> {
        chapters.list.iter().map(|chapter| chapter.start).collect()
    }

    #[test]
    fn of_orders_the_chapters_by_their_start() {
        let chapters = chapters_of(&[("Part B", 600.0), ("Prologue", 0.0), ("Part A", 300.0)]);

        let found = Chapters::of(&chapters, 900.0).expect("three chapters");

        assert_eq!(starts_of(&found), [0.0, 300.0, 600.0]);
    }

    #[test]
    fn of_leaves_out_a_chapter_under_1_second_and_a_mark_at_the_end_of_the_file() {
        let chapters = chapters_of(&[
            ("Prologue", 0.0),
            ("Flash", 300.0),
            ("Part A", 300.9),
            ("Part B", 301.9),
            ("Mark", 899.5),
        ]);

        let found = Chapters::of(&chapters, 900.0).expect("three chapters of 1 s or more");

        assert_eq!(starts_of(&found), [0.0, 300.9, 301.9]);
    }

    #[test]
    fn of_gives_no_chapters_for_fewer_than_two() {
        let lists = [
            chapters_of(&[]),
            chapters_of(&[("Film", 0.0)]),
            chapters_of(&[("Film", 0.0), ("Mark", 599.5)]),
        ];

        let found = lists.map(|chapters| Chapters::of(&chapters, 600.0));

        assert_eq!(found, [None, None, None]);
    }

    #[test]
    fn of_gives_no_chapters_when_one_lasts_over_900_seconds() {
        let found = [900.0, 900.1].map(|seconds| {
            let chapters = chapters_of(&[("Part A", 0.0), ("Part B", seconds)]);
            Chapters::of(&chapters, seconds + 100.0).is_some()
        });

        assert_eq!(found, [true, false]);
    }

    #[test]
    fn of_gives_no_chapters_when_the_last_one_runs_over_900_seconds_to_the_end() {
        let chapters = chapters_of(&[("Part A", 0.0), ("Part B", 100.0)]);

        let found = [1000.0, 1000.1].map(|duration| Chapters::of(&chapters, duration).is_some());

        assert_eq!(found, [true, false]);
    }

    #[test]
    fn of_gives_no_chapters_when_the_stretch_before_the_first_lasts_over_900_seconds() {
        let found = [900.0, 900.1].map(|start| {
            let chapters = chapters_of(&[("Part A", start), ("Part B", start + 100.0)]);
            Chapters::of(&chapters, start + 200.0).is_some()
        });

        assert_eq!(found, [true, false]);
    }

    #[test]
    fn of_gives_no_chapters_for_a_sparse_list_of_an_intro_and_credits() {
        let chapters = chapters_of(&[("", 0.0), ("Intro", 60.0), ("", 150.0), ("Credits", 1350.0)]);

        assert_eq!(Chapters::of(&chapters, 1440.0), None);
    }

    #[test]
    fn next_goes_to_the_first_chapter_that_starts_more_than_1_second_on() {
        let chapters = four_chapters();

        let found = [30.0, 89.0, 89.5, 88.9, 700.0].map(|position| chapters.next(position));

        assert_eq!(found, [Some(1), Some(2), Some(2), Some(1), Some(3)]);
    }

    #[test]
    fn next_gives_none_in_the_last_chapter() {
        let chapters = four_chapters();

        assert_eq!(chapters.next(1300.0), None);
        assert_eq!(chapters.next(1264.0), None);
    }

    #[test]
    fn previous_goes_to_the_last_chapter_that_starts_at_least_3_seconds_back() {
        let chapters = four_chapters();

        let found =
            [700.0, 677.0, 676.9, 676.0, 1300.0].map(|position| chapters.previous(position));

        assert_eq!(found, [Some(2), Some(2), Some(1), Some(1), Some(3)]);
    }

    #[test]
    fn previous_gives_none_within_3_seconds_of_the_first_chapter_or_before_it() {
        let chapters = chapters_of(&[("Part A", 10.0), ("Part B", 300.0)]);
        let chapters = Chapters::of(&chapters, 600.0).expect("two chapters");

        let found = [1.0, 5.0, 12.9].map(|position| chapters.previous(position));

        assert_eq!(found, [None; 3]);
        assert_eq!(four_chapters().previous(1.0), None);
    }

    #[test]
    fn at_gives_the_chapter_that_the_position_is_in() {
        let chapters = four_chapters();

        let found = [0.0, 89.9, 90.0, 1300.0].map(|position| chapters.at(position));

        assert_eq!(found, [Some(0), Some(0), Some(1), Some(3)]);
    }

    #[test]
    fn at_gives_none_before_the_first_chapter() {
        let chapters = chapters_of(&[("Part A", 10.0), ("Part B", 300.0)]);
        let chapters = Chapters::of(&chapters, 600.0).expect("two chapters");

        assert_eq!(chapters.at(5.0), None);
    }

    #[test]
    fn start_gives_the_start_of_each_chapter_and_none_past_the_last() {
        let chapters = four_chapters();

        let found = [0, 1, 2, 3, 4].map(|index| chapters.start(index));

        assert_eq!(
            found,
            [Some(0.0), Some(90.0), Some(674.0), Some(1265.0), None]
        );
    }

    #[test]
    fn name_gives_the_title_of_a_chapter() {
        let chapters = chapters_of(&[
            ("Part B", 0.0),
            ("Chapter 01", 100.0),
            ("オープニング", 200.0),
        ]);
        let chapters = Chapters::of(&chapters, 300.0).expect("three chapters");

        let found = [0, 1, 2].map(|index| chapters.name(index));

        assert_eq!(
            found,
            ["Part B", "Chapter 01", "オープニング"].map(|name| Some(name.to_owned()))
        );
    }

    #[test]
    fn name_counts_from_1_for_a_title_without_a_letter() {
        let chapters = chapters_of(&[
            ("", 0.0),
            ("01", 100.0),
            ("00:05:00.000", 200.0),
            ("♪", 300.0),
            ("- 4 -", 400.0),
        ]);
        let chapters = Chapters::of(&chapters, 500.0).expect("five chapters");

        let found = [0, 1, 2, 3, 4].map(|index| chapters.name(index));

        assert_eq!(
            found,
            [
                "Chapter 1",
                "Chapter 2",
                "Chapter 3",
                "Chapter 4",
                "Chapter 5"
            ]
            .map(|name| Some(name.to_owned()))
        );
    }

    #[test]
    fn name_counts_the_chapters_left_after_those_under_1_second() {
        let chapters = chapters_of(&[("Prologue", 0.0), ("", 100.0), ("", 100.5)]);
        let chapters = Chapters::of(&chapters, 500.0).expect("two chapters");

        assert_eq!(chapters.name(1), Some("Chapter 2".to_owned()));
        assert_eq!(chapters.name(2), None);
    }
}
