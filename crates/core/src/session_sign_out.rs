use std::{future::Future, pin::Pin};

use crate::{SignOutError, SignOutOutcome};

pub type SignOutFuture =
    Pin<Box<dyn Future<Output = Result<SignOutOutcome, SignOutError>> + 'static>>;

/// Application boundary for ending the active session without deleting its SDK store.
pub trait SessionSignOut {
    fn sign_out(&self) -> SignOutFuture;
}
