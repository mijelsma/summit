#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PasswordSignInError {
    MissingCredentials,
    InvalidCredentials,
    ConnectionFailed,
    UnsupportedServer,
    Unexpected,
}
