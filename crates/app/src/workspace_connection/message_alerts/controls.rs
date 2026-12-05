use gpui_kit::{
    Anchor, AnyElement, App, Div, Entity, IntoElement, Role, TestSupportExt as _,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _,
        button::Button,
        checkbox::Checkbox,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlertChange, MessageAlertPermission, MessageAlertReadError,
    MessageAlertScheduleField, MessageAlertSound,
};

use super::{LOCAL_ALERTS_UNAVAILABLE, MessageAlertChangeFailure, WorkspaceConnection};
use crate::design::{
    components::preference_form::{heading, hint, select_button, unavailable_checkbox},
    tokens::{
        color::{self, Palette},
        radius, space,
    },
};

pub(crate) struct MessageAlertControls {
    pub delivery: AnyElement,
    pub warning: Option<Div>,
    pub sound: AnyElement,
}

impl WorkspaceConnection {
    pub(crate) fn message_alert_settings(
        connection: Option<&Entity<Self>>,
        cx: &App,
    ) -> MessageAlertControls {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let Some((connection, account)) = connection.and_then(|connection| {
            connection
                .read(cx)
                .managed_account()
                .cloned()
                .map(|account| (connection, account))
        }) else {
            return unavailable("Sign in to manage notifications on this device.", palette);
        };
        let Some(alerts) = connection.read(cx).active_message_alerts() else {
            return unavailable(LOCAL_ALERTS_UNAVAILABLE, palette);
        };
        let permission = alerts.backend.permission();
        let read = alerts.current_read();
        let preferences = read.ok();
        let invalid_schedule = match read {
            Err(MessageAlertReadError::InvalidSchedule(problem)) => Some(problem),
            _ => None,
        };
        let failed_change = alerts.failed_change();
        let discard = alerts.discardable_pause();
        let enabled = preferences.is_some_and(|preferences| preferences.enabled);
        let working = alerts.operation.is_some();
        let (summary, status) = alerts.status(permission, read);
        let unavailable = matches!(
            permission,
            MessageAlertPermission::Blocked
                | MessageAlertPermission::Unavailable
                | MessageAlertPermission::RequiresInstalledApp
        );
        let retry_load = preferences.is_none() && failed_change.is_none();
        let resume = enabled && permission == MessageAlertPermission::Requestable;
        let recover = retry_load || failed_change.is_some() || resume;
        let permission_problem =
            !working && failed_change.is_none() && preferences.is_some() && unavailable;
        let repair_connection = connection.clone();
        let repair_account = account.clone();
        let repairs = [
            (
                MessageAlertScheduleField::Pause,
                "repair-notification-pause",
                "Reset saved pause",
            ),
            (
                MessageAlertScheduleField::WorkingHours,
                "repair-notification-hours",
                "Reset working hours",
            ),
        ]
        .into_iter()
        .filter_map(|(field, id, label)| {
            invalid_schedule
                .filter(|problem| problem.contains(field))
                .map(|_| {
                    let connection = repair_connection.clone();
                    let account = repair_account.clone();
                    Button::new(id)
                        .outline()
                        .label(label)
                        .disabled(working)
                        .on_click(move |_, _, cx| {
                            connection.update(cx, |connection, cx| {
                                connection.repair_message_alert_schedule(&account, field, cx);
                            })
                        })
                })
        });
        let sound = sound_selector(
            preferences.map(|prefs| prefs.sound),
            !working && failed_change.is_none(),
            connection,
            &account,
            palette,
        );
        let delivery = (!recover).then(|| {
            let connection = connection.clone();
            let account = account.clone();
            Checkbox::new("toggle-message-alerts")
                .small()
                .label(device_label())
                .checked(enabled)
                .disabled(working || (!enabled && unavailable))
                .on_change(move |enabled, _, cx| {
                    connection.update(cx, |state, cx| {
                        state.change_message_alerts(
                            &account,
                            MessageAlertChange::Enabled(*enabled),
                            cx,
                        );
                    });
                })
        });
        let stop = connection.clone();
        let connection = connection.clone();
        let stop_account = account.clone();
        let recovery = (recover && (invalid_schedule.is_none() || discard.is_some())).then(|| {
            Button::new("toggle-message-alerts")
                .outline()
                .compact()
                .label(if let Some((_, label)) = discard {
                    label
                } else if resume && failed_change.is_none() {
                    "Allow notifications"
                } else {
                    "Try again"
                })
                .disabled(working)
                .on_click(move |_, _, cx| {
                    connection.update(cx, |connection, cx| {
                        if connection.managed_account() != Some(&account) {
                            return;
                        }
                        // A stale Retry button cannot grant consent to discard.
                        if connection.failed_message_alert_change() != failed_change
                            || connection.discardable_pause() != discard
                        {
                            cx.notify();
                            return;
                        }
                        if let Some((change, _)) = discard {
                            connection.discard_unsaved_pause(&account, change, cx);
                        } else if let Some(change) = failed_change {
                            connection.change_message_alerts(&account, change, cx);
                        } else if retry_load {
                            connection.load_message_alerts(cx);
                        } else if resume {
                            connection.change_message_alerts(
                                &account,
                                MessageAlertChange::Enabled(true),
                                cx,
                            );
                        }
                    })
                })
        });
        let retry_opt_out = matches!(
            alerts.failure,
            Some(MessageAlertChangeFailure::OptOutFailedWithConflictedPause(
                _
            ))
        );
        let disable =
            (retry_opt_out || (enabled && (resume || failed_change.is_some()))).then(|| {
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
        let status_line = || {
            div()
                .id("message-alert-setting-status")
                .test_support()
                .role(Role::Status)
                .aria_label(status)
                .child(status)
        };
        let warning = permission_problem.then(|| {
            div()
                .flex()
                .items_start()
                .gap(px(space::SM))
                .rounded(px(radius::MD))
                .bg(rgb(palette.warning_soft))
                .p(px(space::MD))
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .small()
                        .flex_shrink_0()
                        .text_color(rgb(palette.warning)),
                )
                .child(
                    div()
                        .min_w_0()
                        .child(heading("Check your notification permissions"))
                        .child(status_line()),
                )
        });
        let delivery = div()
            .id("message-alert-settings")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .children(delivery)
            .children(
                (!permission_problem && !matches!(summary, "On" | "Off"))
                    .then(|| status_line().text_color(rgb(palette.text_muted))),
            )
            .children(alerts.repair_status.map(|repair_status| {
                div()
                    .id("notification-repair-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(repair_status)
                    .text_color(rgb(palette.text_muted))
                    .child(repair_status)
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(space::SM))
                    .children(recovery)
                    .children(disable)
                    .children(repairs),
            )
            .into_any_element();
        MessageAlertControls {
            delivery,
            warning,
            sound,
        }
    }
}

fn device_label() -> &'static str {
    if cfg!(target_family = "wasm") {
        "Browser notifications"
    } else {
        "Desktop notifications"
    }
}

fn unavailable(message: &'static str, palette: Palette) -> MessageAlertControls {
    MessageAlertControls {
        delivery: div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(unavailable_checkbox("device-alerts-unavailable").label(device_label()))
            .child(hint(message, palette))
            .into_any_element(),
        warning: None,
        sound: select_button("notify-sound-message", "Unavailable", palette)
            .accessibility_label("Sound for new messages: unavailable")
            .disabled(true)
            .into_any_element(),
    }
}

fn sound_selector(
    sound: Option<MessageAlertSound>,
    can_save: bool,
    connection: &Entity<WorkspaceConnection>,
    account: &AuthenticatedAccount,
    palette: Palette,
) -> AnyElement {
    let value = sound.map_or("Unavailable", sound_label);
    let button = select_button("notify-sound-message", value, palette)
        .accessibility_label(format!("Sound for new messages: {value}"));
    let Some(saved) = sound.filter(|_| can_save) else {
        return button.disabled(true).into_any_element();
    };
    let connection = connection.clone();
    let account = account.clone();
    button
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
            [MessageAlertSound::SystemDefault, MessageAlertSound::Silent]
                .into_iter()
                .fold(
                    menu.accessibility_label("Sound for new messages"),
                    |menu, sound| {
                        let connection = connection.clone();
                        let account = account.clone();
                        menu.item(
                            PopupMenuItem::new(sound_label(sound))
                                .checked(sound == saved)
                                .disabled(sound == saved)
                                .on_click(move |_, _, cx| {
                                    connection.update(cx, |state, cx| {
                                        if state
                                            .message_alert_preferences()
                                            .map(|prefs| prefs.sound)
                                            == Some(saved)
                                        {
                                            state.change_message_alerts(
                                                &account,
                                                MessageAlertChange::Sound(sound),
                                                cx,
                                            );
                                        }
                                    })
                                }),
                        )
                    },
                )
        })
        .into_any_element()
}

fn sound_label(sound: MessageAlertSound) -> &'static str {
    match sound {
        MessageAlertSound::Silent => "Silent",
        MessageAlertSound::SystemDefault => "System default",
    }
}
