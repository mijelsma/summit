#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GifError {
    Disabled,
    PreferencesUnavailable,
    InvalidKey,
    InvalidQuery,
    RateLimited,
    Connection,
    InvalidGif,
    TooLarge,
}
