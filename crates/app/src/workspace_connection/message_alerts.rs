use std::rc::Rc;

use chrono::{DateTime, Local, Timelike as _};

use gpui_kit::{
    AnyElement, App, Context, Entity, IntoElement, Role, Task, TestSupportExt as _,
    component::{
        ActiveTheme as _, Disableable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlertBackend, MessageAlertFuture, MessageAlertPermission,
    MessageAlertPreferences, WorkingHours,
};

use super::WorkspaceConnection;
use crate::design::tokens::{color, space, typography};

const LOCAL_ALERTS_UNAVAILABLE: &str = "Message alerts are unavailable on this device.";

pub(super) struct MessageAlerts {
    backend: Rc<dyn MessageAlertBackend>,
    account: Option<AuthenticatedAccount>,
    preferences: Option<MessageAlertPreferences>,
    operation: Option<Task<()>>,
    save_failed: bool,
}

impl MessageAlerts {
    pub(super) fn new(backend: Rc<dyn MessageAlertBackend>) -> Self {
        Self {
            backend,
            account: None,
            preferences: None,
            operation: None,
            save_failed: false,
        }
    }

    fn status(&self, permission: MessageAlertPermission) -> (&'static str, &'static str) {
        match (
            self.operation.is_some(),
            self.save_failed,
            self.preferences,
            permission,
        ) {
            (true, _, _, _) => ("Updating…", "Updating notification settings…"),
            (_, true, _, _) => (
                "Save failed",
                "Could not save your notification choice. Try again.",
            ),
            (_, _, None, _) => ("Load failed", "Could not load your notification choice."),
            (_, _, _, MessageAlertPermission::Blocked) => (
                "Blocked",
                "Notifications are blocked in your device or browser settings.",
            ),
            (_, _, _, MessageAlertPermission::RequiresInstalledApp) => (
                "Unavailable",
                "Open the installed Mac app to enable notifications.",
            ),
            (_, _, _, MessageAlertPermission::Unavailable) => {
                ("Unavailable", LOCAL_ALERTS_UNAVAILABLE)
            }
            (_, _, Some(preferences), MessageAlertPermission::Granted) if preferences.enabled => {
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
            (_, _, Some(preferences), MessageAlertPermission::Requestable)
                if preferences.enabled =>
            {
                (
                    "Needs permission",
                    "Allow notifications to resume alerts for this account.",
                )
            }
            _ => ("Off", "Message alerts are off for this account."),
        }
    }
}

pub(super) enum MessageAlertChange {
    Enabled(bool),
    PauseUntil(Option<i64>),
    WorkingHours(Option<WorkingHours>),
}

fn outside_working_hours(preferences: MessageAlertPreferences, now: DateTime<Local>) -> bool {
    let minute = (now.hour() * 60 + now.minute()) as u16;
    preferences
        .working_hours
        .is_some_and(|hours| !hours.includes(minute))
}

impl WorkspaceConnection {
    fn active_message_alerts(&self) -> Option<&MessageAlerts> {
        let account = self.managed_account()?;
        self.message_alerts
            .as_ref()
            .filter(|alerts| alerts.account.as_ref() == Some(account))
    }

    pub(super) fn message_alert_summary(&self) -> &'static str {
        self.active_message_alerts()
            .map_or("Unavailable", |alerts| {
                let (summary, _) = alerts.status(alerts.backend.permission());
                summary
            })
    }

    pub(super) fn message_alert_preferences(&self) -> Option<MessageAlertPreferences> {
        self.active_message_alerts()?.preferences
    }

    pub(super) fn can_pause_message_alerts(&self) -> bool {
        self.active_message_alerts().is_some_and(|alerts| {
            alerts.operation.is_none()
                && alerts
                    .preferences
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
        alerts.account = account;
        alerts.preferences = None;
        alerts.operation = None;
        alerts.save_failed = false;
        self.load_message_alerts(cx);
    }

    fn load_message_alerts(&mut self, cx: &mut Context<Self>) {
        let Some(alerts) = &mut self.message_alerts else {
            return;
        };
        let Some(account) = alerts.account.clone() else {
            return;
        };
        let load = alerts.backend.load_preferences(account.clone());
        let refresh_permission = alerts.backend.refresh_permission();
        alerts.operation = Some(cx.spawn(async move |connection, cx| {
            let preferences = load.await;
            if let Some(permission) = refresh_permission {
                permission.await;
            }
            let _ = connection.update(cx, |connection, cx| {
                if let Some(alerts) = connection
                    .message_alerts
                    .as_mut()
                    .filter(|alerts| alerts.account.as_ref() == Some(&account))
                {
                    alerts.preferences = preferences;
                    alerts.operation = None;
                    cx.notify();
                }
            });
        }));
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
        let Some(mut preferences) = alerts.preferences else {
            return false;
        };
        let permission = match change {
            MessageAlertChange::Enabled(enabled) => {
                preferences.enabled = enabled;
                if !enabled {
                    preferences.paused_until = None;
                }
                enabled.then(|| alerts.backend.request_permission())
            }
            MessageAlertChange::PauseUntil(until) => {
                if until.is_some()
                    && (!preferences.enabled
                        || alerts.backend.permission() != MessageAlertPermission::Granted)
                {
                    return false;
                }
                preferences.paused_until = until;
                None
            }
            MessageAlertChange::WorkingHours(hours) => {
                preferences.working_hours = hours;
                None
            }
        };
        alerts.save_failed = false;
        let account = account.clone();
        alerts.operation = Some(cx.spawn(async move |connection, cx| {
            let permitted = match permission {
                Some(permission) => permission.await == MessageAlertPermission::Granted,
                None => true,
            };
            let save = connection
                .update(cx, |connection, _| {
                    let alerts = connection.active_message_alerts()?;
                    (permitted && alerts.account.as_ref() == Some(&account)).then(|| {
                        alerts
                            .backend
                            .save_preferences(account.clone(), preferences)
                    })
                })
                .ok()
                .flatten();
            let saved = match save {
                Some(save) => Some(save.await),
                None => None,
            };
            let _ = connection.update(cx, |connection, cx| {
                if let Some(alerts) = connection
                    .message_alerts
                    .as_mut()
                    .filter(|alerts| alerts.account.as_ref() == Some(&account))
                {
                    alerts.operation = None;
                    alerts.save_failed = saved == Some(false);
                    if saved == Some(true) {
                        alerts.preferences = Some(preferences);
                    }
                    cx.notify();
                }
            });
        }));
        cx.notify();
        true
    }

    pub(crate) fn show_message_alert(&self, account: &AuthenticatedAccount) {
        if self.managed_account() == Some(account)
            && let Some(alerts) = &self.message_alerts
            && alerts.account.as_ref() == Some(account)
            && let Some(preferences) = alerts.preferences
            && preferences.enabled
            && alerts.operation.is_none()
            && !alerts.save_failed
            && alerts.backend.permission() == MessageAlertPermission::Granted
        {
            // Compare against the clock for each delivery so pauses also expire
            // while the app or browser was suspended.
            let now = Local::now();
            if !preferences.is_paused_at(now.timestamp())
                && !outside_working_hours(preferences, now)
            {
                alerts.backend.show();
            }
        }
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

    pub(crate) fn message_alert_settings(
        connection: Option<&Entity<Self>>,
        cx: &App,
    ) -> AnyElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let Some((connection, account)) = connection.and_then(|connection| {
            connection
                .read(cx)
                .managed_account()
                .cloned()
                .map(|account| (connection, account))
        }) else {
            return div()
                .child("Sign in to a Matrix account to manage its alerts.")
                .into_any_element();
        };
        let Some(alerts) = connection.read(cx).active_message_alerts() else {
            return div().child(LOCAL_ALERTS_UNAVAILABLE).into_any_element();
        };
        let permission = alerts.backend.permission();
        let enabled = alerts
            .preferences
            .is_some_and(|preferences| preferences.enabled);
        let working = alerts.operation.is_some();
        let (_, status) = alerts.status(permission);
        let unavailable = matches!(
            permission,
            MessageAlertPermission::Blocked
                | MessageAlertPermission::Unavailable
                | MessageAlertPermission::RequiresInstalledApp
        );
        let retry = alerts.preferences.is_none();
        let resume = enabled && permission == MessageAlertPermission::Requestable;
        let turn_on = resume || !enabled;
        let stop = connection.clone();
        let connection = connection.clone();
        let stop_account = account.clone();
        let button = Button::new("toggle-message-alerts")
            .primary()
            .label(if retry {
                "Try again"
            } else if resume {
                "Allow notifications"
            } else if enabled {
                "Turn off alerts"
            } else {
                "Enable alerts"
            })
            .disabled(working || (!retry && !enabled && unavailable))
            .on_click(move |_, _, cx| {
                connection.update(cx, |connection, cx| {
                    if connection.managed_account() != Some(&account) {
                        return;
                    }
                    if retry {
                        connection.load_message_alerts(cx);
                    } else {
                        connection.change_message_alerts(
                            &account,
                            MessageAlertChange::Enabled(turn_on),
                            cx,
                        );
                    }
                })
            });
        let disable = resume.then(|| {
            Button::new("disable-message-alerts")
                .outline()
                .label("Turn off alerts")
                .disabled(working)
                .on_click(move |_, _, cx| {
                    stop.update(cx, |connection, cx| {
                        connection.change_message_alerts(
                            &stop_account,
                            MessageAlertChange::Enabled(false),
                            cx,
                        );
                    })
                })
        });
        div()
            .id("message-alert-settings")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .text_size(px(typography::BODY))
            .child(
                "Alerts say only that a new Matrix message arrived while this workspace is open.",
            )
            .child(
                div()
                    .id("message-alert-setting-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(status)
                    .text_color(rgb(palette.text_muted))
                    .child(status),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(space::SM))
                    .children(disable)
                    .child(button),
            )
            .into_any_element()
    }
}
