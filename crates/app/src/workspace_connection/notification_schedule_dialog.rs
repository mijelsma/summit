use chrono::{Local, NaiveTime, Timelike as _};
use gpui_kit::{
    AnyElement, Context, Entity, Focusable, IntoElement, Render, Role, SharedString, Subscription,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme as _, Disableable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::{Input, InputState},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlertChange, WorkingDays, WorkingHours, WorkingTimeRange,
};

use super::{
    WorkspaceConnection, notification_menu::minutes_from_now,
    working_hours_control::WorkingHoursSlot,
};
use crate::design::tokens::{color, space, typography};

const MAX_CUSTOM_MINUTES: u32 = 7 * 24 * 60;
const PAUSE_CONFLICT: &str =
    "Notifications are already paused. Resume them from your profile menu to set a new duration.";
const DISCARD_PAUSE: &str = "Discard the unsaved pause in the Notifications menu.";

enum ScheduleInputs {
    Minutes(Entity<InputState>),
    Hours {
        start: Entity<InputState>,
        end: Entity<InputState>,
        slot: WorkingHoursSlot,
        original: Option<WorkingHours>,
    },
}

impl ScheduleInputs {
    fn first(&self) -> &Entity<InputState> {
        match self {
            Self::Minutes(input) => input,
            Self::Hours { start, .. } => start,
        }
    }

    fn change(
        &self,
        current: Option<WorkingHours>,
        cx: &Context<NotificationScheduleDialog>,
    ) -> Result<MessageAlertChange, &'static str> {
        match self {
            Self::Minutes(input) => {
                let duration = input.read(cx).value().trim().parse::<u32>().ok();
                let minutes = duration
                    .filter(|minutes| (1..=MAX_CUSTOM_MINUTES).contains(minutes))
                    .ok_or("Enter a duration between 1 and 10,080 minutes.")?;
                let now = Local::now();
                Ok(MessageAlertChange::PauseUntil {
                    requested_at: now.timestamp(),
                    deadline: minutes_from_now(now, minutes),
                })
            }
            Self::Hours {
                start,
                end,
                slot,
                original,
            } => {
                if current != *original {
                    return Err("Your working hours changed. Reopen this editor to update them.");
                }
                let start = start.read(cx).value();
                let end = end.read(cx).value();
                let range = if start.trim().is_empty() && end.trim().is_empty() {
                    None
                } else {
                    Some(
                        parse_minute(start.trim())
                            .zip(parse_minute(end.trim()))
                            .and_then(|(start, end)| WorkingTimeRange::new(start, end))
                            .ok_or(
                                "Enter two different times in 24-hour format, such as 09:00 and 17:30.",
                            )?,
                    )
                };
                Ok(MessageAlertChange::WorkingHours(
                    slot.replace(current, range),
                ))
            }
        }
    }
}

struct NotificationScheduleDialog {
    connection: Entity<WorkspaceConnection>,
    account: AuthenticatedAccount,
    inputs: ScheduleInputs,
    error: Option<&'static str>,
    pending: bool,
    _alert_updates: Subscription,
}

impl WorkspaceConnection {
    pub(super) fn open_custom_notification_pause(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.can_pause_message_alerts() && !window.has_active_dialog(cx) {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("90"));
            self.open_notification_schedule(
                ScheduleInputs::Minutes(input),
                "Pause notifications",
                window,
                cx,
            );
        }
    }

    pub(super) fn open_notification_working_hours(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(preferences) = self.message_alert_preferences() else {
            return;
        };
        let days = match preferences.working_hours {
            Some(WorkingHours::Custom(_)) => return,
            Some(WorkingHours::Repeating { days, .. }) => days,
            None => WorkingDays::EveryDay,
        };
        self.open_exact_working_hours(
            WorkingHoursSlot::Repeating(days),
            preferences.working_hours,
            window,
            cx,
        );
    }

    pub(super) fn open_exact_working_hours(
        &self,
        slot: WorkingHoursSlot,
        original: Option<WorkingHours>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_edit_working_hours()
            || self
                .message_alert_preferences()
                .map(|preferences| preferences.working_hours)
                != Some(original)
        {
            return;
        }
        let start = cx.new(|cx| InputState::new(window, cx).placeholder("09:00"));
        let end = cx.new(|cx| InputState::new(window, cx).placeholder("17:30"));
        if let Some(range) = slot.range(original) {
            start.update(cx, |input, cx| {
                input.set_value(format_minute(range.start()), window, cx)
            });
            end.update(cx, |input, cx| {
                input.set_value(format_minute(range.end()), window, cx)
            });
        }
        let title = slot.weekday().map_or_else(
            || "Working hours".into(),
            |day| SharedString::from(format!("{day} working hours")),
        );
        self.open_notification_schedule(
            ScheduleInputs::Hours {
                start,
                end,
                slot,
                original,
            },
            title,
            window,
            cx,
        );
    }

    fn open_notification_schedule(
        &self,
        inputs: ScheduleInputs,
        title: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.managed_account().cloned() else {
            return;
        };
        let title = title.into();
        let focus = inputs.first().read(cx).focus_handle(cx);
        let connection = cx.entity();
        let form = cx.new(|cx| {
            let alert_updates = cx.observe_in(
                &connection,
                window,
                |form: &mut NotificationScheduleDialog, connection, window, cx| {
                    let state = connection.read(cx);
                    if state.managed_account() != Some(&form.account) {
                        window.close_dialog(cx);
                    } else if form.pending && !state.message_alert_change_pending() {
                        form.pending = false;
                        form.error = if state.discardable_pause().is_some() {
                            Some(DISCARD_PAUSE)
                        } else if state.failed_message_alert_change().is_some() {
                            Some("Could not save your notification choice. Try again.")
                        } else {
                            state
                                .notification_pause_conflicted()
                                .then_some(PAUSE_CONFLICT)
                        };
                        if form.error.is_some() {
                            cx.notify();
                        } else {
                            window.close_dialog(cx);
                        }
                    }
                },
            );
            NotificationScheduleDialog {
                connection,
                account,
                inputs,
                error: None,
                pending: false,
                _alert_updates: alert_updates,
            }
        });
        window.open_dialog(cx, move |dialog, window, _| {
            let confirm = form.clone();
            let cancel = form.clone();
            dialog
                .title(title.clone())
                .overlay_closable(false)
                .on_cancel(move |_, _, cx| !cancel.read(cx).pending)
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(move |_, _, cx| {
                    confirm.update(cx, |form, cx| form.submit(cx));
                    false
                })
                .child(form.clone())
        });
        focus.focus(window, cx);
    }
}

