//! The chapters of the demo series give each episode the intro and the end that
//! `specs/022-skip-countdown.md`, FR-9 names; the test does not check the hint's label.

use shuriken::segments::{self, EndSource, File, Span, Summary};
use xtask::demo_media::{DEMO_SERIES, SERIES_SECONDS};

#[test]
fn each_episode_has_an_intro_and_an_end_from_its_chapters() {
    let last = DEMO_SERIES.len() - 1;
    for (index, episode) in DEMO_SERIES.iter().enumerate() {
        let chapters: Vec<segments::Chapter> = episode
            .chapters()
            .iter()
            .map(|chapter| segments::Chapter {
                title: chapter.title.to_string(),
                start: f64::from(chapter.start),
            })
            .collect();
        let file = File {
            duration: f64::from(SERIES_SECONDS),
            movies: false,
            has_next: index < last,
        };

        let summary = segments::find(&chapters, file).summary();

        let expected = Summary {
            chapters: 5,
            recap: None,
            intro: Some(Span { start: 0, end: 90 }),
            credits: Vec::new(),
            end: Some(1265),
            end_source: EndSource::Chapters,
        };
        assert_eq!(summary, expected, "{}", episode.path);
    }
}
