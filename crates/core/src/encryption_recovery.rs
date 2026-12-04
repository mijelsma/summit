use std::{future::Future, pin::Pin};

use crate::{
    AuthenticatedAccount, HistoryRecoveryError, HistoryRecoveryOutcome, HistoryRecoveryRequest,
};

pub type HistoryRecoveryFuture =
    Pin<Box<dyn Future<Output = Result<HistoryRecoveryOutcome, HistoryRecoveryError>>>>;

/// Restores keys from the active account's existing Matrix backup.
pub trait EncryptionRecovery {
    fn recover_account_history(
        &self,
        account: AuthenticatedAccount,
        request: HistoryRecoveryRequest,
    ) -> HistoryRecoveryFuture;
}
