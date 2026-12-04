use chrono::{Local, NaiveTime, Timelike as _};
use gpui_kit::{
    AnyElement, Context, Entity, Focusable, IntoElement, Render, Role, SharedString,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::{Input, InputState},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{AuthenticatedAccount, MessageAlertChange, WorkingHours};

use super::{WorkspaceConnection, notification_menu::minutes_from_now};
use crate::design::tokens::{color, space, typography};

const MAX_CUSTOM_MINUTES: u32 = 7 * 24 * 60;

enum ScheduleInputs {
    Minutes(Entity<InputState>),
    Hours {
        start: Entity<InputState>,
        end: Entity<InputState>,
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
        cx: &Context<NotificationScheduleDialog>,
    ) -> Result<MessageAlertChange, &'static str> {
        match self {
            Self::Minutes(input) => {
                let duration = input.read(cx).value().trim().parse::<u32>().ok();
                let minutes = duration
                    .filter(|minutes| (1..=MAX_CUSTOM_MINUTES).contains(minutes))
                    .ok_or("Enter a duration between 1 and 10,080 minutes.")?;
                Ok(MessageAlertChange::PauseUntil(Some(minutes_from_now(
                    Local::now(),
                    minutes,
                ))))
            }
            Self::Hours { start, end } => {
                let start = start.read(cx).value();
                let end = end.read(cx).value();
                if start.trim().is_empty() && end.trim().is_empty() {
                    return Ok(MessageAlertChange::WorkingHours(None));
                }
                let hours = parse_minute(start.trim())
                    .zip(parse_minute(end.trim()))
                    .and_then(|(start, end)| WorkingHours::new(start, end))
                    .ok_or(
                        "Enter two different times in 24-hour format, such as 09:00 and 17:30.",
                    )?;
                Ok(MessageAlertChange::WorkingHours(Some(hours)))
            }
        }
    }
}

struct NotificationScheduleDialog {
    connection: Entity<WorkspaceConnection>,
    account: AuthenticatedAccount,
    inputs: ScheduleInputs,
    error: Option<&'static str>,
}

impl WorkspaceConnection {
    pub(super) fn open_custom_notification_pause(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.can_pause_message_alerts() {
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
        if !self.can_edit_working_hours() {
            return;
        }
        let Some(preferences) = self.message_alert_preferences() else {
            return;
        };
        let start = cx.new(|cx| InputState::new(window, cx).placeholder("09:00"));
        let end = cx.new(|cx| InputState::new(window, cx).placeholder("17:30"));
        if let Some(hours) = preferences.working_hours {
            start.update(cx, |input, cx| {
                input.set_value(format_minute(hours.start()), window, cx)
            });
            end.update(cx, |input, cx| {
                input.set_value(format_minute(hours.end()), window, cx)
            });
        }
        self.open_notification_schedule(
            ScheduleInputs::Hours { start, end },
            "Working hours",
            window,
            cx,
        );
    }

    fn open_notification_schedule(
        &self,
        inputs: ScheduleInputs,
        title: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(account) = self.managed_account().cloned() else {
            return;
        };
        if window.has_active_dialog(cx) {
            return;
        }
        let focus = inputs.first().read(cx).focus_handle(cx);
        let connection = cx.entity();
        let form = cx.new(|_| NotificationScheduleDialog {
            connection,
            account,
            inputs,
            error: None,
        });
        window.open_dialog(cx, move |dialog, window, _| {
            let confirm = form.clone();
            dialog
                .title(title)
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(move |_, _, cx| confirm.update(cx, |form, cx| form.submit(cx)))
                .child(form.clone())
        });
        focus.focus(window, cx);
    }
}

impl NotificationScheduleDialog {
    fn submit(&mut self, cx: &mut Context<Self>) -> bool {
        let change = match self.inputs.change(cx) {
            Ok(change) => change,
            Err(error) => {
                self.error = Some(error);
                cx.notify();
                return false;
            }
        };
        if self.connection.update(cx, |state, cx| {
            state.change_message_alerts(&self.account, change, cx)
        }) {
            return true;
        }
        self.error = Some("Could not change notifications for this account.");
        cx.notify();
        false
    }
}

impl Render for NotificationScheduleDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let (fields, submit): (AnyElement, _) = match &self.inputs {
            ScheduleInputs::Minutes(input) => (field("Duration in minutes", input).into_any_element(), "Pause"),
            ScheduleInputs::Hours { start, end } => (
                div().flex().flex_col().gap(px(space::SM))
                    .child(field("Start", start))
                    .child(field("End", end))
                    .child(div().text_size(px(typography::META)).text_color(rgb(palette.text_muted))
                        .child("Applies every day in your local time. Clear both times to remove working hours."))
                    .into_any_element(),
                "Save hours",
            ),
        };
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
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("save-notification-schedule")
                            .primary()
                            .label(submit)
                            .on_click(cx.listener(|form, _, window, cx| {
                                if form.submit(cx) {
                                    window.close_dialog(cx);
                                }
                            })),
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
