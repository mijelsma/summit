use chrono::{DateTime, Datelike as _, Days, Local, NaiveDateTime, TimeDelta, TimeZone as _};
use gpui_kit::{
    App, Entity, Pixels, SharedString,
    component::{
        ActiveTheme as _,
        menu::{PopupMenu, PopupMenuItem},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{AuthenticatedAccount, MessageAlertChange};

use super::{WorkspaceConnection, account_switcher::account_dialog_item};
use crate::{
    design::tokens::{color, space, typography},
    workspace_screen::{OpenAvailabilityPreferences, OpenNotificationPreferences},
};

const PAUSE_CHOICES: [(&str, PauseDuration); 5] = [
    ("30 minutes", PauseDuration::Minutes(30)),
    ("1 hour", PauseDuration::Minutes(60)),
    ("2 hours", PauseDuration::Minutes(120)),
    ("Until tomorrow", PauseDuration::Tomorrow),
    ("Until next week", PauseDuration::NextWeek),
];

#[derive(Clone, Copy)]
enum PauseDuration {
    Minutes(u32),
    Tomorrow,
    NextWeek,
}

impl PauseDuration {
    fn deadline(self, now: DateTime<Local>) -> Option<i64> {
        let days = match self {
            Self::Minutes(minutes) => return Some(minutes_from_now(now, minutes)),
            Self::Tomorrow => 1,
            Self::NextWeek => 7 - u64::from(now.weekday().num_days_from_monday()),
        };
        let day = now.date_naive().checked_add_days(Days::new(days))?;
        // A timezone can skip midnight. Pick the first real hour of that date.
        (0..24).find_map(|hour| {
            let time = day.and_hms_opt(hour, 0, 0)?;
            Local
                .from_local_datetime(&time)
                .earliest()
                .map(|time| time.timestamp())
        })
    }
}

pub(super) fn minutes_from_now(now: DateTime<Local>, minutes: u32) -> i64 {
    (now + TimeDelta::minutes(i64::from(minutes))).timestamp()
}

impl WorkspaceConnection {
    pub(super) fn notification_menu(
        mut menu: PopupMenu,
        connection: &Entity<Self>,
        account: &AuthenticatedAccount,
        width: Option<Pixels>,
        cx: &App,
    ) -> PopupMenu {
        let state = connection.read(cx);
        let preferences = state
            .managed_account()
            .filter(|active| *active == account)
            .and_then(|_| state.message_alert_preferences());
        let now = Local::now();
        let pause = preferences
            .filter(|settings| settings.enabled && settings.is_paused_at(now.timestamp()))
            .and_then(|settings| settings.paused_until);
        let change_item = |item: PopupMenuItem, change| {
            let account = account.clone();
            let connection = connection.clone();
            item.on_click(move |_, _, cx| {
                connection.update(cx, |state, cx| {
                    state.change_message_alerts(&account, change, cx);
                });
            })
        };
        if let Some((change, label)) = state.discardable_pause() {
            let account = account.clone();
            let connection = connection.clone();
            menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                connection.update(cx, |state, cx| {
                    state.discard_unsaved_pause(&account, change, cx)
                });
            }));
        } else if let Some(failed) = state.failed_message_alert_change() {
            menu = menu.item(change_item(
                PopupMenuItem::new("Retry notification change"),
                failed,
            ));
        } else if let Some(deadline) = pause {
            let end = Local.timestamp_opt(deadline, 0).single();
            return menu.item(change_item(
                resume_item(
                    end.map(|end| format_pause_end(now.naive_local(), end.naive_local())),
                    width,
                ),
                MessageAlertChange::ResumePause(deadline),
            ));
        }
        if state.can_pause_message_alerts() {
            menu = menu.label("Pause notifications for…");
            for (label, duration) in PAUSE_CHOICES {
                let account = account.clone();
                let connection = connection.clone();
                menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                    let now = Local::now();
                    if let Some(deadline) = duration.deadline(now) {
                        connection.update(cx, |state, cx| {
                            state.change_message_alerts(
                                &account,
                                MessageAlertChange::PauseUntil {
                                    requested_at: now.timestamp(),
                                    deadline,
                                },
                                cx,
                            );
                        });
                    }
                }));
            }
            menu = menu.item(account_dialog_item(
                "Custom…",
                connection,
                Some(account),
                Self::open_custom_notification_pause,
            ));
        }
        if state.can_edit_working_hours() {
            let item = if matches!(
                state
                    .message_alert_preferences()
                    .and_then(|preferences| preferences.working_hours),
                Some(matrix_workspace_core::WorkingHours::Custom(_))
            ) {
                PopupMenuItem::new("Edit working hours…")
                    .action(Box::new(OpenAvailabilityPreferences))
            } else {
                account_dialog_item(
                    "Edit working hours…",
                    connection,
                    Some(account),
                    Self::open_notification_working_hours,
                )
            };
            menu = menu.separator().item(item);
        }
        menu.item(
            PopupMenuItem::new("Notification preferences")
                .action(Box::new(OpenNotificationPreferences)),
        )
    }
}

