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
    release_fails: bool,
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
        if self.release_fails {
            Err(ServiceError::Call(zbus::Error::Failure("gone".to_owned())))
        } else {
            Ok(())
        }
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

fn inhibit_lines(report: &Report, folder: &std::path::Path) -> Vec<String> {
    crate::diag::lines_after_flush(report, folder)
        .into_iter()
        .filter(|line| line.contains("inhibit:"))
        .collect()
}

#[test]
fn a_release_goes_to_the_service_that_holds() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let fake = Fake {
        grants: vec![Via::Portal],
        ..Fake::default()
    };
    let mut holder = Holder::new(fake, report.clone());
    holder.hold();

    holder.release();

    assert_eq!(
        holder.services.calls,
        [
            ("hold", Via::Screensaver),
            ("hold", Via::Portal),
            ("release", Via::Portal)
        ]
    );
    assert_eq!(holder.held, None);
    let lines = inhibit_lines(&report, folder.path());
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[1].ends_with("inhibit: action=released via=portal"),
        "{lines:?}"
    );
}

#[test]
fn a_failed_release_is_recorded_once() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let fake = Fake {
        grants: vec![Via::Screensaver],
        release_fails: true,
        ..Fake::default()
    };
    let mut holder = Holder::new(fake, report.clone());
    holder.hold();

    holder.release();
    holder.release();

    assert_eq!(
        holder.services.calls,
        [("hold", Via::Screensaver), ("release", Via::Screensaver)]
    );
    let all = crate::diag::lines_after_flush(&report, folder.path());
    assert_eq!(
        all.iter()
            .filter(|line| line.ends_with("inhibit: action=released via=screensaver"))
            .count(),
        1,
        "{all:?}"
    );
    assert_eq!(
        all.iter()
            .filter(|line| line.ends_with(r#"error: message="inhibit: release: gone""#))
            .count(),
        1,
        "{all:?}"
    );
}

#[test]
fn each_hold_asks_the_screensaver_service_again() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let fake = Fake {
        grants: vec![Via::Screensaver, Via::Portal],
        ..Fake::default()
    };
    let mut holder = Holder::new(fake, report);
    holder.hold();
    holder.release();

    holder.hold();

    assert_eq!(
        holder.services.calls,
        [
            ("hold", Via::Screensaver),
            ("release", Via::Screensaver),
            ("hold", Via::Screensaver)
        ]
    );
    assert_eq!(holder.held, Some(Via::Screensaver));
}

#[test]
fn each_hold_asks_both_services_again() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let fake = Fake {
        grants: vec![Via::Portal],
        ..Fake::default()
    };
    let mut holder = Holder::new(fake, report);

    holder.hold();
    holder.release();
    holder.hold();

    assert_eq!(
        holder.services.calls,
        [
            ("hold", Via::Screensaver),
            ("hold", Via::Portal),
            ("release", Via::Portal),
            ("hold", Via::Screensaver),
            ("hold", Via::Portal)
        ]
    );
    assert_eq!(holder.held, Some(Via::Portal));
}

/// A `Fake` that the worker thread and the test both see, and that sends each call on `calls`.
#[derive(Debug)]
struct Shared {
    fake: Fake,
    calls: mpsc::Sender<(&'static str, Via)>,
}

impl Services for Shared {
    fn hold(&mut self, via: Via) -> Result<(), ServiceError> {
        let _ = self.calls.send(("hold", via));
        self.fake.hold(via)
    }

    fn release(&mut self, via: Via) -> Result<(), ServiceError> {
        let _ = self.calls.send(("release", via));
        self.fake.release(via)
    }
}

#[test]
fn a_hold_is_asked_once_while_playing() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let (calls, received) = mpsc::channel();
    let fake = Fake {
        grants: vec![Via::Screensaver],
        ..Fake::default()
    };
    let mut inhibitor = Inhibitor::with(&report, Shared { fake, calls });

    inhibitor.follow(true);
    inhibitor.follow(true);
    assert!(inhibitor.wanted());
    inhibitor.follow(false);
    assert!(!inhibitor.wanted());
    drop(inhibitor);

    let calls: Vec<_> = received.iter().collect();
    assert_eq!(
        calls,
        [("hold", Via::Screensaver), ("release", Via::Screensaver)]
    );
}

#[test]
fn a_refused_hold_is_asked_once_while_playing() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let (calls, received) = mpsc::channel();
    let mut inhibitor = Inhibitor::with(
        &report,
        Shared {
            fake: Fake::default(),
            calls,
        },
    );

    inhibitor.follow(true);
    inhibitor.follow(true);
    drop(inhibitor);

    let calls: Vec<_> = received.iter().collect();
    assert_eq!(calls, [("hold", Via::Screensaver), ("hold", Via::Portal)]);
}

#[test]
fn finish_releases_the_hold() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let fake = Fake {
        grants: vec![Via::Screensaver],
        ..Fake::default()
    };
    let mut inhibitor = Inhibitor::with(&report, fake);

    inhibitor.follow(true);
    inhibitor.finish();

    assert!(!inhibitor.wanted());
    let lines = inhibit_lines(&report, folder.path());
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].ends_with("inhibit: action=held via=screensaver"),
        "{lines:?}"
    );
    assert!(
        lines[1].ends_with("inhibit: action=released via=screensaver"),
        "{lines:?}"
    );
}

