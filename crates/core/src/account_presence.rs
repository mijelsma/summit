use std::{future::Future, pin::Pin};

use crate::{AuthenticatedAccount, PresenceError, PresenceSnapshot, PresenceUpdate};

pub type AccountPresenceFuture =
    Pin<Box<dyn Future<Output = Result<PresenceSnapshot, PresenceError>>>>;
pub type SavePresenceFuture = Pin<Box<dyn Future<Output = Result<(), PresenceError>>>>;

pub trait AccountPresence {
    fn load_presence(&self, account: AuthenticatedAccount) -> AccountPresenceFuture;

    fn save_presence(
        &self,
        account: AuthenticatedAccount,
        update: PresenceUpdate,
    ) -> SavePresenceFuture;
}
