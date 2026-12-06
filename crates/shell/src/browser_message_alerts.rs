use std::cell::RefCell;

use matrix_workspace_matrix::BrowserStorageLocks;

use matrix_workspace_core::{
    AuthenticatedAccount, CallRingtone, MessageAlert, MessageAlertBackend, MessageAlertChange,
    MessageAlertFuture, MessageAlertPermission, MessageAlertPreferencesRead, MessageAlertReadError,
    MessageAlertScheduleField, MessageAlertSound, PendingNotificationPause, RingtonePlayback,
    SummitSound,
};
use matrix_workspace_matrix::account_storage_key;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Notification, NotificationOptions, NotificationPermission};

use crate::{
    browser_notification_audio::BrowserNotificationAudio, browser_storage::local_storage,
    message_alert_preferences, pending_notification_pauses,
};

#[derive(Default)]
pub(crate) struct BrowserMessageAlerts {
    audio: RefCell<Option<BrowserNotificationAudio>>,
}

impl BrowserMessageAlerts {
    fn notify(&self, alert: MessageAlert<'_>) -> bool {
        if self.permission() != MessageAlertPermission::Granted {
            return false;
        }
        let options = NotificationOptions::new();
        if alert.sound() != MessageAlertSound::SystemDefault {
            options.set_silent(Some(true));
        }
        if let Some(preview) = alert.preview() {
            options.set_body(preview);
        }
        if Notification::new_with_options(alert.title(), &options).is_err() {
            return false;
        }
        if let MessageAlertSound::Custom(sound) = alert.sound() {
            // Start immediately while an example click can still authorize audio.
            let playback = self.play_sound(sound);
            spawn_local(async move {
                playback.await;
            });
        }
        true
    }
}

impl MessageAlertBackend for BrowserMessageAlerts {
    fn load_preferences(
        &self,
        account: AuthenticatedAccount,
    ) -> MessageAlertFuture<MessageAlertPreferencesRead> {
        Box::pin(async move { read_preferences(&account) })
    }

    fn current_preferences(
        &self,
        account: &AuthenticatedAccount,
        _: MessageAlertPreferencesRead,
    ) -> MessageAlertPreferencesRead {
        read_preferences(account)
    }

    fn save_preference(
        &self,
        account: AuthenticatedAccount,
        change: MessageAlertChange,
    ) -> MessageAlertFuture<bool> {
        Box::pin(async move {
            let key = preference_key(&account, "");
            let save = move || {
                local_storage().is_some_and(|storage| {
                    message_alert_preferences::save(
                        change,
                        |suffix| read_record(&storage, &account, suffix),
                        |suffix, value| {
                            storage
                                .set_item(&preference_key(&account, suffix), value)
                                .is_ok()
                        },
                    )
                })
            };
            if !change.changes_schedule() {
                return save();
            }
            // Validate and write schedules under the same cross-tab lock.
            let Some(locks) = BrowserStorageLocks::available() else {
                return false;
            };
            locks.write(&key, save).await.unwrap_or(false)
        })
    }

    fn record_pending_pause(
        &self,
        account: AuthenticatedAccount,
        pause: PendingNotificationPause,
    ) -> MessageAlertFuture<bool> {
        Box::pin(async move {
            let key = pending_pause_prefix(&account) + pause.id();
            local_storage().is_some_and(|storage| {
                storage
                    .set_item(&key, &pending_notification_pauses::encode(&pause))
                    .is_ok()
            })
        })
    }

    fn load_pending_pauses(
        &self,
        account: AuthenticatedAccount,
    ) -> MessageAlertFuture<Result<Vec<PendingNotificationPause>, MessageAlertReadError>> {
        Box::pin(async move {
            let storage = local_storage().ok_or(MessageAlertReadError::Unavailable)?;
            let prefix = pending_pause_prefix(&account);
            // Capture the keys before reading records. A removal in another
            // tab must not shift the indices under this traversal.
            let keys = js_sys::Object::keys(storage.as_ref());
            let mut pauses = Vec::new();
            for key in keys.iter().filter_map(|key| key.as_string()) {
                let Some(id) = key.strip_prefix(&prefix) else {
                    continue;
                };
                if let Some(value) = storage
                    .get_item(&key)
                    .map_err(|_| MessageAlertReadError::Unavailable)?
                {
                    pauses.push(
                        pending_notification_pauses::decode(id, &value)
                            .ok_or(MessageAlertReadError::Unavailable)?,
                    );
                }
            }
            Ok(pauses)
        })
    }

