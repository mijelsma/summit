use std::time::Duration;

use matrix_sdk::Error;

use crate::session_refresh::session_was_rejected;

pub(crate) const CACHE_FALLBACK_DEADLINE: Duration = Duration::from_secs(4);

pub(crate) fn homeserver_unavailable(error: &Error) -> bool {
    let Error::Http(error) = error else {
        return false;
    };
    !session_was_rejected(error)
        && error
            .as_client_api_error()
            .is_none_or(|response| response.status_code.is_server_error())
}

pub(crate) fn local_store_unavailable(error: &Error) -> bool {
    matches!(
        error,
        Error::StateStore(_)
            | Error::CryptoStoreError(_)
            | Error::EventCacheStore(_)
            | Error::MediaStore(_)
            | Error::CrossProcessLockError(_)
    ) || matches!(error, Error::Io(error) if error.kind() == std::io::ErrorKind::StorageFull)
}

#[cfg(test)]
mod tests {
    use std::io;

    use matrix_sdk::StoreError;

    use super::*;

    #[test]
    fn a_full_local_store_is_distinct_from_a_network_failure() {
        let error = Error::StateStore(Box::new(StoreError::backend(io::Error::from(
            io::ErrorKind::StorageFull,
        ))));
        assert!(local_store_unavailable(&error));
        assert!(!homeserver_unavailable(&error));
    }
}
