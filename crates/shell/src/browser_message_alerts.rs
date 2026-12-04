use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlertBackend, MessageAlertChange, MessageAlertFuture,
    MessageAlertPermission, MessageAlertPreferences, PRIVATE_MESSAGE_ALERT_TITLE,
};
use matrix_workspace_matrix::account_storage_key;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Notification, NotificationPermission};

use crate::{browser_storage::local_storage, message_alert_preferences};

pub(crate) struct BrowserMessageAlerts;

impl MessageAlertBackend for BrowserMessageAlerts {
    fn load_preferences(
        &self,
        account: AuthenticatedAccount,
    ) -> MessageAlertFuture<Option<MessageAlertPreferences>> {
        Box::pin(async move { read_preferences(&account) })
    }

    fn current_preferences(
        &self,
        account: &AuthenticatedAccount,
        _: MessageAlertPreferences,
    ) -> Option<MessageAlertPreferences> {
        read_preferences(account)
    }

    fn save_preference(
        &self,
        account: AuthenticatedAccount,
        change: MessageAlertChange,
    ) -> MessageAlertFuture<bool> {
        Box::pin(async move {
            local_storage().is_some_and(|storage| {
                let (suffix, value) = message_alert_preferences::record(change);
                storage
                    .set_item(&preference_key(&account, suffix), &value)
                    .is_ok()
            })
        })
    }

    fn permission(&self) -> MessageAlertPermission {
        let Some(window) = web_sys::window() else {
            return MessageAlertPermission::Unavailable;
        };
        if !window.is_secure_context()
            || !js_sys::Reflect::has(window.as_ref(), &JsValue::from_str("Notification"))
                .unwrap_or(false)
        {
            return MessageAlertPermission::Unavailable;
        }
        match Notification::permission() {
            NotificationPermission::Default => MessageAlertPermission::Requestable,
            NotificationPermission::Granted => MessageAlertPermission::Granted,
            NotificationPermission::Denied => MessageAlertPermission::Blocked,
            _ => MessageAlertPermission::Unavailable,
        }
    }

    fn request_permission(&self) -> MessageAlertFuture<MessageAlertPermission> {
        let state = self.permission();
        if state != MessageAlertPermission::Requestable {
            return Box::pin(async move { state });
        }
        let request = Notification::request_permission();
        Box::pin(async move {
            if let Ok(request) = request {
                let _ = JsFuture::from(request).await;
            }
            Self.permission()
        })
    }

    fn show(&self) {
        if self.permission() == MessageAlertPermission::Granted {
            let _ = Notification::new(PRIVATE_MESSAGE_ALERT_TITLE);
        }
    }
}

fn read_preferences(account: &AuthenticatedAccount) -> Option<MessageAlertPreferences> {
    let storage = local_storage()?;
    message_alert_preferences::load(|suffix| {
        storage.get_item(&preference_key(account, suffix)).ok()
    })
}

fn preference_key(account: &AuthenticatedAccount, suffix: &str) -> String {
    format!(
        "matrix-workspace-client.message-alerts.v1.{}{suffix}",
        account_storage_key(account.homeserver(), account.user_id()),
    )
}
