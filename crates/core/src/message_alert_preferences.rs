use crate::{
    DockAlertPreferences, MessageAlertScope, MessageAlertSound, NotificationSoundEvent,
    WorkingHours,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageAlertPreferences {
    pub enabled: bool,
    pub paused_until: Option<i64>,
    pub working_hours: Option<WorkingHours>,
    pub sound: MessageAlertSound,
    pub sent_sound: MessageAlertSound,
    pub open_conversation_sound: MessageAlertSound,
    pub call_sound: MessageAlertSound,
    pub scope: MessageAlertScope,
    pub show_preview: bool,
    pub mute_sounds: bool,
    pub dock: DockAlertPreferences,
}

impl Default for MessageAlertPreferences {
    fn default() -> Self {
        Self {
            enabled: false,
            paused_until: None,
            working_hours: None,
            sound: NotificationSoundEvent::NewMessage.default_sound(),
            sent_sound: NotificationSoundEvent::MessageSent.default_sound(),
            open_conversation_sound: NotificationSoundEvent::OpenConversation.default_sound(),
            call_sound: NotificationSoundEvent::IncomingCall.default_sound(),
            scope: MessageAlertScope::default(),
            show_preview: false,
            mute_sounds: false,
            dock: DockAlertPreferences::default(),
        }
    }
}

impl MessageAlertPreferences {
    pub fn sound_for(self, event: NotificationSoundEvent) -> MessageAlertSound {
        match event {
            NotificationSoundEvent::NewMessage => self.sound,
            NotificationSoundEvent::MessageSent => self.sent_sound,
            NotificationSoundEvent::OpenConversation => self.open_conversation_sound,
            NotificationSoundEvent::IncomingCall => self.call_sound,
        }
    }

    pub(crate) fn set_sound(&mut self, event: NotificationSoundEvent, sound: MessageAlertSound) {
        match event {
            NotificationSoundEvent::NewMessage => self.sound = sound,
            NotificationSoundEvent::MessageSent => self.sent_sound = sound,
            NotificationSoundEvent::OpenConversation => self.open_conversation_sound = sound,
            NotificationSoundEvent::IncomingCall => self.call_sound = sound,
        }
    }

    pub fn effective_sound(self, event: NotificationSoundEvent) -> MessageAlertSound {
        if self.mute_sounds {
            MessageAlertSound::Silent
        } else {
            self.sound_for(event)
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