impl NotificationScheduleDialog {
    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let state = self.connection.read(cx);
        let change = match state.failed_message_alert_change() {
            Some(_) if state.discardable_pause().is_some() => Err(DISCARD_PAUSE),
            Some(change) => Ok(change),
            None => self.inputs.change(
                state
                    .message_alert_preferences()
                    .and_then(|preferences| preferences.working_hours),
                cx,
            ),
        };
        match change {
            Ok(change) => {
                self.pending = self.connection.update(cx, |state, cx| {
                    state.change_message_alerts(&self.account, change, cx)
                });
                self.error = (!self.pending).then(|| {
                    let state = self.connection.read(cx);
                    if state.discardable_pause().is_some() {
                        DISCARD_PAUSE
                    } else if state.notification_pause_conflicted() {
                        PAUSE_CONFLICT
                    } else {
                        "Could not change notifications for this account."
                    }
                });
            }
            Err(error) => self.error = Some(error),
        }
        cx.notify();
    }
}

impl Render for NotificationScheduleDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let (fields, submit): (AnyElement, _) = match &self.inputs {
            ScheduleInputs::Minutes(input) => (field("Duration in minutes", input).into_any_element(), "Pause"),
            ScheduleInputs::Hours { start, end, slot, .. } => (
                div().flex().flex_col().gap(px(space::SM))
                    .child(field("Start", start))
                    .child(field("End", end))
                    .child(div().text_size(px(typography::META)).text_color(rgb(palette.text_muted))
                        .child(match slot {
                            WorkingHoursSlot::Repeating(WorkingDays::EveryDay) => "Applies every day in your local time. Clear both times to remove working hours.",
                            WorkingHoursSlot::Repeating(WorkingDays::Weekdays) => "Applies to weekdays in your local time. Clear both times to remove working hours.",
                            WorkingHoursSlot::Day(_) => "Clear both times to set this day to Off.",
                        }))
                    .into_any_element(),
                "Save hours",
            ),
        };
        let failed = self
            .connection
            .read(cx)
            .failed_message_alert_change()
            .is_some();
        div()
            .id("notification-schedule")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(fields)
            .children(self.error.map(|error| {
                div()
                    .id("notification-schedule-error")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(error)
                    .text_color(rgb(palette.danger))
                    .child(error)
            }))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(space::SM))
                    .child(
                        Button::new("cancel-notification-schedule")
                            .label("Cancel")
                            .disabled(self.pending)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("save-notification-schedule")
                            .primary()
                            .label(if self.pending {
                                "Saving…"
                            } else if failed {
                                "Try again"
                            } else {
                                submit
                            })
                            .disabled(self.pending)
                            .on_click(cx.listener(|form, _, _, cx| form.submit(cx))),
                    ),
            )
    }
}

fn field(label: &'static str, input: &Entity<InputState>) -> gpui_kit::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XS))
        .child(label)
        .child(Input::new(input).aria_label(label).w_full())
}

fn parse_minute(value: &str) -> Option<u16> {
    let time = NaiveTime::parse_from_str(value, "%H:%M").ok()?;
    Some((time.hour() * 60 + time.minute()) as u16)
}

fn format_minute(minute: u16) -> SharedString {
    format!("{:02}:{:02}", minute / 60, minute % 60).into()
}
