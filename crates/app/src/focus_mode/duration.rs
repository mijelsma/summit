use std::{borrow::Cow, time::Duration};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FocusDuration {
    #[default]
    UntilTurnedOff,
    HalfHour,
    Hour,
    TwoHours,
    Custom(u32),
}

impl FocusDuration {
    pub(crate) const PRESETS: [Self; 4] = [
        Self::HalfHour,
        Self::Hour,
        Self::TwoHours,
        Self::UntilTurnedOff,
    ];

    pub(crate) fn label(self) -> Cow<'static, str> {
        match self {
            Self::UntilTurnedOff => "Until I turn it off".into(),
            Self::HalfHour => "30 minutes".into(),
            Self::Hour => "1 hour".into(),
            Self::TwoHours => "2 hours".into(),
            Self::Custom(1) => "1 minute".into(),
            Self::Custom(minutes) => format!("{minutes} minutes").into(),
        }
    }

    pub(super) fn timeout(self) -> Option<Duration> {
        let minutes = match self {
            Self::UntilTurnedOff => return None,
            Self::HalfHour => 30,
            Self::Hour => 60,
            Self::TwoHours => 120,
            Self::Custom(minutes) => minutes,
        };
        Some(Duration::from_secs(u64::from(minutes) * 60))
    }
}