/// A service whose hold answers only once `answer` receives a message.
#[derive(Debug)]
struct Late {
    answer: mpsc::Receiver<()>,
}

impl Services for Late {
    fn hold(&mut self, _via: Via) -> Result<(), ServiceError> {
        let _ = self.answer.recv();
        Ok(())
    }

    fn release(&mut self, _via: Via) -> Result<(), ServiceError> {
        Ok(())
    }
}

#[test]
fn finish_returns_while_a_service_never_answers() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let (answer, waiting) = mpsc::channel();
    let mut inhibitor = Inhibitor::with(&report, Late { answer: waiting });
    inhibitor.follow(true);

    inhibitor.finish_within(Duration::ZERO);

    assert!(!inhibitor.wanted());
    let lines = inhibit_lines(&report, folder.path());
    assert!(lines.is_empty(), "{lines:?}");
    answer.send(()).expect("the service is waiting");
}

/// A service whose hold reports its entry on `entered`, then waits on `gate`, and which reports
/// each release on `releases`.
#[derive(Debug)]
struct Gated {
    entered: mpsc::Sender<()>,
    gate: mpsc::Receiver<()>,
    releases: mpsc::Sender<Via>,
}

impl Services for Gated {
    fn hold(&mut self, _via: Via) -> Result<(), ServiceError> {
        let _ = self.entered.send(());
        let _ = self.gate.recv();
        Ok(())
    }

    fn release(&mut self, via: Via) -> Result<(), ServiceError> {
        let _ = self.releases.send(via);
        Ok(())
    }
}

#[test]
fn a_release_asked_during_a_late_hold_follows_the_grant() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let (entered, entry) = mpsc::channel();
    let (open, gate) = mpsc::channel();
    let (releases, released) = mpsc::channel();
    let mut inhibitor = Inhibitor::with(
        &report,
        Gated {
            entered,
            gate,
            releases,
        },
    );
    inhibitor.follow(true);
    entry.recv().expect("the hold is being asked for");

    inhibitor.follow(false);

    assert_eq!(released.try_recv(), Err(mpsc::TryRecvError::Empty));
    open.send(()).expect("the service is waiting");
    inhibitor.finish_within(Duration::from_secs(60));
    assert_eq!(released.try_iter().collect::<Vec<_>>(), [Via::Screensaver]);
    let lines = inhibit_lines(&report, folder.path());
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].ends_with("inhibit: action=held via=screensaver"),
        "{lines:?}"
    );
    assert!(
        lines[1].ends_with("inhibit: action=released via=screensaver"),
        "{lines:?}"
    );
}

#[test]
fn an_inhibitor_that_is_off_records_each_start() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let mut inhibitor = Inhibitor::off(report.clone());

    inhibitor.follow(true);
    inhibitor.follow(false);
    inhibitor.follow(true);
    inhibitor.finish();

    let lines = inhibit_lines(&report, folder.path());
    assert_eq!(lines.len(), 2, "{lines:?}");
    for line in &lines {
        assert!(line.ends_with("inhibit: action=off via=none"), "{lines:?}");
    }
}

#[test]
fn an_off_inhibitor_records_one_line_per_start() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let mut inhibitor = Inhibitor::off(report.clone());

    inhibitor.follow(true);
    inhibitor.follow(true);

    let lines = inhibit_lines(&report, folder.path());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].ends_with("inhibit: action=off via=none"),
        "{lines:?}"
    );
}

#[test]
fn a_missing_session_bus_refuses_the_hold() {
    let mut bus = SessionBus {
        address: Some("unix:path=/nonexistent/shuriken-bus".to_owned()),
        ..SessionBus::default()
    };

    let refusal = bus.hold_screensaver();

    assert!(matches!(refusal, Err(ServiceError::Bus(_))), "{refusal:?}");
}

#[test]
fn a_missing_session_bus_fails_the_hold() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));
    let bus = SessionBus {
        address: Some("unix:path=/nonexistent/shuriken-bus".to_owned()),
        ..SessionBus::default()
    };
    let mut holder = Holder::new(bus, report.clone());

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
        lines
            .iter()
            .any(|line| line.contains("inhibit: screensaver: session bus:")
                && line.contains("portal: session bus:")),
        "{lines:?}"
    );
}

#[test]
fn the_switch_chooses_the_link() {
    let folder = tempfile::tempdir().expect("a report folder");
    let report = Report::create(Some(folder.path()));

    let unset = Inhibitor::from_switch(report.clone(), None);
    let empty = Inhibitor::from_switch(report.clone(), Some(OsStr::new("")));
    let set = Inhibitor::from_switch(report, Some(OsStr::new("1")));

    assert!(matches!(unset.link, Link::Worker(_)), "{unset:?}");
    assert!(matches!(empty.link, Link::Worker(_)), "{empty:?}");
    assert!(matches!(set.link, Link::Off(_)), "{set:?}");
}

#[test]
fn only_a_non_empty_value_switches_holds_off() {
    assert!(!switched_off(None));
    assert!(!switched_off(Some(OsStr::new(""))));
    assert!(switched_off(Some(OsStr::new("1"))));
    assert!(switched_off(Some(OsStr::new("0"))));
}
