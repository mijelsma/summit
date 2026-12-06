#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PinnedMessageError {
    Unavailable,
    Deleted,
    MissingKeys,
    RequestFailed,
}
