use std::{future::Future, pin::Pin};

use crate::{AuthenticatedAccount, RoomNotificationError, RoomNotificationMode};

pub type RoomNotificationFuture =
    Pin<Box<dyn Future<Output = Result<RoomNotificationMode, RoomNotificationError>>>>;

/// Reads and changes the active Matrix account's rules, not device delivery preferences.
pub trait RoomNotificationRules {
    fn room_notification_mode(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
    ) -> RoomNotificationFuture;

    fn set_room_notification_mode(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        mode: RoomNotificationMode,
    ) -> RoomNotificationFuture;
}
