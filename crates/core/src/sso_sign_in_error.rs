#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SsoSignInError {
    BrowserUnavailable,
    CallbackUnavailable,
    InvalidCallback,
    TimedOut,
    SignInFailed,
    SessionUnavailable,
}
