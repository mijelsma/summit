use gpui_kit::{
    Anchor, AnyElement, App, Entity, IntoElement, Pixels, Role, SharedString, TestSupportExt as _,
    component::{
        ActiveTheme as _, Disableable as _,
        button::Button,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{AuthenticatedAccount, MessageAlertChange, WorkingDays, WorkingHours};

use super::{WorkspaceConnection, account_switcher::account_dialog_item};
use crate::design::{
    components::preference_form::hint,
    tokens::{color, dimension, space, typography},
};

const DEFAULT_START: u16 = 9 * 60;
const DEFAULT_END: u16 = 17 * 60;

#[derive(Clone)]
struct WorkingHoursEditor {
    connection: Entity<WorkspaceConnection>,
    account: AuthenticatedAccount,
    hours: Option<WorkingHours>,
}

impl WorkingHoursEditor {
    fn schedule_item(
        &self,
        label: impl Into<SharedString>,
        target: Option<WorkingHours>,
    ) -> PopupMenuItem {
        let editor = self.clone();
        PopupMenuItem::new(label)
            .checked(target == self.hours)
            .disabled(target == self.hours)
            .on_click(move |_, _, cx| {
                editor.connection.update(cx, |state, cx| {
                    // A menu that predates an account or schedule change must
                    // not overwrite the currently loaded policy.
                    if state.can_edit_working_hours()
                        && state
                            .message_alert_preferences()
                            .map(|prefs| prefs.working_hours)
                            == Some(editor.hours)
                    {
                        state.change_message_alerts(
                            &editor.account,
                            MessageAlertChange::WorkingHours(target),
                            cx,
                        );
                    }
                });
            })
    }

    fn day_menu(&self, menu: PopupMenu) -> PopupMenu {
        let hours = self
            .hours
            .or_else(|| WorkingHours::new(DEFAULT_START, DEFAULT_END));
        [
            None,
            Some(WorkingDays::EveryDay),
            Some(WorkingDays::Weekdays),
        ]
        .into_iter()
        .fold(
            menu.accessibility_label("Notification days"),
            |menu, days| {
                let target = days.and_then(|days| hours.map(|hours| hours.with_days(days)));
                menu.item(self.schedule_item(day_label(days), target))
            },
        )
    }

    fn time_menu(&self, boundary: Boundary, hours: WorkingHours, menu: PopupMenu) -> PopupMenu {
        let current = boundary.minute(hours);
        let mut options = (0..24 * 60).step_by(30).collect::<Vec<_>>();
        if current % 30 != 0 {
            options.insert(options.partition_point(|minute| *minute < current), current);
        }
        let menu = menu
            .accessibility_label(boundary.accessible_name())
            .max_h(px(dimension::PREFERENCES_HEIGHT / 2.))
            .scrollable(true)
            .item(account_dialog_item(
                "Custom hours…",
                &self.connection,
                Some(&self.account),
                WorkspaceConnection::open_notification_working_hours,
            ))
            .separator();
        options.into_iter().fold(menu, |menu, minute| {
            let time = match boundary {
                Boundary::Start => WorkingHours::new(minute, hours.end()),
                Boundary::End => WorkingHours::new(hours.start(), minute),
            };
            match time {
                Some(time) => menu.item(
                    self.schedule_item(display_time(minute), Some(time.with_days(hours.days()))),
                ),
                None => menu.item(PopupMenuItem::new(display_time(minute)).disabled(true)),
            }
        })
    }

    fn retry_button(&self, change: MessageAlertChange) -> Button {
        let editor = self.clone();
        Button::new("working-hours-retry")
            .outline()
            .compact()
            .label("Try again")
            .self_start()
            .on_click(move |_, _, cx| {
                editor.connection.update(cx, |state, cx| {
                    if state.failed_message_alert_change() == Some(change) {
                        state.change_message_alerts(&editor.account, change, cx);
                    }
                });
            })
    }
}

#[derive(Clone, Copy)]
enum Boundary {
    Start,
    End,
}

impl Boundary {
    fn minute(self, hours: WorkingHours) -> u16 {
        match self {
            Self::Start => hours.start(),
            Self::End => hours.end(),
        }
    }

    fn accessible_name(self) -> &'static str {
        match self {
            Self::Start => "Start time",
            Self::End => "End time",
        }
    }

    fn picker(
        self,
        hours: Option<WorkingHours>,
        active: Option<&WorkingHoursEditor>,
    ) -> AnyElement {
        let (id, default) = match self {
            Self::Start => ("working-hours-start", DEFAULT_START),
            Self::End => ("working-hours-end", DEFAULT_END),
        };
        let value = display_time(hours.map(|hours| self.minute(hours)).unwrap_or(default));
        let button = schedule_button(
            id,
            value,
            self.accessible_name(),
            px(dimension::WORKING_TIME_WIDTH),
        );
        match active.cloned().zip(hours) {
            Some((editor, hours)) => button
                .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                    editor.time_menu(self, hours, menu)
                })
                .into_any_element(),
            None => button.disabled(true).into_any_element(),
        }
    }
}

