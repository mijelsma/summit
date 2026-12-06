use std::{collections::HashMap, rc::Rc};

use chrono::{DateTime, Datelike as _, Local, Timelike as _};

use gpui_kit::{App, Context, Task};
use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlert, MessageAlertBackend, MessageAlertChange,
    MessageAlertFuture, MessageAlertKind, MessageAlertPermission, MessageAlertPreferences,
    MessageAlertPreferencesRead, MessageAlertReadError, MessageAlertScheduleField,
    MessageAlertSound, NotificationSoundEvent, PendingNotificationPause,
};

use super::WorkspaceConnection;
use crate::focus_mode::FocusMode;

mod call_ringing;
mod controls;
mod sound_preview;

use call_ringing::CallRinging;
use sound_preview::SoundPreview;

pub(crate) use controls::MessageAlertControls;

const LOCAL_ALERTS_UNAVAILABLE: &str =
    "Use a desktop app or browser with system notifications enabled.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum MessageAlertChangeFailure {
    Storage(MessageAlertChange),
    InterruptedPause(MessageAlertChange),
    ConflictingPause,
    ConflictedRetry(MessageAlertChange),
    OptOutFailedWithUnresolvedPause(MessageAlertChange),
}

impl MessageAlertChangeFailure {
    fn change(self) -> Option<MessageAlertChange> {
        match self {
            Self::Storage(change)
            | Self::InterruptedPause(change)
            | Self::ConflictedRetry(change)
            | Self::OptOutFailedWithUnresolvedPause(change) => Some(change),
            Self::ConflictingPause => None,
        }
    }
}

struct MessageAlertOperation {
    _task: Task<()>,
    kind: MessageAlertOperationKind,
}

enum MessageAlertOperationKind {
    SavePause(MessageAlertChange),
    ResolveRecordedPauses,
    Other,
}

enum MessageAlertWriteOutcome {
    Saved(MessageAlertPreferencesRead),
    NotSaved(MessageAlertPreferencesRead),
}

enum ExampleAlert {
    Sending { _task: Task<()> },
    Submitted { show_preview: bool },
    Failed,
}

pub(super) struct MessageAlerts {
    backend: Rc<dyn MessageAlertBackend>,
    account: Option<AuthenticatedAccount>,
    preferences: MessageAlertPreferencesRead,
    repair_status: Option<&'static str>,
    operation: Option<MessageAlertOperation>,
    failure: Option<MessageAlertChangeFailure>,
    inactive_pauses: HashMap<AuthenticatedAccount, MessageAlertChangeFailure>,
    pause_recovery: Result<Vec<PendingNotificationPause>, MessageAlertReadError>,
    example: Option<ExampleAlert>,
    sound_preview: Option<SoundPreview>,
    call_ringing: Option<CallRinging>,
}

impl MessageAlerts {
    pub(super) fn new(backend: Rc<dyn MessageAlertBackend>) -> Self {
        Self {
            backend,
            account: None,
            preferences: Err(MessageAlertReadError::Unavailable),
            repair_status: None,
            operation: None,
            failure: None,
            inactive_pauses: HashMap::new(),
            pause_recovery: Ok(Vec::new()),
            example: None,
            sound_preview: None,
            call_ringing: None,
        }
    }

    fn switch_account(&mut self, account: Option<AuthenticatedAccount>) {
        let previous = self.account.take();
        // A cancelled write may already have reached storage. A cancelled discard
        // is recovered from the journal, which shows whether its record still exists.
        let operation = self.operation.take().map(|operation| operation.kind);
        let previous_failure = self.failure.take().filter(|failure| {
            !matches!(
                operation,
                Some(MessageAlertOperationKind::ResolveRecordedPauses)
            ) && matches!(
                failure.change(),
                Some(MessageAlertChange::PauseUntil { .. })
            )
        });
        let interrupted = match operation {
            Some(MessageAlertOperationKind::SavePause(change)) => Some(change),
            _ => None,
        };
        if account.is_some()
            && let Some(previous) = previous
            && let Some(failure) = interrupted
                .map(MessageAlertChangeFailure::InterruptedPause)
                .or(previous_failure)
        {
            self.inactive_pauses.insert(previous, failure);
        }
        self.failure = account
            .as_ref()
            .and_then(|account| self.inactive_pauses.remove(account));
        self.account = account;
        self.preferences = Err(MessageAlertReadError::Unavailable);
        self.pause_recovery = Ok(Vec::new());
        self.repair_status = None;
        self.example = None;
        self.sound_preview = None;
        self.call_ringing = None;
    }

    fn apply_loaded_preferences(&mut self, preferences: MessageAlertPreferencesRead) {
        self.preferences = preferences;
        if let Some(MessageAlertChangeFailure::InterruptedPause(MessageAlertChange::PauseUntil {
            deadline,
            ..
        })) = self.failure
            && preferences.is_ok_and(|settings| settings.paused_until == Some(deadline))
        {
            self.failure = None;
        }
    }

    fn recover_pending_pause(&mut self) {
        if self.failed_change().is_none()
            && let Some(pause) = self.pause_recovery.as_ref().ok().and_then(|pauses| {
                pauses
                    .iter()
                    .max_by_key(|pause| (pause.requested_at(), pause.deadline()))
            })
        {
            self.failure = Some(MessageAlertChangeFailure::InterruptedPause(pause.change()));
        }
    }

    fn current_read(&self) -> MessageAlertPreferencesRead {
        self.pause_recovery.as_ref().map_err(|error| *error)?;
        let account = self
            .account
            .as_ref()
            .ok_or(MessageAlertReadError::Unavailable)?;
        self.backend.current_preferences(account, self.preferences)
    }

    fn current_preferences(&self) -> Option<MessageAlertPreferences> {
        self.current_read().ok()
    }

    /// Returns whether a submitted notification requested sound.
    fn show_if_allowed(
        &self,
        account: &AuthenticatedAccount,
        now: DateTime<Local>,
        kind: MessageAlertKind,
        build_preview: impl FnOnce() -> Option<String>,
    ) -> bool {
        let Some(preferences) = self.incoming_preferences(account, now) else {
            return false;
        };
        if !preferences.scope.includes(kind) {
            return false;
        }

        let preview = preferences.show_preview.then(build_preview).flatten();
        let sound = preferences.effective_sound(NotificationSoundEvent::NewMessage);
        self.backend.show(MessageAlert::NewMessage {
            sound,
            preview: preview.as_deref(),
        });
        if let Some(mode) = preferences.dock.bounce_mode()
            && let Some(dock) = self.backend.dock()
        {
            dock.bounce(mode);
        }
        sound != MessageAlertSound::Silent
    }

