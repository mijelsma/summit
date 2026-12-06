use crate::CallRingtone;

/// An original, locally bundled Summit notification sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummitSound {
    Signature,
    Pebble,
    Drift,
    Beacon,
    Bloom,
    Cascade,
    Echo,
    Flint,
    Glide,
    Halo,
    Orbit,
    Spark,
    Ringtone(CallRingtone),
}

impl SummitSound {
    pub const ALL: [Self; 12] = [
        Self::Beacon,
        Self::Signature,
        Self::Pebble,
        Self::Drift,
        Self::Bloom,
        Self::Cascade,
        Self::Echo,
        Self::Flint,
        Self::Glide,
        Self::Halo,
        Self::Orbit,
        Self::Spark,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Signature => "Rise",
            Self::Pebble => "Pebble",
            Self::Drift => "Drift",
            Self::Beacon => "Summit",
            Self::Bloom => "Bloom",
            Self::Cascade => "Cascade",
            Self::Echo => "Echo",
            Self::Flint => "Flint",
            Self::Glide => "Glide",
            Self::Halo => "Halo",
            Self::Orbit => "Orbit",
            Self::Spark => "Spark",
            Self::Ringtone(ringtone) => ringtone.name(),
        }
    }

    pub const fn preference_key(self) -> &'static str {
        match self {
            Self::Signature => "summit",
            Self::Pebble => "pebble",
            Self::Drift => "drift",
            Self::Beacon => "beacon",
            Self::Bloom => "bloom",
            Self::Cascade => "cascade",
            Self::Echo => "echo",
            Self::Flint => "flint",
            Self::Glide => "glide",
            Self::Halo => "halo",
            Self::Orbit => "orbit",
            Self::Spark => "spark",
            Self::Ringtone(ringtone) => ringtone.preference_key(),
        }
    }
}
