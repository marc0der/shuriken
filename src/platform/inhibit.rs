//! Keeping the screen awake while a video plays (`specs/029-screen-awake.md`).

use thiserror::Error;

use crate::diag::Report;

/// The service that granted a hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Screensaver,
    Portal,
}

impl Via {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Screensaver => "screensaver",
            Self::Portal => "portal",
        }
    }
}

/// What one `inhibit` report line records (`specs/029-screen-awake.md`, FR-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Held(Via),
    Released(Via),
    Failed,
    Off,
}

impl Event {
    /// The `inhibit` report line's fields: `action`, then `via`.
    #[must_use]
    pub fn fields(self) -> [(&'static str, &'static str); 2] {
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
pub enum ServiceError {
    #[error("session bus: {0}")]
    Bus(zbus::Error),
    #[error("{0}")]
    Call(zbus::Error),
    #[error("no hold to release")]
    NotHeld,
}

/// The two services that can hold the screen awake.
pub trait Services {
    /// Asks the service `via` for a hold.
    fn hold(&mut self, via: Via) -> Result<(), ServiceError>;

    /// Gives back the hold that the service `via` granted.
    fn release(&mut self, via: Via) -> Result<(), ServiceError>;
}

/// Takes holds from the services and records each one in the session report.
#[derive(Debug)]
pub struct Holder<S> {
    services: S,
    held: Option<Via>,
    report: Report,
}

impl<S: Services> Holder<S> {
    #[must_use]
    pub fn new(services: S, report: Report) -> Self {
        Self {
            services,
            held: None,
            report,
        }
    }

    pub fn hold(&mut self) {
        for via in [Via::Screensaver, Via::Portal] {
            if self.services.hold(via).is_ok() {
                self.held = Some(via);
                self.record(Event::Held(via));
                return;
            }
        }
    }

    fn record(&self, event: Event) {
        self.report.line("inhibit", &event.fields());
    }
}

#[cfg(test)]
mod tests;
