//! Keeping the screen awake while a video plays (`specs/029-screen-awake.md`).

use std::collections::HashMap;
use std::env;
use std::ffi::OsStr;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use thiserror::Error;

use crate::diag::Report;

const FINISH_TIMEOUT: Duration = Duration::from_secs(1);

/// The service that granted a hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Via {
    Screensaver,
    Portal,
}

impl Via {
    #[must_use]
    fn as_str(self) -> &'static str {
        match self {
            Self::Screensaver => "screensaver",
            Self::Portal => "portal",
        }
    }
}

/// What one `inhibit` report line records (`specs/029-screen-awake.md`, FR-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Held(Via),
    Released(Via),
    Failed,
    Off,
}

impl Event {
    /// The `inhibit` report line's fields: `action`, then `via`.
    #[must_use]
    fn fields(self) -> [(&'static str, &'static str); 2] {
        let (action, via) = match self {
            Self::Held(via) => ("held", via.as_str()),
            Self::Released(via) => ("released", via.as_str()),
            Self::Failed => ("failed", "none"),
            Self::Off => ("off", "none"),
        };
        [("action", action), ("via", via)]
    }
}

/// Why a service did not grant or release a hold.
#[derive(Debug, Error)]
enum ServiceError {
    #[error("session bus: {0}")]
    Bus(zbus::Error),
    #[error("{0}")]
    Call(zbus::Error),
    #[error("no hold to release")]
    NotHeld,
}

/// The two services that can hold the screen awake.
trait Services {
    /// Asks the service `via` for a hold.
    fn hold(&mut self, via: Via) -> Result<(), ServiceError>;

    /// Gives back the hold that the service `via` granted.
    fn release(&mut self, via: Via) -> Result<(), ServiceError>;
}

/// Takes holds from the services and records each one in the session report.
#[derive(Debug)]
struct Holder<S> {
    services: S,
    held: Option<Via>,
    report: Report,
}

impl<S: Services> Holder<S> {
    #[must_use]
    fn new(services: S, report: Report) -> Self {
        Self {
            services,
            held: None,
            report,
        }
    }

    fn hold(&mut self) {
        if self.held.is_some() {
            return;
        }
        let mut refusals = Vec::new();
        for via in [Via::Screensaver, Via::Portal] {
            match self.services.hold(via) {
                Ok(()) => {
                    self.held = Some(via);
                    self.record(Event::Held(via));
                    return;
                }
                Err(error) => refusals.push(format!("{}: {error}", via.as_str())),
            }
        }
        self.record(Event::Failed);
        self.report
            .error(&format!("inhibit: {}", refusals.join("; ")));
    }

    fn release(&mut self) {
        let Some(via) = self.held.take() else {
            return;
        };
        let outcome = self.services.release(via);
        self.record(Event::Released(via));
        if let Err(error) = outcome {
            self.report.error(&format!("inhibit: release: {error}"));
        }
    }

    fn record(&self, event: Event) {
        self.report.line("inhibit", &event.fields());
    }
}

const SCREENSAVER: &str = "org.freedesktop.ScreenSaver";
const SCREENSAVER_PATH: &str = "/org/freedesktop/ScreenSaver";
const APPLICATION_NAME: &str = "Shuriken";
const REASON: &str = "Playing video";
const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_INHIBIT: &str = "org.freedesktop.portal.Inhibit";
const PORTAL_REQUEST: &str = "org.freedesktop.portal.Request";
const INHIBIT_IDLE: u32 = 8;

/// The user's session bus, opened on first use and kept, with the hold each service granted on it.
#[derive(Debug, Default)]
struct SessionBus {
    /// The bus address to open instead of the environment's session bus.
    address: Option<String>,
    connection: Option<zbus::blocking::Connection>,
    cookie: Option<u32>,
    request: Option<zbus::zvariant::OwnedObjectPath>,
}

impl SessionBus {
    fn connection(&mut self) -> Result<&zbus::blocking::Connection, ServiceError> {
        let connection = match self.connection.take() {
            Some(open) => open,
            None => match &self.address {
                Some(address) => zbus::blocking::connection::Builder::address(address.as_str())
                    .and_then(zbus::blocking::connection::Builder::build),
                None => zbus::blocking::Connection::session(),
            }
            .map_err(ServiceError::Bus)?,
        };
        Ok(self.connection.insert(connection))
    }

    /// Asks the screensaver service for a hold and keeps the cookie it answers with.
    fn hold_screensaver(&mut self) -> Result<(), ServiceError> {
        let reply = self
            .connection()?
            .call_method(
                Some(SCREENSAVER),
                SCREENSAVER_PATH,
                Some(SCREENSAVER),
                "Inhibit",
                &(APPLICATION_NAME, REASON),
            )
            .map_err(ServiceError::Call)?;
        let cookie = reply
            .body()
            .deserialize::<u32>()
            .map_err(ServiceError::Call)?;
        self.cookie = Some(cookie);
        Ok(())
    }

    /// Gives the screensaver service back the cookie of its hold.
    fn release_screensaver(&mut self) -> Result<(), ServiceError> {
        let cookie = self.cookie.take().ok_or(ServiceError::NotHeld)?;
        self.connection()?
            .call_method(
                Some(SCREENSAVER),
                SCREENSAVER_PATH,
                Some(SCREENSAVER),
                "UnInhibit",
                &cookie,
            )
            .map_err(ServiceError::Call)?;
        Ok(())
    }
}

