#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProfileError {
    AccountUnavailable,
    InvalidCharacters,
    NameTooLong,
    PermissionDenied,
    RequestFailed,
}
