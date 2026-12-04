use std::{error::Error, fmt};

/// A safe, user-facing category for homeserver discovery failures.
///
/// Request errors may contain the supplied URL. Keep the categories free of
/// request details so the display text cannot echo accidental URL credentials.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HomeserverDiscoveryError {
    InvalidInput,
    DiscoveryFailed,
    ConnectionFailed,
    UnsupportedServer,
}

impl fmt::Display for HomeserverDiscoveryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidInput => "enter a valid Matrix server name or HTTPS homeserver URL",
            Self::DiscoveryFailed => "the Matrix homeserver could not be discovered",
            Self::ConnectionFailed => "the Matrix homeserver could not be reached",
            Self::UnsupportedServer => "the server did not return valid Matrix protocol versions",
        })
    }
}

impl Error for HomeserverDiscoveryError {}
