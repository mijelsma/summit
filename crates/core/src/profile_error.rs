#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProfileError {
    AccountUnavailable,
    CachedPictureUnavailable,
    InvalidCharacters,
    NameTooLong,
    PermissionDenied,
    RequestFailed,
}
