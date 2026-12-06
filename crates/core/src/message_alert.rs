use crate::MessageAlertSound;

/// The display payload for a platform notification. Message previews have
/// already passed the account's privacy and delivery rules at this boundary.
#[derive(Clone, Copy)]
pub enum MessageAlert<'a> {
    NewMessage {
        sound: MessageAlertSound,
        preview: Option<&'a str>,
    },
    CallInvitation {
        sound: MessageAlertSound,
    },
    Example {
        sound: MessageAlertSound,
        show_preview: bool,
    },
}

impl<'a> MessageAlert<'a> {
    pub fn title(self) -> &'static str {
        match self {
            Self::CallInvitation { .. } => "Incoming Matrix call",
            _ => "New Matrix message",
        }
    }

    pub fn preview(self) -> Option<&'a str> {
        match self {
            Self::NewMessage { preview, .. } => preview,
            Self::CallInvitation { .. } => None,
            Self::Example { show_preview, .. } => show_preview
                .then_some("The updated plan is ready. Could you take a look before tomorrow?"),
        }
    }

    pub fn sound(self) -> MessageAlertSound {
        match self {
            Self::NewMessage { sound, .. }
            | Self::CallInvitation { sound }
            | Self::Example { sound, .. } => sound,
        }
    }
}
