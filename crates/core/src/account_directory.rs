use std::{future::Future, pin::Pin};

use crate::{AuthenticatedAccount, SessionRestoreError};

pub type SavedAccountsFuture =
    Pin<Box<dyn Future<Output = Result<Vec<AuthenticatedAccount>, SessionRestoreError>>>>;
pub type AccountActivationFuture =
    Pin<Box<dyn Future<Output = Result<AuthenticatedAccount, SessionRestoreError>>>>;

pub trait AccountDirectory {
    fn saved_accounts(&self) -> SavedAccountsFuture;
    fn activate_account(&self, account: AuthenticatedAccount) -> AccountActivationFuture;
}
