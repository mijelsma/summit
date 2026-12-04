use std::{future::Future, pin::Pin};

use crate::{SsoSignInError, SsoSignInOutcome};

pub type SsoSignInFuture = Pin<Box<dyn Future<Output = Result<SsoSignInOutcome, SsoSignInError>>>>;

/// Signs in through the identity provider advertised by a Matrix homeserver.
pub trait SsoAuthenticator {
    fn authenticate_sso(&self, homeserver: String, provider_id: Option<String>) -> SsoSignInFuture;
}
