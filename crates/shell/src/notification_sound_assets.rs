use matrix_workspace_core::{CallRingtone, SummitSound};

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
            SummitSound::Bloom => wav!("summit-bloom.wav"),
            SummitSound::Cascade => wav!("summit-cascade.wav"),
            SummitSound::Echo => wav!("summit-echo.wav"),
            SummitSound::Flint => wav!("summit-flint.wav"),
            SummitSound::Glide => wav!("summit-glide.wav"),
            SummitSound::Halo => wav!("summit-halo.wav"),
            SummitSound::Orbit => wav!("summit-orbit.wav"),
            SummitSound::Spark => wav!("summit-spark.wav"),
            SummitSound::Ringtone(ringtone) => match ringtone {
                CallRingtone::Summit => wav!("summit-ring-summit.wav"),
                CallRingtone::Switchboard => wav!("summit-ring-switchboard.wav"),
                CallRingtone::Bell => wav!("summit-ring-bell.wav"),
                CallRingtone::Relay => wav!("summit-ring-relay.wav"),
                CallRingtone::Horizon => wav!("summit-ring-horizon.wav"),
                CallRingtone::Interval => wav!("summit-ring-interval.wav"),
                CallRingtone::Doubletap => wav!("summit-ring-double-tap.wav"),
                CallRingtone::Aurora => wav!("summit-ring-aurora.wav"),
                CallRingtone::Signal => wav!("summit-ring-signal.wav"),
                CallRingtone::Lookout => wav!("summit-ring-lookout.wav"),
            },
        }
    }
}
