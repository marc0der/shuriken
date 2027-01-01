//! Keeping the screen awake while a video plays (`specs/029-screen-awake.md`).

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

#[cfg(test)]
mod tests;
