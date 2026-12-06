use crate::{MessageAlertSound, SummitSound};

/// The action a notification or in-app sound accompanies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NotificationSoundEvent {
    NewMessage,
    MessageSent,
    OpenConversation,
    IncomingCall,
}

impl NotificationSoundEvent {
    pub const ALL: [Self; 4] = [
        Self::NewMessage,
        Self::MessageSent,
        Self::OpenConversation,
        Self::IncomingCall,
    ];

    pub fn default_sound(self) -> MessageAlertSound {
        match self {
            Self::NewMessage => MessageAlertSound::default(),
            Self::MessageSent => MessageAlertSound::Silent,
            Self::OpenConversation => MessageAlertSound::Custom(SummitSound::Pebble),
            Self::IncomingCall => MessageAlertSound::SystemDefault,
        }
    }

    pub const fn uses_system_notification(self) -> bool {
        matches!(self, Self::NewMessage | Self::IncomingCall)
    }
}