impl SessionBus {
    /// Asks the desktop portal to inhibit idleness and keeps the request it answers with.
    fn hold_portal(&mut self) -> Result<(), ServiceError> {
        let options = HashMap::from([("reason", zbus::zvariant::Value::from(REASON))]);
        let reply = self
            .connection()?
            .call_method(
                Some(PORTAL),
                PORTAL_PATH,
                Some(PORTAL_INHIBIT),
                "Inhibit",
                &("", INHIBIT_IDLE, options),
            )
            .map_err(ServiceError::Call)?;
        let request = reply
            .body()
            .deserialize::<zbus::zvariant::OwnedObjectPath>()
            .map_err(ServiceError::Call)?;
        self.request = Some(request);
        Ok(())
    }

    /// Closes the portal request of the hold.
    fn release_portal(&mut self) -> Result<(), ServiceError> {
        let request = self.request.take().ok_or(ServiceError::NotHeld)?;
        self.connection()?
            .call_method(
                Some(PORTAL),
                request.as_str(),
                Some(PORTAL_REQUEST),
                "Close",
                &(),
            )
            .map_err(ServiceError::Call)?;
        Ok(())
    }
}

impl Services for SessionBus {
    fn hold(&mut self, via: Via) -> Result<(), ServiceError> {
        match via {
            Via::Screensaver => self.hold_screensaver(),
            Via::Portal => self.hold_portal(),
        }
    }

    fn release(&mut self, via: Via) -> Result<(), ServiceError> {
        match via {
            Via::Screensaver => self.release_screensaver(),
            Via::Portal => self.release_portal(),
        }
    }
}

#[derive(Debug)]
enum Request {
    Hold,
    Release,
    Finish(mpsc::Sender<()>),
}

/// Follows whether a video plays and asks for the hold on a thread of its own, so that a slow
/// service never delays a frame or an input (`specs/029-screen-awake.md`, FR-4).
#[derive(Debug)]
pub struct Inhibitor {
    wanted: bool,
    link: Link,
}

#[derive(Debug)]
enum Link {
    Worker(mpsc::Sender<Request>),
    Off(Report),
}

impl Inhibitor {
    /// Starts the worker over the session bus, or records `off` when `SHURIKEN_NO_INHIBIT` is set.
    #[must_use]
    pub fn start(report: Report) -> Self {
        Self::from_switch(report, env::var_os("SHURIKEN_NO_INHIBIT").as_deref())
    }

    /// Records `off` when `shuriken_no_inhibit` switches holds off, else follows the session bus.
    #[must_use]
    fn from_switch(report: Report, shuriken_no_inhibit: Option<&OsStr>) -> Self {
        if switched_off(shuriken_no_inhibit) {
            Self::off(report)
        } else {
            Self::with(&report, SessionBus::default())
        }
    }

    /// Starts the thread `inhibit`, which runs each request on one `Holder` over `services`.
    #[must_use]
    fn with(report: &Report, services: impl Services + Send + 'static) -> Self {
        let (requests, received) = mpsc::channel();
        let worker_report = report.clone();
        let started = thread::Builder::new()
            .name("inhibit".to_owned())
            .spawn(move || {
                let mut holder = Holder::new(services, worker_report);
                for request in received {
                    match request {
                        Request::Hold => holder.hold(),
                        Request::Release => holder.release(),
                        Request::Finish(done) => {
                            holder.release();
                            let _ = done.send(());
                            break;
                        }
                    }
                }
            });
        if let Err(error) = started {
            report.error(&format!("inhibit: worker thread: {error}"));
        }
        Self {
            wanted: false,
            link: Link::Worker(requests),
        }
    }

    /// An inhibitor that asks no service and records `off` where a hold would have been asked for.
    #[must_use]
    pub fn off(report: Report) -> Self {
        Self {
            wanted: false,
            link: Link::Off(report),
        }
    }

    /// Asks for a hold or a release when `playing` differs from the last call's.
    pub fn follow(&mut self, playing: bool) {
        if playing == self.wanted {
            return;
        }
        self.wanted = playing;
        match &self.link {
            Link::Worker(requests) => {
                let request = if playing {
                    Request::Hold
                } else {
                    Request::Release
                };
                let _ = requests.send(request);
            }
            Link::Off(report) => {
                if playing {
                    report.line("inhibit", &Event::Off.fields());
                }
            }
        }
    }

    /// Releases the hold and stops the thread, waiting up to 1 s for the release.
    pub fn finish(&mut self) {
        self.finish_within(FINISH_TIMEOUT);
    }

    fn finish_within(&mut self, limit: Duration) {
        self.wanted = false;
        let Link::Worker(requests) = &self.link else {
            return;
        };
        let (done, finished) = mpsc::channel();
        if requests.send(Request::Finish(done)).is_ok() {
            let _ = finished.recv_timeout(limit);
        }
    }

    #[must_use]
    pub fn wanted(&self) -> bool {
        self.wanted
    }
}

/// An empty value counts as unset, as for `SHURIKEN_X11` (`specs/029-screen-awake.md`, FR-8).
fn switched_off(shuriken_no_inhibit: Option<&OsStr>) -> bool {
    super::is_set(shuriken_no_inhibit)
}

#[cfg(test)]
mod tests;
