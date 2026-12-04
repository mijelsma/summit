use matrix_workspace_core::{
    HomeserverDiscovery, HomeserverDiscoveryError, HomeserverDiscoveryFuture,
    HomeserverDiscoveryResult,
};

use crate::{HomeserverProbeError, probe_homeserver};

#[derive(Clone, Copy, Debug, Default)]
pub struct MatrixHomeserverDiscovery;

impl HomeserverDiscovery for MatrixHomeserverDiscovery {
    fn discover(&self, input: String) -> HomeserverDiscoveryFuture {
        Box::pin(async move {
            let result = probe_homeserver(&input).await.map_err(map_error)?;
            let mut discovery = HomeserverDiscoveryResult::new(
                result.resolved_homeserver().to_owned(),
                result.supported_versions().to_vec(),
            );
            if let Some(capabilities) = result.sign_in_capabilities() {
                discovery = discovery.with_sign_in_capabilities(capabilities.clone());
            }
            Ok(discovery)
        })
    }
}

fn map_error(error: HomeserverProbeError) -> HomeserverDiscoveryError {
    match error {
        HomeserverProbeError::InvalidInput => HomeserverDiscoveryError::InvalidInput,
        HomeserverProbeError::DiscoveryFailed => HomeserverDiscoveryError::DiscoveryFailed,
        HomeserverProbeError::ConnectionFailed => HomeserverDiscoveryError::ConnectionFailed,
        HomeserverProbeError::UnsupportedServer => HomeserverDiscoveryError::UnsupportedServer,
    }
}
