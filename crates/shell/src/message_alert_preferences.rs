use matrix_workspace_core::{MessageAlertChange, MessageAlertPreferences, WorkingHours};

const OPT_IN: &str = "";
const PAUSE: &str = ".pause";
const HOURS: &str = ".hours";

pub(crate) fn load(
    mut read: impl FnMut(&str) -> Option<Option<String>>,
) -> Option<MessageAlertPreferences> {
    let enabled = match read(OPT_IN)?.as_deref() {
        Some("enabled") => true,
        None | Some("disabled") => false,
        _ => return None,
    };
    let paused_until = match read(PAUSE)?.as_deref() {
        None | Some("") => None,
        Some(timestamp) => Some(timestamp.parse().ok()?),
    };
    let working_hours = match read(HOURS)?.as_deref() {
        None | Some("") => None,
        Some(hours) => {
            let (start, end) = hours.split_once('-')?;
            Some(WorkingHours::new(start.parse().ok()?, end.parse().ok()?)?)
        }
    };
    Some(MessageAlertPreferences {
        enabled,
        paused_until,
        working_hours,
    })
}

/// Separate records keep concurrent writers from overwriting unrelated preferences.
/// Preserve the original opt-in record for older versions of Summit.
pub(crate) fn record(change: MessageAlertChange) -> (&'static str, String) {
    match change {
        MessageAlertChange::Enabled(true) => (OPT_IN, "enabled".into()),
        MessageAlertChange::Enabled(false) => (OPT_IN, "disabled".into()),
        MessageAlertChange::PauseUntil { deadline, .. } => (PAUSE, deadline.to_string()),
        MessageAlertChange::ResumePause(_) => (PAUSE, String::new()),
        MessageAlertChange::WorkingHours(hours) => (
            HOURS,
            hours
                .map(|hours| format!("{}-{}", hours.start(), hours.end()))
                .unwrap_or_default(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn writes_only_the_field_changed_and_preserves_legacy_opt_in() {
        let mut records = HashMap::from([(OPT_IN, "enabled".to_owned())]);
        assert!(load(|key| Some(records.get(key).cloned())).unwrap().enabled);
        assert_eq!(
            load(|_| Some(None)),
            Some(MessageAlertPreferences::default())
        );
        let deadline = 1_796_414_400;
        let hours = WorkingHours::new(8 * 60, 17 * 60);
        for change in [
            MessageAlertChange::PauseUntil {
                requested_at: deadline - 1800,
                deadline,
            },
            MessageAlertChange::WorkingHours(hours),
        ] {
            let (key, value) = record(change);
            records.insert(key, value);
        }
        assert_eq!(records[OPT_IN], "enabled");
        assert_eq!(
            load(|key| Some(records.get(key).cloned())),
            Some(MessageAlertPreferences {
                enabled: true,
                paused_until: Some(deadline),
                working_hours: hours
            })
        );
        let (key, value) = record(MessageAlertChange::ResumePause(deadline));
        records.insert(key, value);
        assert_eq!(
            load(|key| Some(records.get(key).cloned()))
                .unwrap()
                .working_hours,
            hours
        );
        assert!(
            load(|key| if key == HOURS {
                None
            } else {
                Some(records.get(key).cloned())
            })
            .is_none()
        );
    }
}
