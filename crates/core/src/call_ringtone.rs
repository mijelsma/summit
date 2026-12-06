/// A locally bundled call cadence, including the pause before its next cycle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallRingtone {
    Summit,
    Switchboard,
    Bell,
    Relay,
    Horizon,
    Interval,
    Doubletap,
    Aurora,
    Signal,
    Lookout,
}

impl CallRingtone {
    pub const DEFAULT: Self = Self::Switchboard;

    pub const ALL: [Self; 10] = [
        Self::Summit,
        Self::Switchboard,
        Self::Bell,
        Self::Relay,
        Self::Horizon,
        Self::Interval,
        Self::Doubletap,
        Self::Aurora,
        Self::Signal,
        Self::Lookout,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Summit => "Summit Ring",
            Self::Switchboard => "Switchboard",
            Self::Bell => "Bell Tower",
            Self::Relay => "Relay",
            Self::Horizon => "Horizon",
            Self::Interval => "Interval",
            Self::Doubletap => "Double Tap",
            Self::Aurora => "Aurora",
            Self::Signal => "Signal",
            Self::Lookout => "Lookout",
        }
    }

    pub const fn preference_key(self) -> &'static str {
        match self {
            Self::Summit => "ring-summit",
            Self::Switchboard => "ring-switchboard",
            Self::Bell => "ring-bell",
            Self::Relay => "ring-relay",
            Self::Horizon => "ring-horizon",
            Self::Interval => "ring-interval",
            Self::Doubletap => "ring-double-tap",
            Self::Aurora => "ring-aurora",
            Self::Signal => "ring-signal",
            Self::Lookout => "ring-lookout",
        }
    }
}
