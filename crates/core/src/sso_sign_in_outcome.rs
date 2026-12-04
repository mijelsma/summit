use crate::AuthenticatedAccount;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SsoSignInOutcome {
    Authenticated(AuthenticatedAccount),
    Redirecting,
}
