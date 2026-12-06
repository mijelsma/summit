mod checkboxes;
mod sounds;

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
    AuthenticatedAccount, CallRingtone, MessageAlertChange, MessageAlertPermission,
    MessageAlertPreferences, MessageAlertReadError, MessageAlertScheduleField, MessageAlertScope,
    MessageAlertSound, NotificationSoundEvent, SummitSound,
};

use self::{
    checkboxes::{MUTE_SOUNDS, SHOW_PREVIEW, dock_checkboxes},
    sounds::sound_fields,
};
use super::{
    LOCAL_ALERTS_UNAVAILABLE, MessageAlertChangeFailure, MessageAlerts, WorkspaceConnection,
};
use crate::design::{
    components::preference_form::{
        heading, hint, select_button, select_width, unavailable_checkbox,
    },
    tokens::{
        color::{self, Palette},
        dimension, radius, space, typography,
    },
};

pub(crate) struct MessageAlertControls {
    pub delivery: AnyElement,
    pub warning: Option<Div>,
    pub sounds: Div,
    pub scope: AnyElement,
    pub example: Button,
    pub example_status: Option<AnyElement>,
    pub show_preview: Checkbox,
    pub mute_sounds: Checkbox,
    pub dock: Option<Div>,
}

impl WorkspaceConnection {
    pub(crate) fn notification_preview_preference(
        connection: Option<&Entity<Self>>,
        cx: &App,
    ) -> Checkbox {
        let Some(connection) = connection else {
            return SHOW_PREVIEW.render(None, None);
        };
        let state = connection.read(cx);
        let (Some(account), Some(alerts)) =
            (state.managed_account(), state.active_message_alerts())
        else {
            return SHOW_PREVIEW.render(None, None);
        };
        let preferences = alerts.current_read().ok();
        SHOW_PREVIEW.render(preferences, alerts.editor(preferences, connection, account))
    }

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
        let editor = alerts.editor(preferences, connection, &account);
        let sounds = sound_fields(preferences, editor, alerts.sound_preview.as_ref(), palette);
        let scope = SCOPE_SELECTOR.render(preferences, editor, palette);
        let show_preview = SHOW_PREVIEW.render(preferences, editor);
        let mute_sounds = MUTE_SOUNDS.render(preferences, editor);
        let dock = if alerts.backend.dock().is_some() {
            Some(dock_checkboxes(preferences, editor))
        } else {
            unavailable_dock_checkboxes()
        };
        let example = example_button()
            .disabled(preferences.is_none() || !alerts.can_show_example(permission))
            .on_click({
                let connection = connection.clone();
                let account = account.clone();
                move |_, _, cx| {
                    connection.update(cx, |connection, cx| {
                        connection.show_message_alert_example(&account, cx)
                    })
                }
            });
        let example_status = alerts.example_status().map(|message| {
            hint(message, palette)
                .id("notify-test-banner-status")
                .test_support()
                .role(Role::Status)
                .aria_label(message)
                .into_any_element()
        });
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
            Some(MessageAlertChangeFailure::OptOutFailedWithUnresolvedPause(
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
            sounds,
            scope,
            example,
            example_status,
            show_preview,
            mute_sounds,
            dock,
        }
    }
}

impl MessageAlerts {
    fn editor<'a>(
        &self,
        preferences: Option<MessageAlertPreferences>,
        connection: &'a Entity<WorkspaceConnection>,
        account: &'a AuthenticatedAccount,
    ) -> Option<(&'a Entity<WorkspaceConnection>, &'a AuthenticatedAccount)> {
        preferences
            .filter(|_| self.operation.is_none() && self.failed_change().is_none())
            .map(|_| (connection, account))
    }
}

fn example_button() -> Button {
    Button::new("notify-test-banner")
        .outline()
        .compact()
        .self_start()
        .label("Show an example")
}

fn unavailable_dock_checkboxes() -> Option<Div> {
    cfg!(target_os = "macos").then(|| dock_checkboxes(None, None))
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
        sounds: sound_fields(None, None, None, palette),
        scope: SCOPE_SELECTOR.render(None, None, palette),
        example: example_button().disabled(true),
        example_status: None,
        show_preview: SHOW_PREVIEW.render(None, None),
        mute_sounds: MUTE_SOUNDS.render(None, None),
        dock: unavailable_dock_checkboxes(),
    }
}

#[derive(Clone, Copy)]
struct AlertChoice {
    change: MessageAlertChange,
    label: &'static str,
    detail: Option<&'static str>,
}

#[derive(Clone, Copy)]
enum AlertSetting {
    Sound(NotificationSoundEvent),
    Scope,
}

impl AlertSetting {
    fn saved(self, preferences: MessageAlertPreferences) -> MessageAlertChange {
        match self {
            Self::Sound(event) => MessageAlertChange::Sound(event, preferences.sound_for(event)),
            Self::Scope => MessageAlertChange::Scope(preferences.scope),
        }
    }

