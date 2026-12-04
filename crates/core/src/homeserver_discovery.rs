use std::{future::Future, pin::Pin};

use crate::{HomeserverDiscoveryError, HomeserverDiscoveryResult};

pub type HomeserverDiscoveryFuture = Pin<
    Box<dyn Future<Output = Result<HomeserverDiscoveryResult, HomeserverDiscoveryError>> + 'static>,
>;

/// Application boundary for credential-free Matrix homeserver discovery.
pub trait HomeserverDiscovery {
    fn discover(&self, input: String) -> HomeserverDiscoveryFuture;
}
