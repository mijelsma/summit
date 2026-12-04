use crate::VerificationEmoji;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeviceVerificationProgress {
    WaitingForDevice,
    CompareEmoji(Box<[VerificationEmoji; 7]>),
    WaitingForConfirmation,
    Completed,
    Cancelled,
    Expired,
}

impl DeviceVerificationProgress {
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled | Self::Expired)
    }
}
