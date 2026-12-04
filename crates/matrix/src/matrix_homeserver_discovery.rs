use matrix_workspace_core::{HomeserverDiscovery, HomeserverDiscoveryFuture};

use crate::probe_homeserver;

#[derive(Clone, Copy, Debug, Default)]
pub struct MatrixHomeserverDiscovery;

impl HomeserverDiscovery for MatrixHomeserverDiscovery {
    fn discover(&self, input: String) -> HomeserverDiscoveryFuture {
        Box::pin(async move { probe_homeserver(&input).await })
    }
}
