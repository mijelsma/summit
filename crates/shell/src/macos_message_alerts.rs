use std::{
    cell::{Cell, RefCell},
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

use gpui_kit::{App, BackgroundExecutor};
use mac_usernotifications::{
    AuthorizationStatus, Notification, NotificationSettingStatus, blocking,
};
use matrix_workspace_core::{
    AuthenticatedAccount, CallRingtone, MessageAlert, MessageAlertBackend, MessageAlertChange,
    MessageAlertFuture, MessageAlertPermission, MessageAlertPreferencesRead, MessageAlertReadError,
    MessageAlertScheduleField, MessageAlertSound, NotificationDock, PendingNotificationPause,
    RingtonePlayback, SummitSound,
};
use matrix_workspace_matrix::account_storage_key;
use objc2::{AnyThread as _, rc::Retained};
use objc2_app_kit::NSSound;
use objc2_foundation::{NSData, NSString};
use objc2_user_notifications::{
    UNMutableNotificationContent, UNNotificationRequest, UNNotificationSound,
    UNUserNotificationCenter,
};

use crate::{
    macos_notification_dock::MacNotificationDock,
    message_alert_preferences,
    native_preference_file::{preferences_directory, write_value},
    notification_sound_assets::NotificationSoundAsset,
    pending_notification_pauses,
};

pub(crate) struct MacMessageAlerts {
    executor: BackgroundExecutor,
    directory: Option<PathBuf>,
    permission: Rc<Cell<(u64, MessageAlertPermission)>>,
    dock: Option<MacNotificationDock>,
    local_sound: RefCell<Option<Retained<NSSound>>>,
}

impl MacMessageAlerts {
    pub(crate) fn new(cx: &App) -> Self {
        Self {
            executor: cx.background_executor().clone(),
            directory: preferences_directory().map(|directory| directory.join("message-alerts")),
            permission: Rc::new(Cell::new((0, MessageAlertPermission::Requestable))),
            dock: MacNotificationDock::new(),
            local_sound: RefCell::default(),
        }
    }

    fn pending_pause_directory(&self, account: &AuthenticatedAccount) -> Option<PathBuf> {
        let key = account_storage_key(account.homeserver(), account.user_id());
        self.directory
            .as_ref()
            .map(|directory| directory.join(format!("{key}.pending-pauses")))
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
                message_alert_preferences::read_native_record(
                    &directory.join(format!("{key}{suffix}")),
                    suffix,
                )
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
                let record = |suffix: &str| directory.join(format!("{key}{suffix}"));
                let save = || {
                    message_alert_preferences::save(
                        change,
                        |suffix| {
                            message_alert_preferences::read_native_record(&record(suffix), suffix)
                        },
                        |suffix, value| write_value(&record(suffix), value).is_ok(),
                    )
                };
                if matches!(change, MessageAlertChange::Enabled(_)) {
                    return save();
                }
                with_preference_write(&directory, &key, save)
            })
        }))
    }

    fn record_pending_pause(
        &self,
        account: AuthenticatedAccount,
        pause: PendingNotificationPause,
    ) -> MessageAlertFuture<bool> {
        let directory = self.pending_pause_directory(&account);
        Box::pin(self.executor.spawn(async move {
            directory.is_some_and(|directory| {
                write_value(
                    &directory.join(pause.id()),
                    &pending_notification_pauses::encode(&pause),
                )
                .is_ok()
            })
        }))
    }

    fn load_pending_pauses(
        &self,
        account: AuthenticatedAccount,
    ) -> MessageAlertFuture<Result<Vec<PendingNotificationPause>, MessageAlertReadError>> {
        let directory = self.pending_pause_directory(&account);
        Box::pin(self.executor.spawn(async move {
            let directory = directory.ok_or(MessageAlertReadError::Unavailable)?;
            let entries = match fs::read_dir(directory) {
                Ok(entries) => entries,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
                Err(_) => return Err(MessageAlertReadError::Unavailable),
            };
            let mut pauses = Vec::new();
            for entry in entries {
                let entry = entry.map_err(|_| MessageAlertReadError::Unavailable)?;
                let name = entry.file_name();
                let Some(id) = name.to_str().filter(|name| !name.starts_with('.')) else {
                    continue;
                };
                if let Some(value) = crate::native_preference_file::read_bounded_value(
                    &entry.path(),
                    pending_notification_pauses::MAX_RECORD_BYTES,
                )
                .map_err(|_| MessageAlertReadError::Unavailable)?
                {
                    pauses.push(
                        pending_notification_pauses::decode(id, &value)
                            .ok_or(MessageAlertReadError::Unavailable)?,
                    );
                }
            }
            Ok(pauses)
        }))
    }

    fn clear_pending_pauses(
        &self,
        account: AuthenticatedAccount,
        pauses: Vec<PendingNotificationPause>,
    ) -> MessageAlertFuture<bool> {
        let directory = self.pending_pause_directory(&account);
        Box::pin(self.executor.spawn(async move {
            directory.is_some_and(|directory| {
                pauses
                    .into_iter()
                    .all(|pause| match fs::remove_file(directory.join(pause.id())) {
                        Ok(()) => true,
                        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
                    })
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
                with_preference_write(&directory, &key, || {
                    message_alert_preferences::repair(
                        field,
                        |suffix| {
                            message_alert_preferences::read_native_record(&record(suffix), suffix)
                        },
                        |suffix, value| write_value(&record(suffix), value).is_ok(),
                    )
                })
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

    fn dock(&self) -> Option<&dyn NotificationDock> {
        self.dock.as_ref().map(|dock| dock as &dyn NotificationDock)
    }

    fn show(&self, alert: MessageAlert<'_>) {
        // The permission query installs the foreground notification delegate.
        // Submit inline so policy, account and time cannot change in a Summit queue.
        UNUserNotificationCenter::currentNotificationCenter()
            .addNotificationRequest_withCompletionHandler(&message_alert_request(alert), None);
    }

    fn play_sound(&self, sound: SummitSound) -> MessageAlertFuture<bool> {
        if let Some(previous) = self.local_sound.borrow_mut().take() {
            previous.stop();
        }
        let sample = local_sound(sound, false);
        let started = sample.as_ref().is_some_and(|sample| sample.play());
        self.local_sound.replace(sample);
        Box::pin(async move { started })
    }

    fn start_ringtone(&self, tone: CallRingtone) -> Option<RingtonePlayback> {
        let ringtone = local_sound(SummitSound::Ringtone(tone), true)?;
        if !ringtone.play() {
            return None;
        }
        Some(RingtonePlayback::new(move || {
            ringtone.stop();
        }))
    }

    fn show_example(&self, alert: MessageAlert<'static>) -> MessageAlertFuture<bool> {
        let notification = example_notification(alert);
        Box::pin(self.executor.spawn(async move {
            let Ok(settings) = blocking::get_notification_settings() else {
                return false;
            };
            if settings.alert_enabled != NotificationSettingStatus::Enabled {
                return false;
            }
            // Let the notification service assign a fresh identifier to each click.
            blocking::send(notification).is_ok()
        }))
    }
}

fn local_sound(sound: SummitSound, looping: bool) -> Option<Retained<NSSound>> {
    let bytes = NotificationSoundAsset::for_sound(sound).bytes;
    let clip = NSSound::initWithData(NSSound::alloc(), &NSData::with_bytes(bytes))?;
    clip.setLoops(looping);
    Some(clip)
}

fn with_preference_write(directory: &Path, key: &str, write: impl FnOnce() -> bool) -> bool {
    if fs::create_dir_all(directory).is_err() {
        return false;
    }
    let Ok(lock) = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(directory.join(format!("{key}.lock")))
    else {
        return false;
    };
    // The same account lock covers the repair read and its replacement.
    lock.lock().is_ok() && write()
}

fn example_notification(alert: MessageAlert<'static>) -> Notification {
    let notification = Notification::new()
        .title(alert.title())
        .message(alert.preview().unwrap_or_default());
    match alert.sound() {
        MessageAlertSound::Silent => notification,
        MessageAlertSound::SystemDefault => notification.default_sound(),
        MessageAlertSound::Custom(sound) => {
            notification.sound(NotificationSoundAsset::for_sound(sound).filename)
        }
    }
}

fn message_alert_request(
    alert: MessageAlert<'_>,
) -> impl std::ops::Deref<Target = UNNotificationRequest> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(alert.title()));
    content.setBody(&NSString::from_str(alert.preview().unwrap_or_default()));
    let sound = match alert.sound() {
        MessageAlertSound::Silent => None,
        MessageAlertSound::SystemDefault => Some(UNNotificationSound::defaultSound()),
        MessageAlertSound::Custom(sound) => Some(UNNotificationSound::soundNamed(
            &NSString::from_str(NotificationSoundAsset::for_sound(sound).filename),
        )),
    };
    content.setSound(sound.as_deref());
    UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str("matrix-workspace-message"),
        &content,
        None,
    )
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
    fn a_repair_waits_for_the_save_and_preserves_the_new_deadline() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path();
        let record = |suffix: &str| path.join(format!("account{suffix}"));
        write_value(&record(".pause"), "corrupt").unwrap();
        let read =
            |suffix: &str| message_alert_preferences::read_native_record(&record(suffix), suffix);
        let replace = |suffix: &str, value: &str| write_value(&record(suffix), value).is_ok();
        let (locked, acquired) = std::sync::mpsc::channel();
        let (commit, pending) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let writer = scope.spawn(move || {
                with_preference_write(path, "account", || {
                    locked.send(()).unwrap();
                    pending.recv().unwrap();
                    replace(".pause", "1800000000")
                })
            });
            acquired.recv().unwrap();
            let probe = fs::OpenOptions::new()
                .write(true)
                .open(record(".lock"))
                .unwrap();
            let blocked = probe.try_lock().is_err();
            drop(probe);
            let repair = scope.spawn(|| {
                with_preference_write(path, "account", || {
                    message_alert_preferences::repair(
                        MessageAlertScheduleField::Pause,
                        read,
                        replace,
                    )
                })
            });
            commit.send(()).unwrap();
            assert!(writer.join().unwrap());
            assert!(!repair.join().unwrap());
            assert!(blocked);
        });
        assert_eq!(
            message_alert_preferences::load(read).unwrap().paused_until,
            Some(1_800_000_000)
        );
    }

    #[gpui_kit::test]
    fn native_pause_intent_survives_a_lock_failure_and_a_new_backend(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let directory = tempfile::tempdir().unwrap();
        let account =
            AuthenticatedAccount::new("@local:example.org".into(), "https://example.org".into());
        let change = MessageAlertChange::PauseUntil {
            requested_at: 100,
            deadline: 200,
        };
        let pause = PendingNotificationPause::from_change(change).unwrap();
        let key = account_storage_key(account.homeserver(), account.user_id());
        let lock = directory.path().join(format!("{key}.lock"));
        fs::create_dir(lock).unwrap();
        let stored_schedule = directory.path().join(format!("{key}.pause"));
        write_value(&stored_schedule, "300").unwrap();
        let completed = Rc::new(Cell::new(false));
        cx.update(|cx| {
            let backend = || MacMessageAlerts {
                executor: cx.background_executor().clone(),
                directory: Some(directory.path().to_path_buf()),
                permission: Rc::new(Cell::new((0, MessageAlertPermission::Granted))),
                dock: None,
                local_sound: RefCell::default(),
            };
            let first = backend();
            let restarted = backend();
            let completed = completed.clone();
            cx.spawn(async move |_| {
                assert!(
                    first
                        .record_pending_pause(account.clone(), pause.clone())
                        .await
                );
                assert!(!first.save_preference(account.clone(), change).await);
                drop(first);

                assert_eq!(
                    restarted
                        .load_pending_pauses(account.clone())
                        .await
                        .unwrap(),
                    vec![pause.clone()]
                );
                assert_eq!(
                    restarted
                        .load_preferences(account.clone())
                        .await
                        .unwrap()
                        .paused_until,
                    Some(300)
                );
                assert!(
                    restarted
                        .clear_pending_pauses(account.clone(), vec![pause])
                        .await
                );
                assert!(
                    restarted
                        .load_pending_pauses(account.clone())
                        .await
                        .unwrap()
                        .is_empty()
                );
                assert_eq!(
                    restarted
                        .load_preferences(account)
                        .await
                        .unwrap()
                        .paused_until,
                    Some(300)
                );
                completed.set(true);
            })
            .detach();
        });
        cx.run_until_parked();
        assert!(completed.get());
    }

    #[test]
    fn message_alert_payload_uses_privacy_and_sound_choices() {
        let private = message_alert_request(MessageAlert::NewMessage {
            sound: MessageAlertSound::Silent,
            preview: None,
        });
        assert_eq!(private.identifier().to_string(), "matrix-workspace-message");
        assert_eq!(private.content().title().to_string(), "New Matrix message");
        assert!(private.content().body().is_empty());
        assert!(private.trigger().is_none());
        assert!(private.content().sound().is_none());

        let with_preview = message_alert_request(MessageAlert::NewMessage {
            sound: MessageAlertSound::SystemDefault,
            preview: Some("Synthetic message"),
        });
        assert_eq!(
            with_preview.content().body().to_string(),
            "Synthetic message"
        );
        assert!(with_preview.content().sound().is_some());
    }

    #[test]
    fn original_ringtones_are_playable_as_loops_or_auditions() {
        for ringtone in CallRingtone::ALL {
            let sound = SummitSound::Ringtone(ringtone);
            let looped = local_sound(sound, true).unwrap();
            let audition = local_sound(sound, false).unwrap();
            assert!(looped.loops());
            assert!(!audition.loops());
            assert!((3.0..=4.1).contains(&looped.duration()));
            assert_eq!(looped.duration(), audition.duration());
        }
    }

    #[test]
    fn original_sounds_are_playable_and_attach_to_native_notifications() {
        for sound in SummitSound::ALL {
            let asset = NotificationSoundAsset::for_sound(sound);
            let preview = NSSound::initWithData(NSSound::alloc(), &NSData::with_bytes(asset.bytes))
                .expect("AppKit recognizes the bundled sound");
            assert!((0.2..0.8).contains(&preview.duration()));

            let request = message_alert_request(MessageAlert::NewMessage {
                sound: MessageAlertSound::Custom(sound),
                preview: None,
            });
            assert!(request.content().sound().is_some());
        }
    }

    #[test]
    fn an_unbundled_binary_explains_how_to_enable_alerts_without_prompting() {
        assert_eq!(
            current_permission(),
            MessageAlertPermission::RequiresInstalledApp
        );
    }
}
