use gpui_kit::{
    Anchor, AnyElement, App, ElementId, Entity, IntoElement, Pixels, Role, SharedString,
    TestSupportExt as _,
    component::{
        ActiveTheme as _, Disableable as _,
        button::Button,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AuthenticatedAccount, MessageAlertChange, WorkingDays, WorkingHours, WorkingTimeRange,
};

use super::{WorkspaceConnection, account_switcher::account_dialog_item};
use crate::design::{
    components::preference_form::{hint, select_button},
    tokens::{color, dimension, space, typography},
};

const DEFAULT_START: u16 = 9 * 60;
const DEFAULT_END: u16 = 17 * 60;

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

fn default_range() -> WorkingTimeRange {
    WorkingTimeRange::new(DEFAULT_START, DEFAULT_END).expect("a valid default schedule")
}

#[derive(Clone, Copy)]
pub(super) enum WorkingHoursSlot {
    Repeating(WorkingDays),
    Day(usize),
}

impl WorkingHoursSlot {
    pub(super) fn range(self, hours: Option<WorkingHours>) -> Option<WorkingTimeRange> {
        match (self, hours) {
            (Self::Repeating(_), Some(WorkingHours::Repeating { range, .. })) => Some(range),
            (Self::Day(day), Some(WorkingHours::Custom(week))) => week[day],
            _ => None,
        }
    }

    pub(super) fn replace(
        self,
        hours: Option<WorkingHours>,
        range: Option<WorkingTimeRange>,
    ) -> Option<WorkingHours> {
        match (self, hours) {
            (Self::Repeating(days), _) => {
                range.map(|range| WorkingHours::Repeating { range, days })
            }
            (Self::Day(day), Some(WorkingHours::Custom(mut week))) => {
                week[day] = range;
                Some(WorkingHours::Custom(week))
            }
            (Self::Day(_), _) => hours,
        }
    }

    pub(super) fn weekday(self) -> Option<&'static str> {
        match self {
            Self::Repeating(_) => None,
            Self::Day(day) => Some(WEEKDAYS[day]),
        }
    }
}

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
        // A single-range preset uses the first configured day when leaving
        // Custom. Entering Custom preserves every effective range and day off.
        let range = self
            .hours
            .and_then(|hours| (0..WEEKDAYS.len()).find_map(|day| hours.range_on(day)))
            .unwrap_or_else(default_range);
        let week = std::array::from_fn(|day| match self.hours {
            Some(hours) => hours.range_on(day),
            None => Some(range),
        });
        let every_day = WorkingHours::Repeating {
            range,
            days: WorkingDays::EveryDay,
        };
        let weekdays = WorkingHours::Repeating {
            range,
            days: WorkingDays::Weekdays,
        };
        menu.accessibility_label("Notification days")
            .item(self.schedule_item("Any time", None))
            .item(self.schedule_item("Every day", Some(every_day)))
            .item(self.schedule_item("Weekdays", Some(weekdays)))
            .item(self.schedule_item("Custom", Some(WorkingHours::Custom(week))))
    }

    fn time_menu(
        &self,
        slot: WorkingHoursSlot,
        boundary: Boundary,
        mut menu: PopupMenu,
    ) -> PopupMenu {
        let saved = slot.range(self.hours);
        let range = saved.unwrap_or_else(default_range);
        let current = boundary.minute(range);
        let mut options = (0..24 * 60).step_by(30).collect::<Vec<_>>();
        if let Err(index) = options.binary_search(&current) {
            options.insert(index, current);
        }
        let hours = self.hours;
        menu = menu
            .accessibility_label(boundary.accessible_name(slot))
            .max_h(px(dimension::PREFERENCES_HEIGHT / 2.))
            .scrollable(true)
            .item(account_dialog_item(
                "Custom hours…",
                &self.connection,
                Some(&self.account),
                move |state, window, cx| {
                    state.open_exact_working_hours(slot, hours, window, cx);
                },
            ));
        if slot.weekday().is_some() && matches!(boundary, Boundary::Start) {
            menu = menu.item(self.schedule_item("Off", slot.replace(hours, None)));
        }
        options.into_iter().fold(menu.separator(), |menu, minute| {
            let time = match boundary {
                Boundary::Start => WorkingTimeRange::new(minute, range.end()),
                Boundary::End => WorkingTimeRange::new(range.start(), minute),
            };
            match time {
                Some(time) => menu.item(
                    self.schedule_item(display_time(minute), slot.replace(hours, Some(time))),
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
    fn minute(self, range: WorkingTimeRange) -> u16 {
        match self {
            Self::Start => range.start(),
            Self::End => range.end(),
        }
    }

    fn accessible_name(self, slot: WorkingHoursSlot) -> SharedString {
        let field = match self {
            Self::Start => "Start time",
            Self::End => "End time",
        };
        match slot.weekday() {
            Some(day) => format!("{day} {field}").into(),
            None => field.into(),
        }
    }

    fn picker(
        self,
        slot: WorkingHoursSlot,
        hours: Option<WorkingHours>,
        active: Option<&WorkingHoursEditor>,
        palette: color::Palette,
    ) -> AnyElement {
        let id = match self {
            Self::Start => "working-hours-start",
            Self::End => "working-hours-end",
        };
        let range = slot.range(hours);
        let (id, value) = match slot {
            WorkingHoursSlot::Day(day) => (
                ElementId::from((id, day)),
                range
                    .map(|range| display_time(self.minute(range)))
                    .unwrap_or_else(|| {
                        match self {
                            Self::Start => "Off",
                            Self::End => "—",
                        }
                        .into()
                    }),
            ),
            WorkingHoursSlot::Repeating(_) => (
                ElementId::from(id),
                display_time(self.minute(range.unwrap_or_else(default_range))),
            ),
        };
        let button = schedule_button(
            id,
            value,
            self.accessible_name(slot),
            px(dimension::WORKING_TIME_WIDTH),
            palette,
        );
        let can_pick = range.is_some() || (slot.weekday().is_some() && matches!(self, Self::Start));
        match active.cloned().filter(|_| can_pick) {
            Some(editor) => button
                .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                    editor.time_menu(slot, self, menu)
                })
                .into_any_element(),
            None => button.disabled(true).into_any_element(),
        }
    }
}

fn time_pair(
    slot: WorkingHoursSlot,
    hours: Option<WorkingHours>,
    active: Option<&WorkingHoursEditor>,
    palette: color::Palette,
) -> gpui_kit::Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(space::SM))
        .child(Boundary::Start.picker(slot, hours, active, palette))
        .child("to")
        .child(Boundary::End.picker(slot, hours, active, palette))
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
            day_label(hours),
            "Notification days",
            px(dimension::WORKING_DAYS_WIDTH),
            palette,
        );
        let days = match active.cloned() {
            Some(editor) => day_button
                .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| editor.day_menu(menu))
                .into_any_element(),
            None => day_button.disabled(true).into_any_element(),
        };
        let custom = matches!(hours, Some(WorkingHours::Custom(_)));
        let repeating_days = match hours {
            Some(WorkingHours::Repeating { days, .. }) => days,
            _ => WorkingDays::EveryDay,
        };
        let notice = match (preferences, hours) {
            (None, _) if signed_in.is_none() => Some("Sign in to set working hours."),
            (None, _) => Some("Check your notification preferences to set working hours."),
            (
                _,
                Some(WorkingHours::Repeating {
                    days: WorkingDays::Weekdays,
                    range,
                }),
            ) if range.is_overnight() => {
                Some("Overnight hours continue into the next morning after each weekday.")
            }
            (
                _,
                Some(WorkingHours::Repeating {
                    days: WorkingDays::Weekdays,
                    ..
                }),
            ) => Some("You won’t receive notifications on Saturdays or Sundays."),
            (_, Some(WorkingHours::Repeating { .. })) => {
                Some("Applies every day in your local time.")
            }
            (_, Some(WorkingHours::Custom(_))) => None,
            (_, None) => Some("Notifications can arrive on any day at any time."),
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
                    .gap(px(space::LG))
                    .child(days)
                    .children((!custom).then(|| {
                        time_pair(
                            WorkingHoursSlot::Repeating(repeating_days),
                            hours,
                            active,
                            palette,
                        )
                    })),
            )
            .children(custom.then(|| {
                div().flex().flex_col().gap(px(space::SM)).children(
                    WEEKDAYS.into_iter().enumerate().map(|(day, label)| {
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(space::SM))
                            .child(div().w(px(dimension::WORKING_DAY_LABEL_WIDTH)).child(label))
                            .child(time_pair(
                                WorkingHoursSlot::Day(day),
                                hours,
                                active,
                                palette,
                            ))
                    }),
                )
            }))
            .children(notice.map(|notice| hint(notice, palette)))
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
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    accessible_name: impl Into<SharedString>,
    width: Pixels,
    palette: color::Palette,
) -> Button {
    let label = label.into();
    let accessible_name = accessible_name.into();
    let accessibility_label = format!("{accessible_name}: {label}");
    select_button(id, label, None, palette)
        .w(width)
        .max_w_full()
        .accessibility_label(accessibility_label)
}

fn day_label(hours: Option<WorkingHours>) -> &'static str {
    match hours {
        Some(WorkingHours::Custom(_)) => "Custom",
        Some(WorkingHours::Repeating {
            days: WorkingDays::Weekdays,
            ..
        }) => "Weekdays",
        Some(WorkingHours::Repeating {
            days: WorkingDays::EveryDay,
            ..
        }) => "Every day",
        None => "Any time",
    }
}

fn display_time(minute: u16) -> String {
    let hour = minute / 60;
    let period = if hour < 12 { "AM" } else { "PM" };
    let hour = (hour + 11) % 12 + 1;
    format!("{hour}:{:02} {period}", minute % 60)
}
