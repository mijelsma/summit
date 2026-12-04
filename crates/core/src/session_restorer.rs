use std::{future::Future, pin::Pin};

use crate::{AuthenticatedAccount, SessionRestoreError};

pub type SessionRestoreFuture = Pin<
    Box<dyn Future<Output = Result<Option<AuthenticatedAccount>, SessionRestoreError>> + 'static>,
>;

/// Application boundary for restoring the most recent authenticated account.
pub trait SessionRestorer {
    fn restore(&self) -> SessionRestoreFuture;
}
