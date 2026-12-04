use crate::SsoSignInError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionRestoreError {
    CredentialStoreUnavailable,
    CorruptSession,
    MatrixStoreUnavailable,
    RestoreFailed,
    BrowserSignInFailed(SsoSignInError),
}
