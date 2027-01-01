use super::*;

#[test]
fn event_fields_hold_both_keys() {
    let cases = [
        (Event::Held(Via::Screensaver), "held", "screensaver"),
        (Event::Held(Via::Portal), "held", "portal"),
        (Event::Released(Via::Screensaver), "released", "screensaver"),
        (Event::Released(Via::Portal), "released", "portal"),
        (Event::Failed, "failed", "none"),
        (Event::Off, "off", "none"),
    ];
    for (event, action, via) in cases {
        assert_eq!(
            event.fields(),
            [("action", action), ("via", via)],
            "{event:?}"
        );
    }
}

/// A stand-in for the services: records each call and grants only the services in `grants`.
#[derive(Debug, Default)]
struct Fake {
    grants: Vec<Via>,
    calls: Vec<(&'static str, Via)>,
}

impl Services for Fake {
    fn hold(&mut self, via: Via) -> Result<(), ServiceError> {
        self.calls.push(("hold", via));
        if self.grants.contains(&via) {
            Ok(())
        } else {
            Err(ServiceError::Call(zbus::Error::Failure(
                "refused".to_owned(),
            )))
        }
    }

    fn release(&mut self, via: Via) -> Result<(), ServiceError> {
        self.calls.push(("release", via));
        Ok(())
    }
}

#[test]
fn the_screensaver_service_is_asked_first() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let fake = Fake {
        grants: vec![Via::Screensaver, Via::Portal],
        ..Fake::default()
    };
    let mut holder = Holder::new(fake, report.clone());

    holder.hold();

    assert_eq!(holder.services.calls, [("hold", Via::Screensaver)]);
    assert_eq!(holder.held, Some(Via::Screensaver));
    let lines = crate::diag::lines_after_flush(&report, folder.path());
    let inhibit: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("inhibit:"))
        .collect();
    assert_eq!(inhibit.len(), 1, "{lines:?}");
    assert!(
        inhibit[0].ends_with("inhibit: action=held via=screensaver"),
        "{inhibit:?}"
    );
}

#[test]
fn the_portal_is_asked_after_a_refusal() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let fake = Fake {
        grants: vec![Via::Portal],
        ..Fake::default()
    };
    let mut holder = Holder::new(fake, report.clone());

    holder.hold();

    assert_eq!(
        holder.services.calls,
        [("hold", Via::Screensaver), ("hold", Via::Portal)]
    );
    assert_eq!(holder.held, Some(Via::Portal));
    let lines = crate::diag::lines_after_flush(&report, folder.path());
    let inhibit: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("inhibit:"))
        .collect();
    assert_eq!(inhibit.len(), 1, "{lines:?}");
    assert!(
        inhibit[0].ends_with("inhibit: action=held via=portal"),
        "{inhibit:?}"
    );
}

#[test]
fn a_hold_that_neither_grants_is_failed() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let mut holder = Holder::new(Fake::default(), report.clone());

    holder.hold();

    assert_eq!(holder.held, None);
    let lines = crate::diag::lines_after_flush(&report, folder.path());
    assert!(
        lines
            .iter()
            .any(|line| line.ends_with("inhibit: action=failed via=none")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|line| line
            .ends_with(r#"error: message="inhibit: screensaver: refused; portal: refused""#)),
        "{lines:?}"
    );
}

#[test]
fn a_second_hold_asks_no_service() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let fake = Fake {
        grants: vec![Via::Screensaver],
        ..Fake::default()
    };
    let mut holder = Holder::new(fake, report.clone());
    holder.hold();

    holder.hold();

    assert_eq!(holder.services.calls, [("hold", Via::Screensaver)]);
    let lines = crate::diag::lines_after_flush(&report, folder.path());
    let held = lines
        .iter()
        .filter(|line| line.contains("inhibit:"))
        .count();
    assert_eq!(held, 1, "{lines:?}");
}
