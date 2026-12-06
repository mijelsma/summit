/// An original, locally bundled Summit notification sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummitSound {
    Signature,
    Pebble,
    Drift,
    Beacon,
}

impl SummitSound {
    pub const ALL: [Self; 4] = [Self::Signature, Self::Pebble, Self::Drift, Self::Beacon];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Signature => "Summit",
            Self::Pebble => "Pebble",
            Self::Drift => "Drift",
            Self::Beacon => "Beacon",
        }
    }

    pub const fn preference_key(self) -> &'static str {
        match self {
            Self::Signature => "summit",
            Self::Pebble => "pebble",
            Self::Drift => "drift",
            Self::Beacon => "beacon",
        }
    }
}
