use std::{future::Future, pin::Pin};

use crate::{SignInAttempt, SsoSignInError, SsoSignInOutcome};

pub type SsoSignInFuture = Pin<Box<dyn Future<Output = Result<SsoSignInOutcome, SsoSignInError>>>>;

/// Signs in through the identity provider advertised by a Matrix homeserver.
///
/// Claim the attempt before saving a session or redirecting the application's
/// own browser page.
pub trait SsoAuthenticator {
    fn authenticate_sso(
        &self,
        homeserver: String,
        provider_id: Option<String>,
        attempt: SignInAttempt,
    ) -> SsoSignInFuture;
}
