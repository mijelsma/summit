use crate::{MessageAlertPreferences, WorkingHours};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAlertChange {
    Enabled(bool),
    PauseUntil(i64),
    ResumePause(i64),
    WorkingHours(Option<WorkingHours>),
}

impl MessageAlertChange {
    /// Returns false if the pause being resumed was replaced before this change.
    pub fn apply(self, preferences: &mut MessageAlertPreferences) -> bool {
        match self {
            Self::Enabled(enabled) => preferences.enabled = enabled,
            Self::PauseUntil(until) => preferences.paused_until = Some(until),
            Self::ResumePause(until) => {
                if preferences.paused_until != Some(until) {
                    return false;
                }
                preferences.paused_until = None;
            }
            Self::WorkingHours(hours) => preferences.working_hours = hours,
        }
        true
    }
}
