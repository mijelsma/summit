#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SessionPersistenceError {
    Unavailable,
    Corrupt,
    StoreInUse,
}
