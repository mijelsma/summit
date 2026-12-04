#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HomeserverDiscoveryError {
    InvalidInput,
    DiscoveryFailed,
    ConnectionFailed,
    UnsupportedServer,
}
