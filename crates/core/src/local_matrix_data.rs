use std::{future::Future, pin::Pin};

use crate::{AuthenticatedAccount, LocalMatrixDataError, RetainedMatrixAccount};

pub type RetainedMatrixAccountsFuture =
    Pin<Box<dyn Future<Output = Result<Vec<RetainedMatrixAccount>, LocalMatrixDataError>>>>;
pub type LocalMatrixDataFuture = Pin<Box<dyn Future<Output = Result<(), LocalMatrixDataError>>>>;

/// Manages the encrypted Matrix SDK data retained on this device.
///
/// Implementations must resolve a previously validated store identity. Callers
/// never provide a filesystem path or browser database name.
pub trait LocalMatrixData {
    fn retained_accounts(&self) -> RetainedMatrixAccountsFuture;
    fn remove(&self, account: RetainedMatrixAccount) -> LocalMatrixDataFuture;
    /// Clear cached room events for this active account and preserve its session.
    fn clear_cached_messages(&self, account: AuthenticatedAccount) -> LocalMatrixDataFuture;
}
