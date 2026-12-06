use crate::SummitSound;

/// The platform sound policy for a private incoming-message notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAlertSound {
    Silent,
    SystemDefault,
    Custom(SummitSound),
}

impl Default for MessageAlertSound {
    fn default() -> Self {
        Self::Custom(SummitSound::Beacon)
    }
}
