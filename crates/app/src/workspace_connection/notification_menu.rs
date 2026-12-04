use chrono::{DateTime, Datelike as _, Days, Local, TimeDelta, TimeZone as _};
use gpui_kit::{
    App, Entity,
    component::menu::{PopupMenu, PopupMenuItem},
};
use matrix_workspace_core::{AuthenticatedAccount, MessageAlertChange};

use super::{WorkspaceConnection, account_switcher::account_dialog_item};
use crate::workspace_screen::OpenNotificationPreferences;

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
        cx: &App,
    ) -> PopupMenu {
        let state = connection.read(cx);
        let preferences = state
            .managed_account()
            .filter(|active| *active == account)
            .and_then(|_| state.message_alert_preferences());
        let paused = preferences.is_some_and(|settings| {
            settings.enabled && settings.is_paused_at(Local::now().timestamp())
        });
        let change_item = |label, change| {
            let account = account.clone();
            let connection = connection.clone();
            PopupMenuItem::new(label).on_click(move |_, _, cx| {
                connection.update(cx, |state, cx| {
                    state.change_message_alerts(&account, change, cx);
                });
            })
        };
        if state.failed_pause_expired() {
            let account = account.clone();
            let connection = connection.clone();
            menu = menu.item(PopupMenuItem::new("Discard expired pause").on_click(
                move |_, _, cx| {
                    connection.update(cx, |state, cx| state.discard_expired_pause(&account, cx));
                },
            ));
        } else if let Some(failed) = state.failed_message_alert_change() {
            menu = menu.item(change_item("Retry notification change", failed));
        } else if paused {
            menu = menu.item(change_item(
                "Resume notifications",
                MessageAlertChange::PauseUntil(None),
            ));
        }
        if state.can_pause_message_alerts() {
            if paused {
                menu = menu.separator();
            }
            menu = menu.label("Pause notifications for…");
            for (label, duration) in PAUSE_CHOICES {
                let account = account.clone();
                let connection = connection.clone();
                menu = menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                    if let Some(deadline) = duration.deadline(Local::now()) {
                        connection.update(cx, |state, cx| {
                            state.change_message_alerts(
                                &account,
                                MessageAlertChange::PauseUntil(Some(deadline)),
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
            menu = menu.separator().item(account_dialog_item(
                "Edit working hours…",
                connection,
                Some(account),
                Self::open_notification_working_hours,
            ));
        }
        menu.item(
            PopupMenuItem::new("Notification settings")
                .action(Box::new(OpenNotificationPreferences)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
