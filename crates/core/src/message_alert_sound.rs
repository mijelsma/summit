use crate::SummitSound;

/// The platform sound policy for a private incoming-message notification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageAlertSound {
    #[default]
    Silent,
    SystemDefault,
    Custom(SummitSound),
}
