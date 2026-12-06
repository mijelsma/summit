use crate::{
    MessageAlertPreferences, MessageAlertScope, MessageAlertSound, NotificationSoundEvent,
    WorkingHours,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAlertChange {
    Enabled(bool),
    PauseUntil { requested_at: i64, deadline: i64 },
    ResumePause(i64),
    WorkingHours(Option<WorkingHours>),
    Sound(NotificationSoundEvent, MessageAlertSound),
    Scope(MessageAlertScope),
    ShowPreview(bool),
    MuteSounds(bool),
    DockBadge(bool),
    DockBounce(bool),
    DockBounceOnce(bool),
}

impl MessageAlertChange {
    /// Returns false if the stored pause conflicts with the requested action.
    pub fn apply(self, preferences: &mut MessageAlertPreferences) -> bool {
        match self {
            Self::Enabled(enabled) => preferences.enabled = enabled,
            Self::PauseUntil {
                requested_at,
                deadline,
            } => {
                if preferences.is_paused_at(requested_at) {
                    return false;
                }
                preferences.paused_until = Some(deadline);
            }
            Self::ResumePause(until) => {
                if preferences.paused_until != Some(until) {
                    return false;
                }
                preferences.paused_until = None;
            }
            Self::WorkingHours(hours) => preferences.working_hours = hours,
            Self::Sound(event, sound) => preferences.set_sound(event, sound),
            Self::Scope(scope) => preferences.scope = scope,
            Self::ShowPreview(show) => preferences.show_preview = show,
            Self::MuteSounds(mute) => preferences.mute_sounds = mute,
            Self::DockBadge(enabled) => preferences.dock.badge = enabled,
            Self::DockBounce(enabled) => preferences.dock.bounce = enabled,
            Self::DockBounceOnce(enabled) => preferences.dock.bounce_once = enabled,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_pause_preserves_an_active_pause_and_can_replace_an_expired_one() {
        let mut preferences = MessageAlertPreferences {
            paused_until: Some(200),
            ..Default::default()
        };
        assert!(
            !MessageAlertChange::PauseUntil {
                requested_at: 199,
                deadline: 250,
            }
            .apply(&mut preferences)
        );
        assert_eq!(preferences.paused_until, Some(200));

        assert!(
            MessageAlertChange::PauseUntil {
                requested_at: 200,
                deadline: 250,
            }
            .apply(&mut preferences)
        );
        assert_eq!(preferences.paused_until, Some(250));
    }
}
