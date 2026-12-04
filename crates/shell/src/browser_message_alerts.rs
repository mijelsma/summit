use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlertBackend, MessageAlertFuture, MessageAlertPermission,
    MessageAlertPreferences, PRIVATE_MESSAGE_ALERT_TITLE,
};
use matrix_workspace_matrix::account_storage_key;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Notification, NotificationPermission};

use crate::browser_storage::local_storage;

pub(crate) struct BrowserMessageAlerts;

impl MessageAlertBackend for BrowserMessageAlerts {
    fn load_preferences(
        &self,
        account: AuthenticatedAccount,
    ) -> MessageAlertFuture<Option<MessageAlertPreferences>> {
        Box::pin(async move {
            let value = local_storage()?.get_item(&preference_key(&account)).ok()?;
            crate::message_alert_preferences::decode(value.as_deref())
        })
    }

    fn save_preferences(
        &self,
        account: AuthenticatedAccount,
        preferences: MessageAlertPreferences,
    ) -> MessageAlertFuture<bool> {
        Box::pin(async move {
            local_storage().is_some_and(|storage| {
                let key = preference_key(&account);
                if preferences == MessageAlertPreferences::default() {
                    storage.remove_item(&key).is_ok()
                } else {
                    storage
                        .set_item(&key, &crate::message_alert_preferences::encode(preferences))
                        .is_ok()
                }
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

fn preference_key(account: &AuthenticatedAccount) -> String {
    format!(
        "matrix-workspace-client.message-alerts.v1.{}",
        account_storage_key(account.homeserver(), account.user_id()),
    )
}
