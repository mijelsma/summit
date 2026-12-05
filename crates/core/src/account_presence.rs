use std::{future::Future, pin::Pin};

use crate::{AuthenticatedAccount, PresenceError, PresenceSnapshot};

pub type AccountPresenceFuture =
    Pin<Box<dyn Future<Output = Result<PresenceSnapshot, PresenceError>>>>;

pub trait AccountPresence {
    fn load_presence(&self, account: AuthenticatedAccount) -> AccountPresenceFuture;
}
