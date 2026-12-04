use matrix_workspace_core::{
    AuthenticatedAccount, PasswordSignInError, SessionRestoreError, SignOutError, SignOutOutcome,
    SsoSignInError,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum AccountSessionState {
    Idle,
    Restoring,
    SigningIn,
    SigningInWithSso,
    SigningOut,
    Authenticated(AuthenticatedAccount),
    SignedOut(SignOutOutcome),
    SignOutFailed(AuthenticatedAccount, SignOutError),
    PasswordFailed(PasswordSignInError),
    SsoFailed(SsoSignInError),
    RestoreFailed(SessionRestoreError),
}
