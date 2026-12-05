use crate::{DockAlertPreferences, MessageAlertScope, MessageAlertSound, WorkingHours};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MessageAlertPreferences {
    pub enabled: bool,
    pub paused_until: Option<i64>,
    pub working_hours: Option<WorkingHours>,
    pub sound: MessageAlertSound,
    pub scope: MessageAlertScope,
    pub show_preview: bool,
    pub mute_sounds: bool,
    pub dock: DockAlertPreferences,
}

impl MessageAlertPreferences {
    pub fn effective_sound(self) -> MessageAlertSound {
        if self.mute_sounds {
            MessageAlertSound::Silent
        } else {
            self.sound
        }
    }

    pub fn is_paused_at(self, unix_seconds: i64) -> bool {
        self.paused_until.is_some_and(|until| until > unix_seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_ends_at_its_deadline() {
        let preferences = MessageAlertPreferences {
            enabled: true,
            paused_until: Some(50),
            ..Default::default()
        };
        assert!(preferences.is_paused_at(49));
        assert!(!preferences.is_paused_at(50));
        assert!(!MessageAlertPreferences::default().is_paused_at(0));
    }
}
