use crate::{MessageAlertPreferences, WorkingHours};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAlertChange {
    Enabled(bool),
    PauseUntil(Option<i64>),
    WorkingHours(Option<WorkingHours>),
}

impl MessageAlertChange {
    pub fn apply(self, preferences: &mut MessageAlertPreferences) {
        match self {
            Self::Enabled(enabled) => preferences.enabled = enabled,
            Self::PauseUntil(until) => preferences.paused_until = until,
            Self::WorkingHours(hours) => preferences.working_hours = hours,
        }
    }
}
