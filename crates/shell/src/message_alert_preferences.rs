use matrix_workspace_core::{MessageAlertPreferences, WorkingHours};

pub(crate) fn decode(value: Option<&str>) -> Option<MessageAlertPreferences> {
    let Some(value) = value else {
        return Some(MessageAlertPreferences::default());
    };
    let mut fields = value.split(':');
    let enabled = match fields.next()? {
        "enabled" => true,
        "disabled" => false,
        _ => return None,
    };
    let paused_until = match fields.next() {
        None | Some("") => None,
        Some(timestamp) => Some(timestamp.parse().ok()?),
    };
    let working_hours = match fields.next() {
        None | Some("") => None,
        Some(hours) => {
            let (start, end) = hours.split_once('-')?;
            Some(WorkingHours::new(start.parse().ok()?, end.parse().ok()?)?)
        }
    };
    if fields.next().is_some() {
        return None;
    }
    Some(MessageAlertPreferences {
        enabled,
        paused_until,
        working_hours,
    })
}

pub(crate) fn encode(preferences: MessageAlertPreferences) -> String {
    let enabled = if preferences.enabled {
        "enabled"
    } else {
        "disabled"
    };
    if preferences.paused_until.is_none() && preferences.working_hours.is_none() {
        return enabled.to_owned();
    }
    let pause = preferences
        .paused_until
        .map(|time| time.to_string())
        .unwrap_or_default();
    let hours = preferences
        .working_hours
        .map(|hours| format!("{}-{}", hours.start(), hours.end()))
        .unwrap_or_default();
    format!("{enabled}:{pause}:{hours}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_old_choices_and_round_trips_pause_and_hours() {
        assert!(decode(Some("enabled")).unwrap().enabled);
        assert_eq!(
            decode(Some("disabled")),
            Some(MessageAlertPreferences::default())
        );
        assert_eq!(decode(None), Some(MessageAlertPreferences::default()));
        assert_eq!(decode(Some("enabled::40-1440")), None);
        let preferences = MessageAlertPreferences {
            enabled: true,
            paused_until: Some(1_796_414_400),
            working_hours: WorkingHours::new(8 * 60, 17 * 60),
        };
        let persisted = encode(preferences);
        assert!(persisted.len() < 32);
        assert_eq!(decode(Some(&persisted)), Some(preferences));
    }
}
