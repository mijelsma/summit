use std::{future::Future, pin::Pin};

use crate::{AuthenticatedAccount, PasswordSignInError, PasswordSignInRequest};

pub type PasswordSignInFuture =
    Pin<Box<dyn Future<Output = Result<AuthenticatedAccount, PasswordSignInError>> + 'static>>;

/// Application boundary for Matrix password authentication.
///
/// Implementations retain the authenticated protocol client, while callers only
/// receive non-secret account identity needed to advance application state.
pub trait PasswordAuthenticator {
    fn authenticate(&self, request: PasswordSignInRequest) -> PasswordSignInFuture;
}
