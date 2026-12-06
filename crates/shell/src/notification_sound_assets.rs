use matrix_workspace_core::SummitSound;

pub(crate) struct NotificationSoundAsset {
    #[cfg(target_os = "macos")]
    pub filename: &'static str,
    pub bytes: &'static [u8],
}

impl NotificationSoundAsset {
    pub(crate) fn for_sound(sound: SummitSound) -> Self {
        macro_rules! wav {
            ($file:literal) => {
                Self {
                    #[cfg(target_os = "macos")]
                    filename: $file,
                    bytes: include_bytes!(concat!("../assets/notification-sounds/", $file)),
                }
            };
        }

        match sound {
            SummitSound::Signature => wav!("summit-summit.wav"),
            SummitSound::Pebble => wav!("summit-pebble.wav"),
            SummitSound::Drift => wav!("summit-drift.wav"),
            SummitSound::Beacon => wav!("summit-beacon.wav"),
        }
    }
}