    fn incoming_preferences(
        &self,
        account: &AuthenticatedAccount,
        now: DateTime<Local>,
    ) -> Option<MessageAlertPreferences> {
        let preferences = self.ready_preferences(account)?;
        (preferences.enabled
            && self.backend.permission() == MessageAlertPermission::Granted
            && !preferences.is_paused_at(now.timestamp())
            && !outside_working_hours(preferences, now))
        .then_some(preferences)
    }

    fn incoming_call_sound(
        &self,
        account: &AuthenticatedAccount,
        now: DateTime<Local>,
    ) -> Option<MessageAlertSound> {
        let sound = self
            .incoming_preferences(account, now)?
            .effective_sound(NotificationSoundEvent::IncomingCall);
        (sound != MessageAlertSound::Silent).then_some(sound)
    }

    fn ready_preferences(&self, account: &AuthenticatedAccount) -> Option<MessageAlertPreferences> {
        (self.account.as_ref() == Some(account)
            && self.operation.is_none()
            && self.failed_change().is_none())
        .then(|| self.current_preferences())
        .flatten()
    }

    fn local_sound(
        &self,
        account: &AuthenticatedAccount,
        event: NotificationSoundEvent,
        now: DateTime<Local>,
    ) -> Option<matrix_workspace_core::SummitSound> {
        let preferences = self.ready_preferences(account)?;
        if event == NotificationSoundEvent::OpenConversation
            && (preferences.is_paused_at(now.timestamp())
                || outside_working_hours(preferences, now))
        {
            return None;
        }
        preferences.effective_sound(event).custom()
    }

    fn stop_dock_bounce(&self) {
        if let Some(dock) = self.backend.dock() {
            dock.stop_bounce();
        }
    }

    fn can_show_example(&self, permission: MessageAlertPermission) -> bool {
        self.operation.is_none()
            && self.failed_change().is_none()
            && !matches!(self.example, Some(ExampleAlert::Sending { .. }))
            && permission == MessageAlertPermission::Granted
    }

    fn example_status(&self) -> Option<&'static str> {
        match self.example {
            Some(ExampleAlert::Sending { .. }) => Some("Sending example…"),
            Some(ExampleAlert::Submitted { show_preview: true }) => {
                Some("Example sent with message text.")
            }
            Some(ExampleAlert::Submitted {
                show_preview: false,
            }) => Some("Example sent with message text hidden."),
            Some(ExampleAlert::Failed) => Some(
                "Couldn’t send the example. Check your device or browser’s notification settings.",
            ),
            None => match self.backend.permission() {
                MessageAlertPermission::Requestable => {
                    Some("Turn on notifications above to show an example.")
                }
                _ => None,
            },
        }
    }

    fn failed_change(&self) -> Option<MessageAlertChange> {
        self.failure.and_then(MessageAlertChangeFailure::change)
    }

    fn failed_pause_expired(&self) -> bool {
        matches!(self.failed_change(), Some(MessageAlertChange::PauseUntil { deadline, .. }) if deadline <= Local::now().timestamp())
    }

    fn can_start_change(&self, change: MessageAlertChange) -> bool {
        // A stale Retry must not replace a discardable pause with an ordinary
        // storage failure. A saved opt-out can still resolve the pause safely.
        change == MessageAlertChange::Enabled(false)
            || (self.discardable_pause().is_none()
                && self.failed_change().is_none_or(|pending| pending == change))
    }

    fn pause_conflict(&self, change: MessageAlertChange) -> MessageAlertChangeFailure {
        if matches!(change, MessageAlertChange::PauseUntil { .. })
            && self.failed_change() == Some(change)
        {
            MessageAlertChangeFailure::ConflictedRetry(change)
        } else {
            MessageAlertChangeFailure::ConflictingPause
        }
    }

    fn write_failure(
        &self,
        change: MessageAlertChange,
        current: MessageAlertPreferencesRead,
    ) -> MessageAlertChangeFailure {
        if current
            .ok()
            .is_some_and(|mut prefs| !change.apply(&mut prefs))
        {
            return self.pause_conflict(change);
        }
        // A refused opt-out leaves the unsaved pause in place. A successful
        // opt-out can clear it because the saved policy keeps alerts quiet.
        match (change, self.failed_change()) {
            (
                MessageAlertChange::Enabled(false),
                Some(pause @ MessageAlertChange::PauseUntil { .. }),
            ) => MessageAlertChangeFailure::OptOutFailedWithUnresolvedPause(pause),
            _ => MessageAlertChangeFailure::Storage(change),
        }
    }

    fn discardable_pause(&self) -> Option<(MessageAlertChange, &'static str)> {
        let change = self.failed_change()?;
        if self.failed_pause_expired() {
            Some((change, "Discard expired pause"))
        } else if matches!(
            self.failure,
            Some(MessageAlertChangeFailure::InterruptedPause(_))
        ) {
            Some((change, "Discard unconfirmed pause"))
        } else if matches!(
            self.failure,
            Some(
                MessageAlertChangeFailure::ConflictedRetry(_)
                    | MessageAlertChangeFailure::OptOutFailedWithUnresolvedPause(_)
            )
        ) {
            Some((change, "Discard unsaved pause"))
        } else {
            None
        }
    }

    fn status(
        &self,
        permission: MessageAlertPermission,
        preferences: MessageAlertPreferencesRead,
    ) -> (&'static str, &'static str) {
        match (
            self.operation.is_some(),
            self.failed_change().is_some(),
            preferences,
            permission,
        ) {
            (true, _, _, _) => ("Updating…", "Updating notification settings…"),
            (_, true, _, _) if self.failed_pause_expired() => (
                "Pause expired",
                "The unsaved pause expired. Discard it to manage notifications again.",
            ),
            (_, true, _, _)
                if matches!(
                    self.failure,
                    Some(MessageAlertChangeFailure::InterruptedPause(_))
                ) =>
            {
                (
                    "Pause unconfirmed",
                    "Couldn’t confirm the pause. Alerts stay quiet here until you discard the unconfirmed pause.",
                )
            }
            (_, true, _, _)
                if matches!(
                    self.failure,
                    Some(MessageAlertChangeFailure::OptOutFailedWithUnresolvedPause(
                        _
                    ))
                ) =>
            {
                (
                    "Pause not saved",
                    "Could not turn off alerts. Try again or discard the unsaved pause to use your saved schedule.",
                )
            }
            (_, true, _, _)
                if matches!(
                    self.failure,
                    Some(MessageAlertChangeFailure::ConflictedRetry(_))
                ) =>
            {
                (
                    "Pause not saved",
                    "Alerts stay quiet here until you discard the unsaved pause. Your saved schedule stays in place.",
                )
            }
            (_, true, _, _) => (
                "Save failed",
                "Could not save your notification choice. Try again.",
            ),
            (_, _, Err(MessageAlertReadError::InvalidSchedule(_)), _) => (
                "Repair needed",
                "Alerts are quiet until you repair the saved schedule.",
            ),
            (_, _, Err(_), _) => ("Load failed", "Could not load your notification choice."),
            (_, _, _, MessageAlertPermission::Blocked) => (
                "Blocked",
                "Notifications are blocked in your device or browser settings.",
            ),
            (_, _, _, MessageAlertPermission::RequiresInstalledApp) => {
                ("Off", "Open the installed Mac app to enable notifications.")
            }
            (_, _, _, MessageAlertPermission::Unavailable) => ("Off", LOCAL_ALERTS_UNAVAILABLE),
            (_, _, Ok(preferences), MessageAlertPermission::Granted) if preferences.enabled => {
                let now = Local::now();
                if preferences.is_paused_at(now.timestamp()) {
                    ("Paused", "Message alerts are paused for this account.")
                } else if outside_working_hours(preferences, now) {
                    (
                        "Outside hours",
                        "Message alerts are quiet outside your working hours.",
                    )
                } else {
                    ("On", "Message alerts are on for this account.")
                }
            }
            (_, _, Ok(preferences), MessageAlertPermission::Requestable) if preferences.enabled => {
                (
                    "Needs permission",
                    "Allow notifications to resume alerts for this account.",
                )
            }
            _ => ("Off", "Message alerts are off for this account."),
        }
    }
}

