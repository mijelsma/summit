use matrix_sdk::{
    notification_settings::{IsEncrypted, IsOneToOne, RoomNotificationMode as SdkMode},
    ruma::push::RuleKind,
};
use matrix_workspace_core::{
    AuthenticatedAccount, RoomNotificationError as Error, RoomNotificationFuture,
    RoomNotificationMode as Mode, RoomNotificationRules,
};

use crate::{room_directory::joined_room, sdk_operation::run_sdk_operation};

use super::{MatrixAccountSession, select_active_client};

impl RoomNotificationRules for MatrixAccountSession {
    fn room_notification_mode(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
    ) -> RoomNotificationFuture {
        self.edit_room_notification_rule(account, room_id, None)
    }

    fn set_room_notification_mode(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        mode: Mode,
    ) -> RoomNotificationFuture {
        self.edit_room_notification_rule(account, room_id, Some(mode))
    }
}

impl MatrixAccountSession {
    fn edit_room_notification_rule(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        mode: Option<Mode>,
    ) -> RoomNotificationFuture {
        let active = self.authenticated_client.clone();
        let operation = async move {
            let (client, settings) = select_active_client(&active, &account, |active| {
                (
                    active.client().clone(),
                    active.notification_settings.clone(),
                )
            })
            .ok_or(Error::SessionChanged)?;
            let room = joined_room(&client, &room_id).ok_or(Error::ConversationUnavailable)?;
            // Keep the SDK's rules for the lifetime of this client. Recreating
            // settings on every edit can miss our last write before sync and
            // leave an obsolete override on the homeserver.
            let settings = settings
                .get_or_init(|| client.notification_settings())
                .await;
            if let Some(mode) = mode {
                // Ruma inserts custom overrides after the default master
                // rule. A malformed rule set without defaults can panic.
                if mode == Mode::Mute
                    && settings
                        .is_push_rule_enabled(RuleKind::Override, ".m.rule.master")
                        .await
                        .is_err()
                {
                    return Err(Error::SaveFailed);
                }
                let sdk_mode = match mode {
                    Mode::AllMessages => SdkMode::AllMessages,
                    Mode::MentionsOnly => SdkMode::MentionsAndKeywordsOnly,
                    Mode::Mute => SdkMode::Mute,
                };
                settings
                    .set_room_notification_mode(room.room_id(), sdk_mode)
                    .await
                    .map_err(|_| Error::SaveFailed)?;
                return Ok(mode);
            }
            let sdk_mode = match settings
                .get_user_defined_room_notification_mode(room.room_id())
                .await
            {
                Some(mode) => mode,
                None => {
                    let encrypted = room
                        .latest_encryption_state()
                        .await
                        .map_err(|_| Error::ReadFailed)?
                        .is_encrypted();
                    settings
                        .get_default_room_notification_mode(
                            IsEncrypted::from(encrypted),
                            IsOneToOne::from(room.active_members_count() == 2),
                        )
                        .await
                }
            };
            Ok(match sdk_mode {
                SdkMode::AllMessages => Mode::AllMessages,
                SdkMode::MentionsAndKeywordsOnly => Mode::MentionsOnly,
                SdkMode::Mute => Mode::Mute,
            })
        };
        run_sdk_operation(
            operation,
            if mode.is_some() {
                Error::SaveFailed
            } else {
                Error::ReadFailed
            },
        )
    }
}
