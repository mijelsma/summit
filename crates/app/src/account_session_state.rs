use matrix_workspace_core::{
    AuthenticatedAccount, PasswordSignInError, SessionRestoreError, SignOutError, SignOutOutcome,
    SsoSignInError,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum AccountSessionState {
    Idle,
    Restoring,
    PasswordSelected,
    SigningIn,
    SigningInWithSso,
    SsoRedirectCancellationFailed,
    SigningOut,
    Authenticated(AuthenticatedAccount),
    SignedOut(SignOutOutcome),
    SignOutFailed(AuthenticatedAccount, SignOutError),
    PasswordFailed(PasswordSignInError),
    SsoFailed(SsoSignInError),
    RestoreFailed(SessionRestoreError),
}

impl AccountSessionState {
    pub(crate) fn has_pending_sso(&self) -> bool {
        matches!(
            self,
            Self::SigningInWithSso | Self::SsoRedirectCancellationFailed
        )
    }
}
