use std::{future::Future, pin::Pin};

use crate::{
    AuthenticatedAccount, MessageAlertChange, MessageAlertPermission, MessageAlertPreferences,
    MessageAlertReadError, MessageAlertScheduleField, MessageAlertSound,
};

pub type MessageAlertPreferencesRead = Result<MessageAlertPreferences, MessageAlertReadError>;
pub type MessageAlertFuture<T> = Pin<Box<dyn Future<Output = T>>>;
pub const PRIVATE_MESSAGE_ALERT_TITLE: &str = "New Matrix message";

/// Device-local preference and platform access for private message alerts.
pub trait MessageAlertBackend {
    fn load_preferences(
        &self,
        account: AuthenticatedAccount,
    ) -> MessageAlertFuture<MessageAlertPreferencesRead>;
    /// Browsers read the shared origin store again before showing or changing alerts.
    fn current_preferences(
        &self,
        _account: &AuthenticatedAccount,
        loaded: MessageAlertPreferencesRead,
    ) -> MessageAlertPreferencesRead {
        loaded
    }
    fn save_preference(
        &self,
        account: AuthenticatedAccount,
        change: MessageAlertChange,
    ) -> MessageAlertFuture<bool>;
    fn repair_schedule(
        &self,
        _: AuthenticatedAccount,
        _: MessageAlertScheduleField,
    ) -> MessageAlertFuture<bool> {
        Box::pin(async { false })
    }
    fn permission(&self) -> MessageAlertPermission;
    /// Backends with a cached permission can query it again without prompting.
    fn refresh_permission(&self) -> Option<MessageAlertFuture<MessageAlertPermission>> {
        None
    }
    /// Browsers must start the permission request synchronously from a user action.
    fn request_permission(&self) -> MessageAlertFuture<MessageAlertPermission>;
    /// Submit immediately after the caller applies the device-local policy.
    /// The OS owns delivery after submission. The backend receives no room,
    /// account, sender, or message information.
    fn show(&self, sound: MessageAlertSound);
}
