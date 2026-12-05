use crate::MessageAlertSound;

/// The display payload for a platform notification. Message previews have
/// already passed the account's privacy and delivery rules at this boundary.
#[derive(Clone, Copy)]
pub enum MessageAlert<'a> {
    NewMessage {
        sound: MessageAlertSound,
        preview: Option<&'a str>,
    },
    Example {
        sound: MessageAlertSound,
        show_preview: bool,
    },
}

impl<'a> MessageAlert<'a> {
    pub fn title(self) -> &'static str {
        match self {
            Self::NewMessage { .. } => "New Matrix message",
            Self::Example { .. } => "Summit test notification",
        }
    }

    pub fn preview(self) -> Option<&'a str> {
        match self {
            Self::NewMessage { preview, .. } => preview,
            Self::Example { show_preview, .. } => {
                show_preview.then_some("Your notification previews look like this.")
            }
        }
    }

    pub fn sound(self) -> MessageAlertSound {
        match self {
            Self::NewMessage { sound, .. } | Self::Example { sound, .. } => sound,
        }
    }
}
