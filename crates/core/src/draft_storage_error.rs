#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DraftStorageError {
    Unavailable,
    Corrupt,
    TooLarge,
}
