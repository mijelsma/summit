use zeroize::Zeroizing;

use crate::session_persistence_error::SessionPersistenceError;

pub(crate) const LEGACY_SESSION_KEY: &str = "session.v1";
pub(crate) const SESSION_INDEX_KEY: &str = "sessions.v1";

pub(crate) trait SessionCredentialStorage {
    fn read(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>, SessionPersistenceError>;
    fn write(&self, key: &str, bytes: &[u8]) -> Result<(), SessionPersistenceError>;
    fn delete(&self, key: &str) -> Result<(), SessionPersistenceError>;
}
