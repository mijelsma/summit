use matrix_workspace_core::{HomeserverDiscoveryError, HomeserverDiscoveryResult};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum HomeserverConnectionState {
    Idle,
    Checking,
    Available(HomeserverDiscoveryResult),
    Failed(HomeserverDiscoveryError),
}

impl From<Result<HomeserverDiscoveryResult, HomeserverDiscoveryError>>
    for HomeserverConnectionState
{
    fn from(result: Result<HomeserverDiscoveryResult, HomeserverDiscoveryError>) -> Self {
        match result {
            Ok(result) => Self::Available(result),
            Err(error) => Self::Failed(error),
        }
    }
}
