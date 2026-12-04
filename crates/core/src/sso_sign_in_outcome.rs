use crate::{AuthenticatedAccount, SsoSignInError};

/// Revokes a browser handoff if the initiating page remains open.
pub type CancelSsoRedirect = Box<dyn Fn() -> Result<(), SsoSignInError>>;

pub enum SsoSignInOutcome {
    Authenticated(AuthenticatedAccount),
    Redirecting(CancelSsoRedirect),
}