    fn choices(self) -> Vec<AlertChoice> {
        match self {
            Self::Sound(event) => {
                let mut choices =
                    Vec::with_capacity(SummitSound::ALL.len() + CallRingtone::ALL.len() + 2);
                choices.push(AlertChoice {
                    change: MessageAlertChange::Sound(event, MessageAlertSound::Silent),
                    label: "Silent",
                    detail: None,
                });
                if event.uses_system_notification() {
                    choices.push(AlertChoice {
                        change: MessageAlertChange::Sound(event, MessageAlertSound::SystemDefault),
                        label: "System default",
                        detail: None,
                    });
                }
                if event == NotificationSoundEvent::IncomingCall {
                    choices.extend(CallRingtone::ALL.map(|tone| AlertChoice {
                        change: MessageAlertChange::Sound(
                            event,
                            MessageAlertSound::Custom(SummitSound::Ringtone(tone)),
                        ),
                        label: tone.name(),
                        detail: None,
                    }));
                }
                choices.extend(SummitSound::ALL.map(|sound| AlertChoice {
                    change: MessageAlertChange::Sound(event, MessageAlertSound::Custom(sound)),
                    label: sound.name(),
                    detail: None,
                }));
                choices
            }
            Self::Scope => vec![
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
        }
    }
}

#[derive(Clone, Copy)]
struct AlertSelector {
    id: &'static str,
    title: &'static str,
    placeholder: &'static str,
    icon: Option<IconName>,
    setting: AlertSetting,
}

const SCOPE_SELECTOR: AlertSelector = AlertSelector {
    id: "notify-default",
    title: "What to notify you about",
    placeholder: "Choose a scope",
    icon: Some(IconName::Bell),
    setting: AlertSetting::Scope,
};

impl AlertSelector {
    fn render(
        self,
        preferences: Option<MessageAlertPreferences>,
        editor: Option<(&Entity<WorkspaceConnection>, &AuthenticatedAccount)>,
        palette: Palette,
    ) -> AnyElement {
        let saved = preferences.map(|preferences| self.setting.saved(preferences));
        let choices = self.setting.choices();
        let scrollable = matches!(self.setting, AlertSetting::Sound(_));
        let value = choices
            .iter()
            .find(|choice| Some(choice.change) == saved)
            .map_or(self.placeholder, |choice| choice.label);
        let button = select_button(self.id, value, self.icon, palette)
            .accessibility_label(format!("{}: {value}", self.title));
        let Some((connection, account)) = editor else {
            return button.disabled(true).into_any_element();
        };
        let connection = connection.clone();
        let account = account.clone();
        button
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, window, cx| {
                // On compact windows the dialog clamps to the theme's edge margins.
                let margins = (cx.theme().spacing_tokens().lg * 2.).max(px(space::XL));
                let page_gutters = px(2. * dimension::PREFERENCES_HEADER_GUTTER + space::MD + 2.);
                let width = (window.viewport_size().width - margins - page_gutters)
                    .clamp(px(1.), select_width(self.icon));
                let menu = menu
                    .accessibility_label(self.title)
                    .min_w(width)
                    .max_w(width)
                    .check_side(if self.icon.is_some() {
                        Side::Left
                    } else {
                        Side::Right
                    });
                let menu = if scrollable {
                    menu.scrollable(true)
                        .max_h(px(320.).min(window.viewport_size().height * 0.6))
                } else {
                    menu
                };
                choices.iter().copied().fold(menu, |menu, choice| {
                    let menu = match choice.change {
                        MessageAlertChange::Sound(
                            NotificationSoundEvent::IncomingCall,
                            MessageAlertSound::Custom(SummitSound::Ringtone(CallRingtone::Summit)),
                        ) => menu.label("Ringtones"),
                        MessageAlertChange::Sound(
                            NotificationSoundEvent::IncomingCall,
                            MessageAlertSound::Custom(SummitSound::Beacon),
                        ) => menu.label("Play once"),
                        _ => menu,
                    };
                    let item = self.icon.map_or_else(
                        || PopupMenuItem::new(choice.label),
                        |icon| {
                            PopupMenuItem::element(move |_, _| {
                                div()
                                    .flex()
                                    .min_w_0()
                                    .items_start()
                                    .gap(px(space::SM))
                                    .py(px(space::XS))
                                    .child(
                                        Icon::new(icon)
                                            .size(px(dimension::PREFERENCES_SELECT_ICON))
                                            .flex_shrink_0(),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .min_w_0()
                                            .text_size(px(typography::BODY))
                                            .child(choice.label)
                                            .children(choice.detail.map(|detail| {
                                                div().text_size(px(typography::META)).child(detail)
                                            })),
                                    )
                            })
                            .accessibility_label(choice.label)
                        },
                    );
                    let connection = connection.clone();
                    let account = account.clone();
                    menu.item(item.checked(Some(choice.change) == saved).on_click(
                        move |_, _, cx| {
                            connection.update(cx, |state, cx| {
                                let current = state
                                    .message_alert_preferences()
                                    .map(|preferences| self.setting.saved(preferences));
                                if current == saved && current != Some(choice.change) {
                                    state.change_message_alerts(&account, choice.change, cx);
                                }
                            });
                        },
                    ))
                })
            })
            .into_any_element()
    }
}
