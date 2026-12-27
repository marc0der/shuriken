//! The seeks Shuriken asked mpv for that have not landed yet (`specs/027-chapter-seeks.md`,
//! FR-20), and where the last of them lands.

use std::collections::VecDeque;
use std::time::Duration;

/// How long after its press a seek counts as landed, though mpv reported no position near its
/// landing (`specs/027-chapter-seeks.md`, FR-20).
const LANDING_WAIT: Duration = Duration::from_secs(2);

/// One seek under way.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by tests until playback tracks its seeks")
)]
#[derive(Debug)]
struct Seek {
    /// The position in seconds the seek was asked from.
    from: f64,
    /// The position in seconds the seek lands at.
    landing: f64,
    /// The time of the press that asked for the seek, since the process started.
    asked_at: Duration,
}

impl Seek {
    /// Whether `position` lies nearer to where the seek lands than to where it was asked from.
    fn landed_at(&self, position: f64) -> bool {
        (position - self.landing).abs() < (position - self.from).abs()
    }
}

/// The seeks under way, oldest first, as mpv carries them out in the order asked
/// (`specs/027-chapter-seeks.md`, Addendum, Decisions, 'Seeks land in the order asked').
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by tests until playback tracks its seeks")
)]
#[derive(Debug, Default)]
pub(in crate::app) struct SeeksUnderWay(VecDeque<Seek>);

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by tests until playback tracks its seeks")
)]
impl SeeksUnderWay {
    /// Adds a seek from `from` to `landing`, both in seconds, asked for at `now`.
    pub(in crate::app) fn ask(&mut self, from: f64, landing: f64, now: Duration) {
        self.0.push_back(Seek {
            from,
            landing,
            asked_at: now,
        });
    }

    /// Where the last seek under way lands, in seconds; `None` while no seek is under way.
    #[must_use]
    pub(in crate::app) fn landing(&self) -> Option<f64> {
        self.0.back().map(|seek| seek.landing)
    }

    /// Counts as landed each seek, oldest first, that `position` in seconds shows has landed.
    ///
    /// A seek counts only once every seek before it has landed, so one position may land several.
    pub(in crate::app) fn report(&mut self, position: f64) {
        while self.0.front().is_some_and(|seek| seek.landed_at(position)) {
            self.0.pop_front();
        }
    }

    /// Counts as landed each seek asked for `LANDING_WAIT` or longer before `now`.
    pub(in crate::app) fn expire(&mut self, now: Duration) {
        while self
            .0
            .front()
            .is_some_and(|seek| now.saturating_sub(seek.asked_at) >= LANDING_WAIT)
        {
            self.0.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::SeeksUnderWay;

    const PRESS: Duration = Duration::from_secs(1);

    #[test]
    fn a_seek_is_under_way_until_a_position_nearer_its_landing() {
        let mut seeks = SeeksUnderWay::default();
        seeks.ask(300.0, 290.0, PRESS);
        assert_eq!(seeks.landing(), Some(290.0));

        seeks.report(300.0);
        assert_eq!(seeks.landing(), Some(290.0));
        seeks.report(295.0);
        assert_eq!(seeks.landing(), Some(290.0));
        seeks.report(294.0);
        assert_eq!(seeks.landing(), None);
    }

    #[test]
    fn down_then_left_lands_the_down_at_its_chapter_and_keeps_the_left() {
        let mut seeks = SeeksUnderWay::default();
        seeks.ask(700.0, 90.0, PRESS);
        seeks.ask(90.0, 80.0, PRESS);

        seeks.report(90.0);
        assert_eq!(seeks.landing(), Some(80.0));
        seeks.report(80.0);
        assert_eq!(seeks.landing(), None);
    }

    #[test]
    fn right_then_left_keeps_both_under_way_through_the_stale_position() {
        let mut seeks = SeeksUnderWay::default();
        seeks.ask(300.0, 310.0, PRESS);
        seeks.ask(310.0, 300.0, PRESS);

        seeks.report(300.0);
        assert_eq!(seeks.landing(), Some(300.0));
        seeks.report(310.0);
        assert_eq!(seeks.landing(), Some(300.0));
        seeks.report(300.0);
        assert_eq!(seeks.landing(), None);
    }

    #[test]
    fn one_position_lands_three_lefts_in_turn() {
        let mut seeks = SeeksUnderWay::default();
        seeks.ask(300.0, 290.0, PRESS);
        seeks.ask(290.0, 280.0, PRESS);
        seeks.ask(280.0, 270.0, PRESS);

        seeks.report(290.0);
        assert_eq!(seeks.landing(), Some(270.0));
        seeks.report(270.0);
        assert_eq!(seeks.landing(), None);
    }

    #[test]
    fn a_seek_that_reports_no_landing_counts_as_landed_2_s_after_its_press() {
        let mut seeks = SeeksUnderWay::default();
        seeks.ask(0.0, 0.0, PRESS);

        seeks.report(0.0);
        seeks.expire(PRESS + Duration::from_millis(1_999));
        assert_eq!(seeks.landing(), Some(0.0));
        seeks.expire(PRESS + Duration::from_secs(2));
        assert_eq!(seeks.landing(), None);
    }

    #[test]
    fn the_expiry_of_the_oldest_seek_lets_a_position_land_the_next() {
        let mut seeks = SeeksUnderWay::default();
        seeks.ask(300.0, 310.0, PRESS);
        seeks.ask(310.0, 300.0, PRESS + Duration::from_secs(1));

        seeks.expire(PRESS + Duration::from_millis(1_999));
        seeks.report(300.0);
        assert_eq!(seeks.landing(), Some(300.0));
        seeks.expire(PRESS + Duration::from_secs(2));
        seeks.report(300.0);
        assert_eq!(seeks.landing(), None);
    }
}
