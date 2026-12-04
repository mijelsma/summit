use std::rc::Rc;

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
use matrix_workspace_core::{AuthenticatedAccount, MessageAlertBackend, MessageAlertPermission};

use super::WorkspaceConnection;
use crate::design::tokens::{color, space, typography};

const LOCAL_ALERTS_UNAVAILABLE: &str = "Message alerts are unavailable on this device.";

pub(super) struct MessageAlerts {
    backend: Rc<dyn MessageAlertBackend>,
    account: Option<AuthenticatedAccount>,
    enabled: Option<bool>,
    operation: Option<Task<()>>,
    save_failed: bool,
}

impl MessageAlerts {
    pub(super) fn new(backend: Rc<dyn MessageAlertBackend>) -> Self {
        Self {
            backend,
            account: None,
            enabled: None,
            operation: None,
            save_failed: false,
        }
    }

    fn status(&self, permission: MessageAlertPermission) -> (&'static str, &'static str) {
        match (
            self.operation.is_some(),
            self.save_failed,
            self.enabled,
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
            (_, _, Some(true), MessageAlertPermission::Granted) => {
                ("On", "Message alerts are on for this account.")
            }
            (_, _, Some(true), MessageAlertPermission::Requestable) => (
                "Needs permission",
                "Allow notifications to resume alerts for this account.",
            ),
            _ => ("Off", "Message alerts are off for this account."),
        }
    }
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
        alerts.enabled = None;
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
        let load = alerts.backend.load_enabled(account.clone());
        let refresh_permission = alerts.backend.refresh_permission();
        alerts.operation = Some(cx.spawn(async move |connection, cx| {
            let enabled = load.await;
            refresh_permission.await;
            let _ = connection.update(cx, |connection, cx| {
                if let Some(alerts) = connection
                    .message_alerts
                    .as_mut()
                    .filter(|alerts| alerts.account.as_ref() == Some(&account))
                {
                    alerts.enabled = enabled;
                    alerts.operation = None;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn change_message_alerts(&mut self, enable: bool, cx: &mut Context<Self>) {
        let Some(account) = self.managed_account().cloned() else {
            return;
        };
        let Some(alerts) = self.message_alerts.as_mut().filter(|alerts| {
            alerts.account.as_ref() == Some(&account) && alerts.operation.is_none()
        }) else {
            return;
        };
        let permission = enable.then(|| alerts.backend.request_permission());
        alerts.save_failed = false;
        alerts.operation = Some(cx.spawn(async move |connection, cx| {
            let permitted = match permission {
                Some(permission) => permission.await == MessageAlertPermission::Granted,
                None => true,
            };
            let save = connection
                .update(cx, |connection, _| {
                    if !permitted || connection.managed_account() != Some(&account) {
                        return None;
                    }
                    Some(
                        connection
                            .message_alerts
                            .as_ref()?
                            .backend
                            .save_enabled(account.clone(), enable),
                    )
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
                        alerts.enabled = Some(enable);
                    }
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    pub(crate) fn show_message_alert(&self, account: &AuthenticatedAccount) {
        if self.managed_account() == Some(account)
            && let Some(alerts) = &self.message_alerts
            && alerts.account.as_ref() == Some(account)
            && alerts.enabled == Some(true)
            && alerts.operation.is_none()
            && !alerts.save_failed
            && alerts.backend.permission() == MessageAlertPermission::Granted
        {
            alerts.backend.show();
        }
    }

    pub(crate) fn refresh_message_alert_permission(&self, cx: &mut Context<Self>) {
        let Some(alerts) = self
            .message_alerts
            .as_ref()
            .filter(|alerts| self.managed_account().is_some() && alerts.operation.is_none())
        else {
            return;
        };
        let permission = alerts.backend.refresh_permission();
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
        let enabled = alerts.enabled == Some(true);
        let working = alerts.operation.is_some();
        let (_, status) = alerts.status(permission);
        let unavailable = matches!(
            permission,
            MessageAlertPermission::Blocked
                | MessageAlertPermission::Unavailable
                | MessageAlertPermission::RequiresInstalledApp
        );
        let retry = alerts.enabled.is_none();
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
                        connection.change_message_alerts(turn_on, cx);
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
                        if connection.managed_account() == Some(&stop_account) {
                            connection.change_message_alerts(false, cx);
                        }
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
