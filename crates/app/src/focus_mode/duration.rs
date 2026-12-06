use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FocusDuration {
    #[default]
    UntilTurnedOff,
    HalfHour,
    Hour,
    TwoHours,
}

impl FocusDuration {
    pub(crate) const ALL: [Self; 4] = [
        Self::UntilTurnedOff,
        Self::HalfHour,
        Self::Hour,
        Self::TwoHours,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::UntilTurnedOff => "Until I turn it off",
            Self::HalfHour => "30 minutes",
            Self::Hour => "1 hour",
            Self::TwoHours => "2 hours",
        }
    }

    pub(super) fn timeout(self) -> Option<Duration> {
        match self {
            Self::UntilTurnedOff => None,
            Self::HalfHour => Some(Duration::from_secs(30 * 60)),
            Self::Hour => Some(Duration::from_secs(60 * 60)),
            Self::TwoHours => Some(Duration::from_secs(2 * 60 * 60)),
        }
    }
}