impl WorkspaceConnection {
    pub(crate) fn working_hours_preferences(
        connection: Option<&Entity<Self>>,
        cx: &App,
    ) -> AnyElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let signed_in = connection
            .and_then(|connection| connection.read(cx).managed_account())
            .cloned();
        let preferences =
            connection.and_then(|connection| connection.read(cx).message_alert_preferences());
        let hours = preferences.and_then(|preferences| preferences.working_hours);
        let editor = connection
            .zip(signed_in.clone())
            .map(|(connection, account)| WorkingHoursEditor {
                connection: connection.clone(),
                account,
                hours,
            });
        let active = editor
            .as_ref()
            .filter(|editor| editor.connection.read(cx).can_edit_working_hours());
        let day_button = schedule_button(
            "working-hours-days",
            day_label(hours.map(WorkingHours::days)),
            "Notification days",
            px(dimension::WORKING_DAYS_WIDTH),
        );
        let days = match active.cloned() {
            Some(editor) => day_button
                .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| editor.day_menu(menu))
                .into_any_element(),
            None => day_button.disabled(true).into_any_element(),
        };
        let notice = match (preferences, hours) {
            (None, _) if signed_in.is_none() => "Sign in to set working hours.",
            (None, _) => "Working hours are unavailable. Check your notification preferences.",
            (_, Some(hours))
                if hours.days() == WorkingDays::Weekdays && hours.start() > hours.end() =>
            {
                "Overnight hours continue into the next morning after each weekday."
            }
            (_, Some(hours)) if hours.days() == WorkingDays::Weekdays => {
                "You won’t receive notifications on Saturdays or Sundays."
            }
            (_, Some(_)) => "Applies every day in your local time.",
            (_, None) => "Notifications can arrive on any day at any time.",
        };
        let pending =
            connection.is_some_and(|connection| connection.read(cx).message_alert_change_pending());
        let retry = editor.as_ref().and_then(|editor| {
            let change = editor.connection.read(cx).failed_message_alert_change()?;
            matches!(change, MessageAlertChange::WorkingHours(_))
                .then(|| editor.retry_button(change).disabled(pending))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(space::SM))
            .child(
                div()
                    .id("working-hours-picker")
                    .test_support()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(space::MD))
                    .child(days)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(space::SM))
                            .child(Boundary::Start.picker(hours, active))
                            .child("to")
                            .child(Boundary::End.picker(hours, active)),
                    ),
            )
            .child(hint(notice, palette))
            .children(pending.then(|| hint("Saving notification preferences…", palette)))
            .children(retry.map(|retry| {
                div()
                    .id("working-hours-error")
                    .test_support()
                    .role(Role::Status)
                    .aria_label("Could not save your working hours.")
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(space::SM))
                    .child(
                        div()
                            .text_size(px(typography::META))
                            .text_color(rgb(palette.danger))
                            .child("Could not save your working hours."),
                    )
                    .child(retry)
            }))
            .into_any_element()
    }
}

fn schedule_button(
    id: &'static str,
    label: impl Into<SharedString>,
    accessible_name: &'static str,
    width: Pixels,
) -> Button {
    let label = label.into();
    Button::new(id)
        .outline()
        .compact()
        .w(width)
        .max_w_full()
        .h(px(dimension::PREFERENCES_FIELD_HEIGHT))
        .accessibility_label(format!("{accessible_name}: {label}"))
        .label(label)
        .dropdown_caret(true)
}

fn day_label(days: Option<WorkingDays>) -> &'static str {
    match days {
        Some(WorkingDays::Weekdays) => "Weekdays",
        Some(WorkingDays::EveryDay) => "Every day",
        None => "Any time",
    }
}

fn display_time(minute: u16) -> String {
    let hour = minute / 60;
    let period = if hour < 12 { "AM" } else { "PM" };
    let hour = (hour + 11) % 12 + 1;
    format!("{hour}:{:02} {period}", minute % 60)
}
