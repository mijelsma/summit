use std::{cell::Cell, path::PathBuf, rc::Rc};

use gpui_kit::{App, AsyncApp, BackgroundExecutor, SystemNotification};
use mac_usernotifications::{AuthorizationStatus, blocking};
use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlertBackend, MessageAlertChange, MessageAlertFuture,
    MessageAlertPermission, MessageAlertPreferencesRead, MessageAlertReadError,
    MessageAlertScheduleField, PRIVATE_MESSAGE_ALERT_TITLE,
};
use matrix_workspace_matrix::account_storage_key;

use crate::{
    message_alert_preferences,
    native_preference_file::{preferences_directory, read_value, write_value},
};

pub(crate) struct MacMessageAlerts {
    app: AsyncApp,
    executor: BackgroundExecutor,
    directory: Option<PathBuf>,
    permission: Rc<Cell<(u64, MessageAlertPermission)>>,
}

impl MacMessageAlerts {
    pub(crate) fn new(cx: &App) -> Self {
        Self {
            app: cx.to_async(),
            executor: cx.background_executor().clone(),
            directory: preferences_directory().map(|directory| directory.join("message-alerts")),
            permission: Rc::new(Cell::new((0, MessageAlertPermission::Requestable))),
        }
    }

    fn query(&self, request: bool) -> MessageAlertFuture<MessageAlertPermission> {
        let (generation, current) = self.permission.get();
        let generation = generation.wrapping_add(1);
        self.permission.set((generation, current));
        let task = self.executor.spawn(async move {
            let current = current_permission();
            if request && current == MessageAlertPermission::Requestable {
                match blocking::request_auth() {
                    Ok(true) => MessageAlertPermission::Granted,
                    Ok(false) => MessageAlertPermission::Blocked,
                    Err(_) => MessageAlertPermission::Unavailable,
                }
            } else {
                current
            }
        });
        let permission = self.permission.clone();
        Box::pin(async move {
            let current = task.await;
            // Opening settings can overlap an earlier permission query.
            if permission.get().0 == generation {
                permission.set((generation, current));
            }
            current
        })
    }
}

impl MessageAlertBackend for MacMessageAlerts {
    fn load_preferences(
        &self,
        account: AuthenticatedAccount,
    ) -> MessageAlertFuture<MessageAlertPreferencesRead> {
        let directory = self.directory.clone();
        Box::pin(self.executor.spawn(async move {
            let directory = directory.ok_or(MessageAlertReadError::Unavailable)?;
            let key = account_storage_key(account.homeserver(), account.user_id());
            message_alert_preferences::load(|suffix| {
                read_value(&directory.join(format!("{key}{suffix}"))).map_err(|error| error.kind())
            })
        }))
    }

    fn save_preference(
        &self,
        account: AuthenticatedAccount,
        change: MessageAlertChange,
    ) -> MessageAlertFuture<bool> {
        let directory = self.directory.clone();
        Box::pin(self.executor.spawn(async move {
            directory.is_some_and(|directory| {
                let key = account_storage_key(account.homeserver(), account.user_id());
                let (suffix, value) = message_alert_preferences::record(change);
                write_value(&directory.join(format!("{key}{suffix}")), &value).is_ok()
            })
        }))
    }

    fn repair_schedule(
        &self,
        account: AuthenticatedAccount,
        field: MessageAlertScheduleField,
    ) -> MessageAlertFuture<bool> {
        let directory = self.directory.clone();
        Box::pin(self.executor.spawn(async move {
            directory.is_some_and(|directory| {
                let key = account_storage_key(account.homeserver(), account.user_id());
                let record = |suffix: &str| directory.join(format!("{key}{suffix}"));
                message_alert_preferences::repair(
                    field,
                    |suffix| read_value(&record(suffix)).map_err(|error| error.kind()),
                    |suffix, value| write_value(&record(suffix), value).is_ok(),
                )
            })
        }))
    }

    fn permission(&self) -> MessageAlertPermission {
        self.permission.get().1
    }

    fn refresh_permission(&self) -> Option<MessageAlertFuture<MessageAlertPermission>> {
        Some(self.query(false))
    }

    fn request_permission(&self) -> MessageAlertFuture<MessageAlertPermission> {
        self.query(true)
    }

    fn show(&self) {
        self.app
            .spawn(async move |app| {
                app.update(|app| {
                    app.show_system_notification(SystemNotification {
                        tag: "matrix-workspace-message".into(),
                        title: PRIVATE_MESSAGE_ALERT_TITLE.into(),
                        body: "".into(),
                        actions: Vec::new(),
                    });
                });
            })
            .detach();
    }
}

fn current_permission() -> MessageAlertPermission {
    if mac_usernotifications::check_bundle().is_err() {
        return MessageAlertPermission::RequiresInstalledApp;
    }
    let Ok(settings) = blocking::get_notification_settings() else {
        return MessageAlertPermission::Unavailable;
    };
    match settings.authorization_status {
        AuthorizationStatus::Authorized
        | AuthorizationStatus::Provisional
        | AuthorizationStatus::Ephemeral => MessageAlertPermission::Granted,
        AuthorizationStatus::NotDetermined => MessageAlertPermission::Requestable,
        AuthorizationStatus::Denied => MessageAlertPermission::Blocked,
        AuthorizationStatus::Unknown => MessageAlertPermission::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unbundled_binary_explains_how_to_enable_alerts_without_prompting() {
        assert_eq!(
            current_permission(),
            MessageAlertPermission::RequiresInstalledApp
        );
    }
}
