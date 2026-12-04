use std::{future::Future, pin::Pin};

use crate::{AuthenticatedAccount, MessageAlertPermission};

pub type MessageAlertFuture<T> = Pin<Box<dyn Future<Output = T>>>;
pub const PRIVATE_MESSAGE_ALERT_TITLE: &str = "New Matrix message";

/// Device-local preference and platform access for private message alerts.
pub trait MessageAlertBackend {
    fn load_enabled(&self, account: AuthenticatedAccount) -> MessageAlertFuture<Option<bool>>;
    fn save_enabled(
        &self,
        account: AuthenticatedAccount,
        enabled: bool,
    ) -> MessageAlertFuture<bool>;
    fn permission(&self) -> MessageAlertPermission;
    fn refresh_permission(&self) -> MessageAlertFuture<MessageAlertPermission> {
        let current = self.permission();
        Box::pin(async move { current })
    }
    /// Browsers must start the permission request synchronously from a user action.
    fn request_permission(&self) -> MessageAlertFuture<MessageAlertPermission>;
    /// The backend receives no room, account, sender, or message information.
    fn show(&self);
}