    fn clear_pending_pauses(
        &self,
        account: AuthenticatedAccount,
        pauses: Vec<PendingNotificationPause>,
    ) -> MessageAlertFuture<bool> {
        Box::pin(async move {
            let prefix = pending_pause_prefix(&account);
            local_storage().is_some_and(|storage| {
                pauses.into_iter().all(|pause| {
                    storage
                        .remove_item(&format!("{prefix}{}", pause.id()))
                        .is_ok()
                })
            })
        })
    }

    fn repair_schedule(
        &self,
        account: AuthenticatedAccount,
        field: MessageAlertScheduleField,
    ) -> MessageAlertFuture<bool> {
        Box::pin(async move {
            let Some(locks) = BrowserStorageLocks::available() else {
                return false;
            };
            let key = preference_key(&account, "");
            locks
                .write(&key, move || {
                    local_storage().is_some_and(|storage| {
                        message_alert_preferences::repair(
                            field,
                            |suffix| read_record(&storage, &account, suffix),
                            |suffix, value| {
                                storage
                                    .set_item(&preference_key(&account, suffix), value)
                                    .is_ok()
                            },
                        )
                    })
                })
                .await
                .unwrap_or(false)
        })
    }

    fn permission(&self) -> MessageAlertPermission {
        browser_permission()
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
            browser_permission()
        })
    }

    fn show(&self, alert: MessageAlert<'_>) {
        self.notify(alert);
    }

    fn show_example(&self, alert: MessageAlert<'static>) -> MessageAlertFuture<bool> {
        let submitted = self.notify(alert);
        Box::pin(async move { submitted })
    }

    fn play_sound(&self, sound: SummitSound) -> MessageAlertFuture<bool> {
        let mut current = self.audio.borrow_mut();
        if current.as_ref().is_none_or(|audio| audio.sound() != sound) {
            *current = BrowserNotificationAudio::new(sound).ok();
        }
        let start = current.as_ref().and_then(|audio| audio.play(false).ok());
        Box::pin(async move {
            match start {
                Some(start) => JsFuture::from(start).await.is_ok(),
                None => false,
            }
        })
    }

    fn start_ringtone(&self, tone: CallRingtone) -> Option<RingtonePlayback> {
        let ringtone = BrowserNotificationAudio::new(SummitSound::Ringtone(tone)).ok()?;
        let started = ringtone.play(true).ok()?;
        spawn_local(async move {
            // Browsers can refuse playback until the user interacts with Summit.
            let _ = JsFuture::from(started).await;
        });
        Some(RingtonePlayback::new(move || drop(ringtone)))
    }
}

fn browser_permission() -> MessageAlertPermission {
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

fn read_preferences(account: &AuthenticatedAccount) -> MessageAlertPreferencesRead {
    let storage = local_storage().ok_or(MessageAlertReadError::Unavailable)?;
    message_alert_preferences::load(|suffix| read_record(&storage, account, suffix))
}

fn read_record(
    storage: &web_sys::Storage,
    account: &AuthenticatedAccount,
    suffix: &str,
) -> Result<Option<String>, std::io::ErrorKind> {
    storage
        .get_item(&preference_key(account, suffix))
        .map_err(|_| std::io::ErrorKind::Other)
}

fn preference_key(account: &AuthenticatedAccount, suffix: &str) -> String {
    format!(
        "matrix-workspace-client.message-alerts.v1.{}{suffix}",
        account_storage_key(account.homeserver(), account.user_id()),
    )
}

fn pending_pause_prefix(account: &AuthenticatedAccount) -> String {
    preference_key(account, ".pending-pause.")
}
