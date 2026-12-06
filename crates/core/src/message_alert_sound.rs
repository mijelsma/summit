use crate::SummitSound;

/// The sound chosen for a notification or a conversation event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAlertSound {
    Silent,
    SystemDefault,
    Custom(SummitSound),
}

impl MessageAlertSound {
    pub fn custom(self) -> Option<SummitSound> {
        match self {
            Self::Custom(sound) => Some(sound),
            _ => None,
        }
    }
}

impl Default for MessageAlertSound {
    fn default() -> Self {
        Self::Custom(SummitSound::Beacon)
    }
}
