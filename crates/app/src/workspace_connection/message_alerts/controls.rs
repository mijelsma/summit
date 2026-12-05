use gpui_kit::{
    Anchor, AnyElement, App, Div, Entity, IntoElement, Role, TestSupportExt as _,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Side, Sizable as _,
        button::Button,
        checkbox::Checkbox,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlertChange, MessageAlertPermission, MessageAlertPreferences,
    MessageAlertReadError, MessageAlertScheduleField, MessageAlertScope, MessageAlertSound,
};

use super::{LOCAL_ALERTS_UNAVAILABLE, MessageAlertChangeFailure, WorkspaceConnection};
use crate::design::{
    components::preference_form::{heading, hint, select_button, unavailable_checkbox},
    tokens::{
        color::{self, Palette},
        dimension, radius, space,
    },
};

pub(crate) struct MessageAlertControls {
    pub delivery: AnyElement,
    pub warning: Option<Div>,
    pub sound: AnyElement,
    pub scope: AnyElement,
    pub example: Button,
    pub show_preview: Checkbox,
    pub mute_sounds: Checkbox,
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
        let editor = preferences
            .filter(|_| !working && failed_change.is_none())
            .map(|_| (connection, &account));
        let sound = SOUND_SELECTOR.render(preferences, editor, palette);
        let scope = SCOPE_SELECTOR.render(preferences, editor, palette);
        let show_preview = preview_checkbox()
            .checked(preferences.is_some_and(|preferences| preferences.show_preview));
        let mute_sounds =
            mute_checkbox().checked(preferences.is_some_and(|preferences| preferences.mute_sounds));
        let example = example_button()
            .disabled(preferences.is_none() || !alerts.can_show_example(permission))
            .on_click({
                let connection = connection.clone();
                let account = account.clone();
                move |_, _, cx| connection.read(cx).show_message_alert_example(&account)
            });
        let show_preview = preference_toggle(show_preview, editor, MessageAlertChange::ShowPreview);
        let mute_sounds = preference_toggle(mute_sounds, editor, MessageAlertChange::MuteSounds);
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
            scope,
            example,
            show_preview,
            mute_sounds,
        }
    }
}

fn example_button() -> Button {
    Button::new("notify-test-banner")
        .outline()
        .compact()
        .self_start()
        .label("Show an example")
}

fn preview_checkbox() -> Checkbox {
    Checkbox::new("notify-message-preview")
        .small()
        .label("Include a message preview for unencrypted chats")
}

fn mute_checkbox() -> Checkbox {
    Checkbox::new("notify-mute-sounds")
        .small()
        .label("Mute all messaging sounds")
}

fn preference_toggle(
    checkbox: Checkbox,
    editor: Option<(&Entity<WorkspaceConnection>, &AuthenticatedAccount)>,
    change: fn(bool) -> MessageAlertChange,
) -> Checkbox {
    let Some((connection, account)) = editor else {
        return checkbox.disabled(true);
    };
    let connection = connection.clone();
    let account = account.clone();
    checkbox.on_change(move |checked, _, cx| {
        connection.update(cx, |connection, cx| {
            connection.change_message_alerts(&account, change(*checked), cx);
        });
    })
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
        sound: SOUND_SELECTOR.render(None, None, palette),
        scope: SCOPE_SELECTOR.render(None, None, palette),
        example: example_button().disabled(true),
        show_preview: preview_checkbox().disabled(true),
        mute_sounds: mute_checkbox().disabled(true),
    }
}

struct AlertChoice {
    change: MessageAlertChange,
    label: &'static str,
    detail: Option<&'static str>,
}

#[derive(Clone, Copy)]
struct AlertSelector {
    id: &'static str,
    title: &'static str,
    placeholder: &'static str,
    icon: Option<IconName>,
    get: fn(MessageAlertPreferences) -> MessageAlertChange,
    choices: &'static [AlertChoice],
}

const SOUND_SELECTOR: AlertSelector = AlertSelector {
    id: "notify-sound-message",
    title: "Sound for new messages",
    placeholder: "Choose a sound",
    icon: None,
    get: |prefs| MessageAlertChange::Sound(prefs.sound),
    choices: &[
        AlertChoice {
            change: MessageAlertChange::Sound(MessageAlertSound::SystemDefault),
            label: "System default",
            detail: None,
        },
        AlertChoice {
            change: MessageAlertChange::Sound(MessageAlertSound::Silent),
            label: "Silent",
            detail: None,
        },
    ],
};

const SCOPE_SELECTOR: AlertSelector = AlertSelector {
    id: "notify-default",
    title: "What to notify you about",
    placeholder: "Choose which messages to follow",
    icon: Some(IconName::Bell),
    get: |prefs| MessageAlertChange::Scope(prefs.scope),
    choices: &[
        AlertChoice {
            change: MessageAlertChange::Scope(MessageAlertScope::Everything),
            label: "Everything",
            detail: None,
        },
        AlertChoice {
            change: MessageAlertChange::Scope(MessageAlertScope::MentionsAndDirectMessages),
            label: "Mentions and direct messages",
            detail: Some("Mentions of you or the room, plus DMs"),
        },
    ],
};

impl AlertSelector {
    fn render(
        self,
        preferences: Option<MessageAlertPreferences>,
        editor: Option<(&Entity<WorkspaceConnection>, &AuthenticatedAccount)>,
        palette: Palette,
    ) -> AnyElement {
        let saved = preferences.map(self.get);
        let value = self
            .choices
            .iter()
            .find(|choice| Some(choice.change) == saved)
            .map_or(self.placeholder, |choice| choice.label);
        let button = select_button(self.id, value, palette)
            .accessibility_label(format!("{}: {value}", self.title))
            .when_some(self.icon, |button, icon| button.icon(icon));
        let Some((connection, account)) = editor else {
            return button.disabled(true).into_any_element();
        };
        let connection = connection.clone();
        let account = account.clone();
        button
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, window, _| {
                let width = (window.viewport_size().width - px(space::XL + space::LG))
                    .clamp(px(1.), px(dimension::PREFERENCES_SELECT_WIDTH));
                self.choices.iter().fold(
                    menu.accessibility_label(self.title)
                        .min_w(width)
                        .max_w(width)
                        .check_side(Side::Right),
                    |menu, choice| {
                        let item = if let Some(detail) = choice.detail {
                            PopupMenuItem::element(move |_, _| {
                                div()
                                    .flex()
                                    .flex_col()
                                    .py(px(space::XS))
                                    .child(choice.label)
                                    .child(
                                        div()
                                            .text_size(px(crate::design::tokens::typography::META))
                                            .child(detail),
                                    )
                            })
                            .accessibility_label(choice.label)
                        } else {
                            PopupMenuItem::new(choice.label)
                        };
                        let connection = connection.clone();
                        let account = account.clone();
                        menu.item(
                            item.when_some(self.icon, |item, icon| item.icon(Icon::new(icon)))
                                .checked(Some(choice.change) == saved)
                                .on_click(move |_, _, cx| {
                                    connection.update(cx, |state, cx| {
                                        let current =
                                            state.message_alert_preferences().map(self.get);
                                        if current == saved && current != Some(choice.change) {
                                            state.change_message_alerts(
                                                &account,
                                                choice.change,
                                                cx,
                                            );
                                        }
                                    });
                                }),
                        )
                    },
                )
            })
            .into_any_element()
    }
}
