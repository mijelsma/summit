use std::{future::Future, pin::Pin};

use crate::{
    AuthenticatedAccount, CallRingtone, MessageAlert, MessageAlertChange, MessageAlertPermission,
    MessageAlertPreferences, MessageAlertReadError, MessageAlertScheduleField, NotificationDock,
    PendingNotificationPause, RingtonePlayback, SummitSound,
};

pub type MessageAlertPreferencesRead = Result<MessageAlertPreferences, MessageAlertReadError>;
pub type MessageAlertFuture<T> = Pin<Box<dyn Future<Output = T>>>;

/// Device-local preferences and platform delivery for message alerts.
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
    /// Store the intent before attempting the scheduled preference write.
    fn record_pending_pause(
        &self,
        _account: AuthenticatedAccount,
        _pause: PendingNotificationPause,
    ) -> MessageAlertFuture<bool> {
        Box::pin(async { true })
    }
    fn load_pending_pauses(
        &self,
        _account: AuthenticatedAccount,
    ) -> MessageAlertFuture<Result<Vec<PendingNotificationPause>, MessageAlertReadError>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    /// Remove only records that this caller already observed.
    fn clear_pending_pauses(
        &self,
        _account: AuthenticatedAccount,
        _pauses: Vec<PendingNotificationPause>,
    ) -> MessageAlertFuture<bool> {
        Box::pin(async { true })
    }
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
    fn dock(&self) -> Option<&dyn NotificationDock> {
        None
    }
    /// Submit immediately after the caller applies the device-local policy.
    /// The OS owns delivery after submission. Pass only display-ready data.
    fn show(&self, alert: MessageAlert<'_>);
    /// Begin local playback of a bundled sound and report whether it started.
    fn play_sound(&self, _: SummitSound) -> MessageAlertFuture<bool> {
        Box::pin(async { false })
    }
    /// Starts a looping ringtone. Dropping the lease stops playback immediately.
    fn start_ringtone(&self, _: CallRingtone) -> Option<RingtonePlayback> {
        None
    }

    /// Submit a synthetic test and report whether the platform accepted it.
    fn show_example(&self, alert: MessageAlert<'static>) -> MessageAlertFuture<bool>;
}
