#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalMatrixDataError {
    AccountUnavailable,
    ActiveSession,
    CorruptRecord,
    StorageUnavailable,
}