fn resume_item(end: Option<String>, menu_width: Option<Pixels>) -> PopupMenuItem {
    const LABEL: &str = "Resume notifications";
    let Some(end) = end else {
        return PopupMenuItem::new(LABEL);
    };
    let accessibility_label = format!("{LABEL}. {end}");
    let end = SharedString::from(end);
    PopupMenuItem::element(move |_, cx| {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        div()
            .min_w_0()
            .flex_1()
            .when_some(menu_width, |content, width| {
                // The menu item has its own horizontal padding before this text.
                content.max_w((width - px(space::XL)).max(px(0.)))
            })
            .whitespace_normal()
            .flex()
            .flex_col()
            .py(px(space::XS))
            .gap(px(space::XS))
            .child(div().text_color(rgb(palette.accent)).child(LABEL))
            .child(
                div()
                    .text_size(px(typography::SECTION))
                    .text_color(rgb(palette.text_muted))
                    .child(end.clone()),
            )
    })
    .accessibility_label(accessibility_label)
}

fn format_pause_end(now: NaiveDateTime, end: NaiveDateTime) -> String {
    let format = if end.date() == now.date() {
        "%H:%M"
    } else {
        "%a, %-d %b at %H:%M"
    };
    format!("Paused until {}", end.format(format))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_the_date_when_a_pause_ends_on_another_day() {
        let friday = "2026-12-04T17:00:00".parse().unwrap();
        let tonight = "2026-12-04T19:57:00".parse().unwrap();
        let monday = "2026-12-07T00:00:00".parse().unwrap();
        assert_eq!(format_pause_end(friday, tonight), "Paused until 19:57");
        assert_eq!(
            format_pause_end(friday, monday),
            "Paused until Mon, 7 Dec at 00:00"
        );
    }

    #[test]
    fn resolves_calendar_presets_to_the_local_day() {
        let friday = Local.with_ymd_and_hms(2026, 12, 4, 17, 15, 0).unwrap();
        let saturday = Local.with_ymd_and_hms(2026, 12, 5, 0, 0, 0).unwrap();
        let monday = Local.with_ymd_and_hms(2026, 12, 7, 0, 0, 0).unwrap();
        assert_eq!(
            PauseDuration::Minutes(30).deadline(friday),
            Some(friday.timestamp() + 1800)
        );
        assert_eq!(
            PauseDuration::Tomorrow.deadline(friday),
            Some(saturday.timestamp())
        );
        assert_eq!(
            PauseDuration::NextWeek.deadline(friday),
            Some(monday.timestamp())
        );
        assert_eq!(
            PauseDuration::NextWeek.deadline(monday),
            Some((monday + Days::new(7)).timestamp())
        );
    }
}
