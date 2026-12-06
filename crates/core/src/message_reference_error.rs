#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageReferenceError {
    Unavailable,
    Deleted,
    MissingKeys,
    RequestFailed,
}