fn outside_working_hours(preferences: MessageAlertPreferences, now: DateTime<Local>) -> bool {
    let minute = (now.hour() * 60 + now.minute()) as u16;
    preferences
        .working_hours
        .is_some_and(|hours| !hours.includes(now.weekday().num_days_from_monday(), minute))
}

impl WorkspaceConnection {
    fn active_message_alerts(&self) -> Option<&MessageAlerts> {
        let account = self.managed_account()?;
        self.message_alerts
            .as_ref()
            .filter(|alerts| alerts.account.as_ref() == Some(account))
    }

    pub(super) fn message_alert_summary(&self) -> &'static str {
        self.active_message_alerts().map_or("Off", |alerts| {
            let (summary, _) = alerts.status(alerts.backend.permission(), alerts.current_read());
            summary
        })
    }

    pub(super) fn message_alert_preferences(&self) -> Option<MessageAlertPreferences> {
        self.active_message_alerts()?.current_preferences()
    }

    pub(super) fn failed_message_alert_change(&self) -> Option<MessageAlertChange> {
        self.active_message_alerts()?.failed_change()
    }

    pub(super) fn notification_pause_conflicted(&self) -> bool {
        self.active_message_alerts().is_some_and(|alerts| {
            matches!(
                alerts.failure,
                Some(
                    MessageAlertChangeFailure::ConflictingPause
                        | MessageAlertChangeFailure::ConflictedRetry(_)
                        | MessageAlertChangeFailure::OptOutFailedWithUnresolvedPause(_)
                )
            )
        })
    }

    pub(super) fn discardable_pause(&self) -> Option<(MessageAlertChange, &'static str)> {
        self.active_message_alerts()?.discardable_pause()
    }

    pub(super) fn message_alert_change_pending(&self) -> bool {
        self.active_message_alerts()
            .is_some_and(|alerts| alerts.operation.is_some())
    }

    pub(super) fn discard_unsaved_pause(
        &mut self,
        account: &AuthenticatedAccount,
        expected: MessageAlertChange,
        cx: &mut Context<Self>,
    ) {
        if self.managed_account() != Some(account) {
            return;
        }
        let Some(alerts) = self.message_alerts.as_mut().filter(|alerts| {
            alerts.account.as_ref() == Some(account)
                && alerts.operation.is_none()
                && alerts
                    .discardable_pause()
                    .is_some_and(|(change, _)| change == expected)
        }) else {
            return;
        };
        let pauses = alerts.pause_recovery.as_ref().cloned().unwrap_or_default();
        if pauses.is_empty() {
            alerts.failure = None;
            cx.notify();
            return;
        }

        let account = account.clone();
        let clear = alerts.backend.clear_pending_pauses(account.clone(), pauses);
        alerts.repair_status = None;
        let task = cx.spawn(async move |connection, cx| {
            let removed = clear.await;
            let _ = connection.update(cx, |connection, cx| {
                if let Some(alerts) = connection
                    .message_alerts
                    .as_mut()
                    .filter(|alerts| alerts.account.as_ref() == Some(&account))
                {
                    alerts.operation = None;
                    if removed {
                        alerts.failure = None;
                        alerts.pause_recovery = Ok(Vec::new());
                    } else {
                        alerts.repair_status =
                            Some("Could not discard the unsaved pause. Try again.");
                    }
                    cx.notify();
                }
            });
        });
        alerts.operation = Some(MessageAlertOperation {
            _task: task,
            kind: MessageAlertOperationKind::ResolveRecordedPauses,
        });
        cx.notify();
    }

    pub(super) fn can_edit_working_hours(&self) -> bool {
        self.active_message_alerts().is_some_and(|alerts| {
            alerts.operation.is_none()
                && alerts.failed_change().is_none()
                && alerts.current_preferences().is_some()
        })
    }

    pub(super) fn can_pause_message_alerts(&self) -> bool {
        self.active_message_alerts().is_some_and(|alerts| {
            alerts.operation.is_none()
                && alerts.failed_change().is_none()
                && alerts
                    .current_preferences()
                    .is_some_and(|preferences| preferences.enabled)
                && alerts.backend.permission() == MessageAlertPermission::Granted
        })
    }

    pub(super) fn track_message_alert_account(&mut self, cx: &mut Context<Self>) {
        let account = self.authenticated_account().cloned();
        let Some(alerts) = self
            .message_alerts
            .as_mut()
            .filter(|alerts| alerts.account != account)
        else {
            return;
        };
        alerts.stop_dock_bounce();
        alerts.switch_account(account);
        self.load_message_alerts(cx);
    }

    fn load_message_alerts(&mut self, cx: &mut Context<Self>) {
        let Some(alerts) = &mut self.message_alerts else {
            return;
        };
        let Some(account) = alerts.account.clone() else {
            return;
        };
        let backend = alerts.backend.clone();
        let refresh_permission = backend.refresh_permission();
        alerts.repair_status = None;
        let task = cx.spawn(async move |connection, cx| {
            let preferences = backend.load_preferences(account.clone()).await;
            let mut pending = backend.load_pending_pauses(account.clone()).await;
            if let (Ok(preferences), Ok(pauses)) = (preferences, &mut pending) {
                let confirmed: Vec<_> = pauses
                    .iter()
                    .filter(|pause| pause.is_confirmed(preferences))
                    .cloned()
                    .collect();
                if !confirmed.is_empty()
                    && backend
                        .clear_pending_pauses(account.clone(), confirmed.clone())
                        .await
                {
                    pauses.retain(|pause| !confirmed.contains(pause));
                }
            }
            if let Some(permission) = refresh_permission {
                permission.await;
            }
            let _ = connection.update(cx, |connection, cx| {
                if let Some(alerts) = connection
                    .message_alerts
                    .as_mut()
                    .filter(|alerts| alerts.account.as_ref() == Some(&account))
                {
                    alerts.apply_loaded_preferences(preferences);
                    alerts.pause_recovery = pending;
                    alerts.recover_pending_pause();
                    alerts.operation = None;
                    cx.notify();
                }
            });
        });
        alerts.operation = Some(MessageAlertOperation {
            _task: task,
            kind: MessageAlertOperationKind::Other,
        });
        cx.notify();
    }

    pub(super) fn change_message_alerts(
        &mut self,
        account: &AuthenticatedAccount,
        change: MessageAlertChange,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.managed_account() != Some(account) {
            return false;
        }
        let Some(alerts) = self.message_alerts.as_mut().filter(|alerts| {
            alerts.account.as_ref() == Some(account) && alerts.operation.is_none()
        }) else {
            return false;
        };
        if alerts.failure == Some(MessageAlertChangeFailure::ConflictingPause) {
            alerts.failure = None;
        }
        if !alerts.can_start_change(change) {
            return false;
        }
        let failed_change = alerts.failed_change();
        let is_opt_out = change == MessageAlertChange::Enabled(false);
        // The adapter writes the independent opt-in record for an opt-out.
        // A missing schedule readback cannot prevent that write or its retry.
        let reload = match (!is_opt_out).then(|| alerts.current_read()) {
            None => None,
            Some(Ok(mut preferences)) => {
                if failed_change.is_none()
                    && matches!(change, MessageAlertChange::PauseUntil { .. })
                    && (!preferences.enabled
                        || alerts.backend.permission() != MessageAlertPermission::Granted)
                {
                    return false;
                }
                if !change.apply(&mut preferences) {
                    alerts.failure = Some(alerts.pause_conflict(change));
                    cx.notify();
                    return false;
                }
                None
            }
            // A temporarily failed post-write readback must not block Retry.
            Some(Err(MessageAlertReadError::Unavailable)) if failed_change == Some(change) => {
                Some(alerts.backend.load_preferences(account.clone()))
            }
            Some(Err(_)) => return false,
        };
        if matches!(
            change,
            MessageAlertChange::Sound(..) | MessageAlertChange::MuteSounds(_)
        ) {
            alerts.sound_preview = None;
        }
        if matches!(
            change,
            MessageAlertChange::Enabled(false)
                | MessageAlertChange::MuteSounds(true)
                | MessageAlertChange::PauseUntil { .. }
                | MessageAlertChange::Sound(
                    NotificationSoundEvent::IncomingCall,
                    MessageAlertSound::Silent
                )
        ) {
            alerts.call_ringing = None;
        }
        let permission = matches!(change, MessageAlertChange::Enabled(true))
            .then(|| alerts.backend.request_permission());
        let account = account.clone();
        let attempt = alerts
            .pause_recovery
            .as_ref()
            .ok()
            .and_then(|pauses| pauses.iter().find(|pause| pause.change() == change))
            .cloned()
            .or_else(|| PendingNotificationPause::from_change(change));
        let confirmed_pauses = if is_opt_out {
            alerts.pause_recovery.as_ref().cloned().unwrap_or_default()
        } else {
            attempt.iter().cloned().collect()
        };
        let kind = if attempt.is_some() {
            MessageAlertOperationKind::SavePause(change)
        } else if !confirmed_pauses.is_empty() {
            MessageAlertOperationKind::ResolveRecordedPauses
        } else {
            MessageAlertOperationKind::Other
        };
        alerts.repair_status = None;
        let task = cx.spawn(async move |connection, cx| {
            let permitted = match permission {
                Some(permission) => permission.await == MessageAlertPermission::Granted,
                None => true,
            };
            let reloaded = match reload {
                Some(load) => Some(load.await),
                None => None,
            };
            let save = connection
                .update(cx, |connection, _| {
                    let alerts = connection.active_message_alerts()?;
                    if !permitted
                        || alerts.account.as_ref() != Some(&account)
                        || !alerts.can_start_change(change)
                    {
                        return None;
                    }
                    if !is_opt_out {
                        // Browser storage can change while this task waits to run.
                        let current = reloaded.unwrap_or_else(|| alerts.current_read());
                        if !current
                            .ok()
                            .is_some_and(|mut prefs| change.apply(&mut prefs))
                        {
                            return Some(Err(MessageAlertWriteOutcome::NotSaved(current)));
                        }
                    }
                    Some(Ok(alerts.backend.clone()))
                })
                .ok()
                .flatten();
            let mut recorded_pause = None;
            let mut cleared = Vec::new();
            let saved = match save {
                Some(Ok(backend)) => {
                    let recorded = if let Some(pause) = attempt {
                        let stored = backend
                            .record_pending_pause(account.clone(), pause.clone())
                            .await;
                        recorded_pause = stored.then_some(pause);
                        stored
                    } else {
                        true
                    };
                    let written =
                        recorded && backend.save_preference(account.clone(), change).await;
                    if written
                        && !confirmed_pauses.is_empty()
                        && backend
                            .clear_pending_pauses(account.clone(), confirmed_pauses.clone())
                            .await
                    {
                        cleared = confirmed_pauses;
                    }
                    // The lock protects the persisted change against the latest records.
                    // Refresh the cache from those records, even if the change was refused.
                    let current = backend.load_preferences(account.clone()).await;
                    Some(if written {
                        MessageAlertWriteOutcome::Saved(current)
                    } else {
                        MessageAlertWriteOutcome::NotSaved(current)
                    })
                }
                Some(Err(outcome)) => Some(outcome),
                None => None,
            };
            let _ = connection.update(cx, |connection, cx| {
                if let Some(alerts) = connection
                    .message_alerts
                    .as_mut()
                    .filter(|alerts| alerts.account.as_ref() == Some(&account))
                {
                    alerts.operation = None;
                    if let Ok(pauses) = &mut alerts.pause_recovery
                        && let Some(pause) = recorded_pause
                        && !cleared.contains(&pause)
                        && !pauses.contains(&pause)
                    {
                        pauses.push(pause);
                    }
                    match saved {
                        Some(MessageAlertWriteOutcome::Saved(preferences)) => {
                            alerts.preferences = preferences;
                            alerts.failure = None;
                            if let Ok(pauses) = &mut alerts.pause_recovery {
                                pauses.retain(|pause| !cleared.contains(pause));
                            }
                            alerts.recover_pending_pause();
                            if matches!(
                                change,
                                MessageAlertChange::DockBounce(false)
                                    | MessageAlertChange::Enabled(false)
                            ) {
                                alerts.stop_dock_bounce();
                            }
                        }
                        Some(MessageAlertWriteOutcome::NotSaved(current)) => {
                            alerts.preferences = current;
                            alerts.failure = Some(alerts.write_failure(change, current));
                            alerts.recover_pending_pause();
                        }
                        // A refused opt-in leaves the saved policy authoritative.
                        None if !permitted => alerts.failure = None,
                        None => {}
                    }
                    cx.notify();
                }
            });
        });
        alerts.operation = Some(MessageAlertOperation { _task: task, kind });
        cx.notify();
        true
    }

    fn repair_message_alert_schedule(
        &mut self,
        account: &AuthenticatedAccount,
        field: MessageAlertScheduleField,
        cx: &mut Context<Self>,
    ) {
        if self.managed_account() != Some(account) {
            return;
        }
        let Some(alerts) = self.message_alerts.as_mut().filter(|alerts| {
            alerts.account.as_ref() == Some(account) && alerts.operation.is_none()
        }) else {
            return;
        };
        if !matches!(alerts.current_read(), Err(MessageAlertReadError::InvalidSchedule(problem)) if problem.contains(field))
        {
            return;
        }
        alerts.repair_status = None;
        let backend = alerts.backend.clone();
        let account = account.clone();
        let task = cx.spawn(async move |connection, cx| {
            let saved = backend.repair_schedule(account.clone(), field).await;
            let current = backend.load_preferences(account.clone()).await;
            let confirmed = saved
                && match current {
                    Ok(_) => true,
                    Err(MessageAlertReadError::InvalidSchedule(problem)) => {
                        !problem.contains(field)
                    }
                    Err(_) => false,
                };
            let _ = connection.update(cx, |connection, cx| {
                if let Some(alerts) = connection
                    .message_alerts
                    .as_mut()
                    .filter(|alerts| alerts.account.as_ref() == Some(&account))
                {
                    alerts.operation = None;
                    alerts.preferences = current;
                    alerts.repair_status = Some(if confirmed {
                        "Schedule repair saved."
                    } else {
                        "Could not confirm the schedule repair."
                    });
                    cx.notify();
                }
            });
        });
        alerts.operation = Some(MessageAlertOperation {
            _task: task,
            kind: MessageAlertOperationKind::Other,
        });
        cx.notify();
    }

    /// Returns whether the notification requested sound.
    pub(crate) fn show_message_alert(
        &self,
        account: &AuthenticatedAccount,
        kind: MessageAlertKind,
        cx: &App,
        build_preview: impl FnOnce() -> Option<String>,
    ) -> bool {
        !FocusMode::is_active(cx)
            && self.managed_account() == Some(account)
            && self.message_alerts.as_ref().is_some_and(|alerts| {
                alerts.show_if_allowed(account, Local::now(), kind, build_preview)
            })
    }

    pub(crate) fn play_local_message_sound(
        &self,
        account: &AuthenticatedAccount,
        event: NotificationSoundEvent,
        cx: &App,
    ) {
        if FocusMode::is_active(cx) || self.managed_account() != Some(account) {
            return;
        }
        if let Some(alerts) = &self.message_alerts
            && let Some(sound) = alerts.local_sound(account, event, Local::now())
        {
            let playback = alerts.backend.play_sound(sound);
            cx.spawn(async move |_| {
                playback.await;
            })
            .detach();
        }
    }

    fn show_message_alert_example(
        &mut self,
        account: &AuthenticatedAccount,
        cx: &mut Context<Self>,
    ) {
        if self.managed_account() != Some(account) {
            return;
        }
        let Some(alerts) = self.message_alerts.as_mut().filter(|alerts| {
            alerts.account.as_ref() == Some(account)
                && alerts.can_show_example(alerts.backend.permission())
        }) else {
            return;
        };
        let Some(preferences) = alerts.current_preferences() else {
            return;
        };
        // This explicit action tests platform delivery even during quiet hours.
        let show_preview = preferences.show_preview;
        let submit = alerts.backend.show_example(MessageAlert::Example {
            sound: preferences.effective_sound(NotificationSoundEvent::NewMessage),
            show_preview,
        });
        let account = account.clone();
        let task = cx.spawn(async move |connection, cx| {
            let submitted = submit.await;
            let _ = connection.update(cx, |connection, cx| {
                if let Some(alerts) = connection
                    .message_alerts
                    .as_mut()
                    .filter(|alerts| alerts.account.as_ref() == Some(&account))
                {
                    alerts.example = Some(if submitted {
                        ExampleAlert::Submitted { show_preview }
                    } else {
                        ExampleAlert::Failed
                    });
                    cx.notify();
                }
            });
        });
        alerts.example = Some(ExampleAlert::Sending { _task: task });
        cx.notify();
    }

    pub(crate) fn stop_message_alert_bounce(&self) {
        if let Some(alerts) = &self.message_alerts {
            alerts.stop_dock_bounce();
        }
    }

    pub(crate) fn update_dock_badge(&self, cx: &App, has_unread: impl FnOnce() -> bool) {
        let Some(dock) = self
            .message_alerts
            .as_ref()
            .and_then(|alerts| alerts.backend.dock())
        else {
            return;
        };
        let show_badge = self
            .message_alert_preferences()
            .is_some_and(|preferences| preferences.dock.badge);
        dock.set_unread_badge(show_badge && !FocusMode::is_active(cx) && has_unread());
    }

    pub(super) fn cached_alert_permission_refresh(
        &self,
    ) -> Option<(
        MessageAlertPermission,
        MessageAlertFuture<MessageAlertPermission>,
    )> {
        let alerts = self
            .active_message_alerts()
            .filter(|alerts| alerts.operation.is_none())?;
        let current = alerts.backend.permission();
        Some((current, alerts.backend.refresh_permission()?))
    }

    pub(crate) fn refresh_message_alert_permission(&self, cx: &mut Context<Self>) {
        let Some((_, permission)) = self.cached_alert_permission_refresh() else {
            return;
        };
        cx.spawn(async move |connection, cx| {
            permission.await;
            let _ = connection.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use chrono::TimeZone as _;
    use matrix_workspace_core::{DockBounce, MessageAlertScope, NotificationDock, WorkingHours};

    use super::*;

    #[derive(Default)]
    struct RecordingAlerts {
        delivered: Cell<u32>,
        sound: Cell<Option<MessageAlertSound>>,
        preview: std::cell::RefCell<Option<String>>,
        bounce: Cell<Option<DockBounce>>,
    }

    impl MessageAlertBackend for RecordingAlerts {
        fn load_preferences(
            &self,
            _: AuthenticatedAccount,
        ) -> MessageAlertFuture<MessageAlertPreferencesRead> {
            Box::pin(async { Err(MessageAlertReadError::Unavailable) })
        }

        fn save_preference(
            &self,
            _: AuthenticatedAccount,
            _: MessageAlertChange,
        ) -> MessageAlertFuture<bool> {
            Box::pin(async { false })
        }

        fn permission(&self) -> MessageAlertPermission {
            MessageAlertPermission::Granted
        }

        fn request_permission(&self) -> MessageAlertFuture<MessageAlertPermission> {
            Box::pin(async { MessageAlertPermission::Granted })
        }

        fn dock(&self) -> Option<&dyn NotificationDock> {
            Some(self)
        }

        fn show(&self, alert: MessageAlert<'_>) {
            self.sound.set(Some(alert.sound()));
            self.preview.replace(alert.preview().map(str::to_owned));
            self.delivered.set(self.delivered.get() + 1);
        }
        fn show_example(&self, alert: MessageAlert<'static>) -> MessageAlertFuture<bool> {
            self.show(alert);
            Box::pin(async { true })
        }
    }

    impl NotificationDock for RecordingAlerts {
        fn set_unread_badge(&self, _: bool) {}

        fn bounce(&self, mode: DockBounce) {
            self.bounce.set(Some(mode));
        }

        fn stop_bounce(&self) {
            self.bounce.set(None);
        }
    }

    #[test]
    fn local_message_sounds_follow_their_own_choices_and_current_account() {
        use matrix_workspace_core::SummitSound;

        let now = Local.with_ymd_and_hms(2099, 1, 16, 11, 0, 0).unwrap();
        let account =
            AuthenticatedAccount::new("@sam:example.test".into(), "https://example.test".into());
        let next =
            AuthenticatedAccount::new("@next:example.test".into(), "https://example.test".into());
        let mut alerts = MessageAlerts::new(Rc::new(RecordingAlerts::default()));
        alerts.account = Some(account.clone());
        let sent = NotificationSoundEvent::MessageSent;
        let open = NotificationSoundEvent::OpenConversation;
        let mut preferences = MessageAlertPreferences {
            sent_sound: MessageAlertSound::Custom(SummitSound::Flint),
            open_conversation_sound: MessageAlertSound::Custom(SummitSound::Glide),
            ..Default::default()
        };
        alerts.preferences = Ok(preferences);
        assert_eq!(
            alerts.local_sound(&account, sent, now),
            Some(SummitSound::Flint)
        );
        assert_eq!(
            alerts.local_sound(&account, open, now),
            Some(SummitSound::Glide)
        );
        assert_eq!(alerts.local_sound(&next, sent, now), None);

        preferences.paused_until = Some(now.timestamp() + 60);
        alerts.preferences = Ok(preferences);
        assert_eq!(
            alerts.local_sound(&account, sent, now),
            Some(SummitSound::Flint)
        );
        assert_eq!(alerts.local_sound(&account, open, now), None);

        preferences.mute_sounds = true;
        alerts.preferences = Ok(preferences);
        assert_eq!(alerts.local_sound(&account, sent, now), None);
    }

    #[test]
    fn incoming_call_sound_honors_the_selected_tone_mute_and_working_hours() {
        use matrix_workspace_core::{CallRingtone, SummitSound};

        let now = Local.with_ymd_and_hms(2099, 1, 16, 11, 0, 0).unwrap();
        let account =
            AuthenticatedAccount::new("@sam:example.test".into(), "https://example.test".into());
        let mut alerts = MessageAlerts::new(Rc::new(RecordingAlerts::default()));
        alerts.account = Some(account.clone());
        let mut preferences = MessageAlertPreferences {
            enabled: true,
            scope: MessageAlertScope::MentionsAndDirectMessages,
            call_sound: MessageAlertSound::Custom(SummitSound::Ringtone(CallRingtone::Aurora)),
            ..Default::default()
        };
        alerts.preferences = Ok(preferences);
        assert_eq!(
            alerts.incoming_call_sound(&account, now),
            Some(preferences.call_sound)
        );
        preferences.mute_sounds = true;
        alerts.preferences = Ok(preferences);
        assert_eq!(alerts.incoming_call_sound(&account, now), None);
        preferences.mute_sounds = false;
        preferences.working_hours = WorkingHours::new(13 * 60, 17 * 60);
        alerts.preferences = Ok(preferences);
        assert_eq!(alerts.incoming_call_sound(&account, now), None);
    }

    #[test]
    fn dock_bounce_uses_the_same_delivery_policy_as_message_alerts() {
        let now = Local.with_ymd_and_hms(2099, 1, 16, 11, 0, 0).unwrap();
        let account =
            AuthenticatedAccount::new("@sam:example.test".into(), "https://example.test".into());
        let backend = Rc::new(RecordingAlerts::default());
        let mut alerts = MessageAlerts::new(backend.clone());
        alerts.account = Some(account.clone());
        let mut preferences = MessageAlertPreferences {
            enabled: true,
            scope: MessageAlertScope::MentionsAndDirectMessages,
            ..Default::default()
        };
        preferences.dock.bounce = true;
        alerts.preferences = Ok(preferences);
        alerts.show_if_allowed(&account, now, MessageAlertKind::ChannelMessage, || None);
        assert_eq!(backend.bounce.get(), None);
        alerts.preferences = Ok(MessageAlertPreferences {
            paused_until: Some(now.timestamp() + 60),
            ..preferences
        });
        alerts.show_if_allowed(
            &account,
            now,
            MessageAlertKind::MentionOrDirectMessage,
            || None,
        );
        assert_eq!(backend.bounce.get(), None);
        assert_eq!(backend.delivered.get(), 0);
        alerts.preferences = Ok(preferences);
        alerts.show_if_allowed(
            &account,
            now,
            MessageAlertKind::MentionOrDirectMessage,
            || None,
        );
        assert_eq!(backend.bounce.get(), Some(DockBounce::Once));
        assert_eq!(backend.delivered.get(), 1);
    }

    #[test]
    fn workspace_switch_checks_interrupted_pause_readback_and_preserves_known_failures() {
        let now = Local.with_ymd_and_hms(2099, 1, 16, 11, 0, 0).unwrap();
        let first =
            AuthenticatedAccount::new("@sam:first.test".into(), "https://first.test".into());
        let second =
            AuthenticatedAccount::new("@sam:second.test".into(), "https://second.test".into());
        let backend = Rc::new(RecordingAlerts::default());
        let mut alerts = MessageAlerts::new(backend.clone());
        let active = MessageAlertPreferences {
            enabled: true,
            ..Default::default()
        };
        let deadline = now.timestamp() + 1800;
        let change = MessageAlertChange::PauseUntil {
            requested_at: now.timestamp(),
            deadline,
        };
        alerts.switch_account(Some(first.clone()));
        alerts.apply_loaded_preferences(Ok(active));
        alerts.operation = Some(MessageAlertOperation {
            _task: Task::ready(()),
            kind: MessageAlertOperationKind::SavePause(change),
        });
        alerts.switch_account(Some(second.clone()));
        alerts.apply_loaded_preferences(Ok(active));
        alerts.show_if_allowed(
            &second,
            now,
            MessageAlertKind::MentionOrDirectMessage,
            || None,
        );
        assert_eq!(backend.delivered.get(), 1);
        assert_eq!(alerts.failed_change(), None);

        alerts.switch_account(Some(first.clone()));
        alerts.apply_loaded_preferences(Err(MessageAlertReadError::Unavailable));
        assert_eq!(
            alerts.discardable_pause(),
            Some((change, "Discard unconfirmed pause"))
        );
        alerts.apply_loaded_preferences(Ok(active));
        alerts.show_if_allowed(
            &first,
            now,
            MessageAlertKind::MentionOrDirectMessage,
            || None,
        );
        assert_eq!(backend.delivered.get(), 1);
        assert!(!alerts.can_start_change(change));

        alerts.apply_loaded_preferences(Ok(MessageAlertPreferences {
            paused_until: Some(deadline),
            ..active
        }));
        assert_eq!(alerts.failed_change(), None);
        assert!(alerts.incoming_preferences(&first, now).is_none());

        alerts.failure = Some(MessageAlertChangeFailure::Storage(change));
        alerts.switch_account(Some(second));
        assert_eq!(alerts.failed_change(), None);
        alerts.switch_account(Some(first));
        alerts.apply_loaded_preferences(Ok(active));
        assert_eq!(alerts.failed_change(), Some(change));
        assert!(alerts.can_start_change(change));
    }

    #[test]
    fn failed_opt_out_retains_the_original_failed_pause_on_workspace_switch() {
        let now = Local.with_ymd_and_hms(2099, 1, 16, 11, 0, 0).unwrap();
        let first =
            AuthenticatedAccount::new("@sam:first.test".into(), "https://first.test".into());
        let second =
            AuthenticatedAccount::new("@sam:second.test".into(), "https://second.test".into());
        let mut alerts = MessageAlerts::new(Rc::new(RecordingAlerts::default()));
        let original = MessageAlertPreferences {
            enabled: true,
            ..Default::default()
        };
        let pause = MessageAlertChange::PauseUntil {
            requested_at: now.timestamp(),
            deadline: now.timestamp() + 1800,
        };
        let opt_out = MessageAlertChange::Enabled(false);

        alerts.switch_account(Some(first.clone()));
        alerts.apply_loaded_preferences(Ok(original));
        assert!(matches!(
            alerts.write_failure(opt_out, Ok(original)),
            MessageAlertChangeFailure::Storage(change) if change == opt_out
        ));
        alerts.failure = Some(alerts.write_failure(pause, Ok(original)));
        assert!(alerts.can_start_change(opt_out));
        alerts.failure = Some(alerts.write_failure(opt_out, Ok(original)));

        alerts.switch_account(Some(second.clone()));
        alerts.apply_loaded_preferences(Ok(original));
        assert!(alerts.incoming_preferences(&second, now).is_some());
        alerts.switch_account(Some(first.clone()));
        alerts.apply_loaded_preferences(Ok(original));
        assert!(alerts.incoming_preferences(&first, now).is_none());
        assert_eq!(
            alerts.discardable_pause(),
            Some((pause, "Discard unsaved pause"))
        );
        assert!(alerts.can_start_change(opt_out));
        assert_eq!(alerts.current_preferences(), Some(original));
    }

    #[test]
    fn deferred_alerts_use_the_time_and_account_at_submission() {
        let eligible = Local.with_ymd_and_hms(2026, 1, 16, 16, 59, 0).unwrap();
        let quiet = Local.with_ymd_and_hms(2026, 1, 16, 17, 0, 0).unwrap();
        let clock = Cell::new(eligible);
        let account =
            AuthenticatedAccount::new("@sam:first.test".into(), "https://first.test".into());
        let next =
            AuthenticatedAccount::new("@sam:second.test".into(), "https://second.test".into());
        let backend = Rc::new(RecordingAlerts::default());
        let mut alerts = MessageAlerts::new(backend.clone());
        alerts.account = Some(account.clone());
        let preferences = MessageAlertPreferences {
            enabled: true,
            working_hours: WorkingHours::new(9 * 60, 17 * 60),
            sound: MessageAlertSound::SystemDefault,
            ..MessageAlertPreferences::default()
        };
        alerts.preferences = Ok(preferences);
        let awaiting_submission = |alerts: &MessageAlerts| {
            alerts.show_if_allowed(
                &account,
                clock.get(),
                MessageAlertKind::ChannelMessage,
                || None,
            );
        };
        awaiting_submission(&alerts);
        assert_eq!(backend.delivered.get(), 1);
        assert_eq!(backend.sound.get(), Some(MessageAlertSound::SystemDefault));

        clock.set(quiet);
        awaiting_submission(&alerts);
        assert_eq!(backend.delivered.get(), 1);

        clock.set(eligible);
        alerts.preferences = Ok(MessageAlertPreferences {
            paused_until: Some(quiet.timestamp()),
            ..preferences
        });
        awaiting_submission(&alerts);
        assert_eq!(backend.delivered.get(), 1);

        alerts.preferences = Ok(preferences);
        alerts.account = Some(next.clone());
        awaiting_submission(&alerts);
        assert_eq!(backend.delivered.get(), 1);
        alerts.show_if_allowed(&next, clock.get(), MessageAlertKind::ChannelMessage, || {
            None
        });
        assert_eq!(backend.delivered.get(), 2);
    }

    #[test]
    fn incoming_message_privacy_and_mute_apply_at_delivery() {
        let now = Local.with_ymd_and_hms(2099, 1, 16, 11, 0, 0).unwrap();
        let account =
            AuthenticatedAccount::new("@sam:example.test".into(), "https://example.test".into());
        let backend = Rc::new(RecordingAlerts::default());
        let mut alerts = MessageAlerts::new(backend.clone());
        alerts.account = Some(account.clone());
        let preferences = MessageAlertPreferences {
            enabled: true,
            sound: MessageAlertSound::Custom(matrix_workspace_core::SummitSound::Beacon),
            ..Default::default()
        };
        alerts.preferences = Ok(preferences);
        alerts.show_if_allowed(&account, now, MessageAlertKind::ChannelMessage, || {
            panic!("a private banner must not request the excerpt")
        });
        assert_eq!(backend.delivered.get(), 1);
        assert_eq!(
            backend.sound.get(),
            Some(MessageAlertSound::Custom(
                matrix_workspace_core::SummitSound::Beacon
            ))
        );
        assert!(backend.preview.borrow().is_none());

        alerts.preferences = Ok(MessageAlertPreferences {
            show_preview: true,
            mute_sounds: true,
            ..preferences
        });
        alerts.show_if_allowed(&account, now, MessageAlertKind::ChannelMessage, || {
            Some("Synthetic preview".into())
        });
        assert_eq!(backend.delivered.get(), 2);
        assert_eq!(backend.sound.get(), Some(MessageAlertSound::Silent));
        assert_eq!(
            backend.preview.borrow().as_deref(),
            Some("Synthetic preview")
        );

        alerts.show_if_allowed(&account, now, MessageAlertKind::ChannelMessage, || None);
        assert_eq!(backend.delivered.get(), 3);
        assert!(backend.preview.borrow().is_none());
    }

    #[test]
    fn local_scope_filters_channel_messages_without_overriding_the_on_off_switch() {
        let now = Local.with_ymd_and_hms(2099, 1, 16, 11, 0, 0).unwrap();
        let account =
            AuthenticatedAccount::new("@sam:first.test".into(), "https://first.test".into());
        let backend = Rc::new(RecordingAlerts::default());
        let mut alerts = MessageAlerts::new(backend.clone());
        alerts.account = Some(account.clone());
        let filtered = MessageAlertPreferences {
            enabled: true,
            scope: MessageAlertScope::MentionsAndDirectMessages,
            ..Default::default()
        };
        alerts.preferences = Ok(filtered);
        alerts.show_if_allowed(&account, now, MessageAlertKind::ChannelMessage, || None);
        assert_eq!(backend.delivered.get(), 0);
        alerts.show_if_allowed(
            &account,
            now,
            MessageAlertKind::MentionOrDirectMessage,
            || None,
        );
        assert_eq!(backend.delivered.get(), 1);
        alerts.preferences = Ok(MessageAlertPreferences {
            enabled: false,
            ..filtered
        });
        alerts.show_if_allowed(
            &account,
            now,
            MessageAlertKind::MentionOrDirectMessage,
            || None,
        );
        assert_eq!(backend.delivered.get(), 1);
    }

    #[test]
    fn a_conflicted_retry_stays_quiet_after_the_shorter_saved_pause_ends() {
        let account =
            AuthenticatedAccount::new("@sam:first.test".into(), "https://first.test".into());
        let requested_at = Local.with_ymd_and_hms(2099, 1, 16, 11, 0, 0).unwrap();
        let day = requested_at.timestamp();
        let stored_deadline = day + 30 * 60;
        let after = Local.timestamp_opt(stored_deadline + 1, 0).unwrap();
        let original = MessageAlertChange::PauseUntil {
            requested_at: day,
            deadline: day + 120 * 60,
        };
        let backend = Rc::new(RecordingAlerts::default());
        let mut alerts = MessageAlerts::new(backend.clone());
        alerts.account = Some(account.clone());
        alerts.preferences = Ok(MessageAlertPreferences {
            enabled: true,
            paused_until: Some(stored_deadline),
            ..Default::default()
        });
        assert!(alerts.pause_conflict(original) == MessageAlertChangeFailure::ConflictingPause);
        alerts.failure = Some(MessageAlertChangeFailure::Storage(original));
        assert!(alerts.can_start_change(original));
        alerts.failure = Some(alerts.pause_conflict(original));
        assert!(!alerts.can_start_change(original));
        assert!(alerts.can_start_change(MessageAlertChange::Enabled(false)));
        assert_eq!(
            alerts.discardable_pause(),
            Some((original, "Discard unsaved pause"))
        );
        alerts.show_if_allowed(&account, after, MessageAlertKind::ChannelMessage, || None);
        assert_eq!(backend.delivered.get(), 0);
        assert_eq!(alerts.failed_change(), Some(original));
        alerts.failure = None;
        alerts.show_if_allowed(&account, after, MessageAlertKind::ChannelMessage, || None);
        assert_eq!(backend.delivered.get(), 1);
        assert_eq!(
            alerts.current_preferences().unwrap().paused_until,
            Some(stored_deadline)
        );
    }
}
