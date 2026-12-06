use crate::{CallRingtone, NotificationSoundEvent, SummitSound};

/// The sound chosen for a notification or a conversation event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAlertSound {
    Silent,
    SystemDefault,
    Custom(SummitSound),
}

impl MessageAlertSound {
    /// The system-default call choice uses Summit's default cadence because
    /// desktop and browser notification APIs expose no loopable call tone.
    pub fn call_ringtone(self) -> Option<CallRingtone> {
        match self {
            Self::SystemDefault => Some(CallRingtone::DEFAULT),
            Self::Custom(SummitSound::Ringtone(tone)) => Some(tone),
            _ => None,
        }
    }

    pub fn audition(self, event: NotificationSoundEvent) -> Option<SummitSound> {
        match self {
            Self::SystemDefault if event == NotificationSoundEvent::IncomingCall => {
                self.call_ringtone().map(SummitSound::Ringtone)
            }
            _ => self.custom(),
        }
    }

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
