use std::io::ErrorKind;

use matrix_workspace_core::{
    InvalidMessageAlertSchedule, MessageAlertChange, MessageAlertPreferences,
    MessageAlertPreferencesRead, MessageAlertReadError, MessageAlertScheduleField, WorkingDays,
    WorkingHours,
};

const OPT_IN: &str = "";
const PAUSE: &str = ".pause";
const HOURS: &str = ".hours";

pub(crate) fn load(
    mut read: impl FnMut(&str) -> Result<Option<String>, ErrorKind>,
) -> MessageAlertPreferencesRead {
    let mut read_value = |key| match read(key) {
        Ok(value) => Ok(Ok(value)),
        Err(ErrorKind::InvalidData) => Ok(Err(())),
        Err(_) => Err(MessageAlertReadError::Unavailable),
    };
    let opt_in = read_value(OPT_IN)?.map_err(|()| MessageAlertReadError::InvalidOptIn)?;
    let enabled = match opt_in.as_deref() {
        Some("enabled") => true,
        None | Some("disabled") => false,
        _ => return Err(MessageAlertReadError::InvalidOptIn),
    };
    let paused_until = read_value(PAUSE)?.and_then(|value| match value.as_deref() {
        None | Some("") => Ok(None),
        Some(timestamp) => timestamp.parse().map(Some).map_err(|_| ()),
    });
    let working_hours = read_value(HOURS)?.and_then(|value| match value.as_deref() {
        None | Some("") => Ok(None),
        Some(hours) => parse_hours(hours).map(Some).ok_or(()),
    });
    match (paused_until, working_hours) {
        (Ok(paused_until), Ok(working_hours)) => Ok(MessageAlertPreferences {
            enabled,
            paused_until,
            working_hours,
        }),
        (pause, hours) => Err(MessageAlertReadError::InvalidSchedule(
            InvalidMessageAlertSchedule {
                pause: pause.is_err(),
                working_hours: hours.is_err(),
            },
        )),
    }
}

fn parse_hours(record: &str) -> Option<WorkingHours> {
    let (interval, days) = match record.strip_suffix(":weekdays") {
        Some(interval) => (interval, WorkingDays::Weekdays),
        None => (record, WorkingDays::EveryDay),
    };
    let (start, end) = interval.split_once('-')?;
    Some(WorkingHours::new(start.parse().ok()?, end.parse().ok()?)?.with_days(days))
}

pub(crate) fn repair(
    field: MessageAlertScheduleField,
    read: impl FnMut(&str) -> Result<Option<String>, ErrorKind>,
    mut write: impl FnMut(&str, &str) -> bool,
) -> bool {
    if matches!(load(read), Err(MessageAlertReadError::InvalidSchedule(problem)) if problem.contains(field))
    {
        let suffix = match field {
            MessageAlertScheduleField::Pause => PAUSE,
            MessageAlertScheduleField::WorkingHours => HOURS,
        };
        return write(suffix, "");
    }
    false
}

pub(crate) fn save(
    change: MessageAlertChange,
    read: impl FnMut(&str) -> Result<Option<String>, ErrorKind>,
    mut write: impl FnMut(&str, &str) -> bool,
) -> bool {
    // Disabling alerts owns only the opt-in record and stays available even
    // if the quiet schedule cannot be read.
    if change != MessageAlertChange::Enabled(false) {
        let Ok(mut current) = load(read) else {
            return false;
        };
        if !change.apply(&mut current) {
            return false;
        }
    }
    let (suffix, value) = record(change);
    write(suffix, &value)
}

/// Separate records keep concurrent writers from overwriting unrelated preferences.
/// Preserve the original opt-in record for older versions of Summit.
fn record(change: MessageAlertChange) -> (&'static str, String) {
    match change {
        MessageAlertChange::Enabled(true) => (OPT_IN, "enabled".into()),
        MessageAlertChange::Enabled(false) => (OPT_IN, "disabled".into()),
        MessageAlertChange::PauseUntil { deadline, .. } => (PAUSE, deadline.to_string()),
        MessageAlertChange::ResumePause(_) => (PAUSE, String::new()),
        MessageAlertChange::WorkingHours(hours) => (
            HOURS,
            hours
                .map(|hours| {
                    let suffix = match hours.days() {
                        WorkingDays::EveryDay => "",
                        WorkingDays::Weekdays => ":weekdays",
                    };
                    format!("{}-{}{suffix}", hours.start(), hours.end())
                })
                .unwrap_or_default(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn weekday_hours_round_trip_in_one_record_and_legacy_hours_still_apply_daily() {
        let hours = WorkingHours::new(540, 1020).unwrap();
        let weekdays = hours.with_days(WorkingDays::Weekdays);
        assert_eq!(parse_hours("540-1020"), Some(hours));
        assert_eq!(parse_hours("540-1020:future"), None);
        let (key, saved) = record(MessageAlertChange::WorkingHours(Some(weekdays)));
        assert_eq!(key, HOURS);
        assert_eq!(
            load(|suffix| Ok((suffix == HOURS).then(|| saved.clone())))
                .unwrap()
                .working_hours,
            Some(weekdays),
        );
    }

    #[test]
    fn opting_out_writes_only_the_opt_in_when_the_schedule_cannot_be_read() {
        assert!(save(
            MessageAlertChange::Enabled(false),
            |_| {
                panic!("opting out does not need to read a potentially damaged schedule");
            },
            |key, value| {
                assert_eq!(key, OPT_IN);
                assert_eq!(value, "disabled");
                true
            }
        ));
    }

    #[test]
    fn writes_only_the_field_changed_and_preserves_legacy_opt_in() {
        let mut records = HashMap::from([(OPT_IN, "enabled".to_owned())]);
        assert!(load(|key| Ok(records.get(key).cloned())).unwrap().enabled);
        assert_eq!(load(|_| Ok(None)), Ok(MessageAlertPreferences::default()));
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
            load(|key| Ok(records.get(key).cloned())),
            Ok(MessageAlertPreferences {
                enabled: true,
                paused_until: Some(deadline),
                working_hours: hours
            })
        );
        let (key, value) = record(MessageAlertChange::ResumePause(deadline));
        records.insert(key, value);
        assert_eq!(
            load(|key| Ok(records.get(key).cloned()))
                .unwrap()
                .working_hours,
            hours
        );
        assert!(
            load(|key| if key == HOURS {
                Err(ErrorKind::PermissionDenied)
            } else {
                Ok(records.get(key).cloned())
            })
            .is_err()
        );
    }

    #[test]
    fn repairs_one_invalid_schedule_record_without_affecting_valid_settings() {
        use std::cell::RefCell;

        let records = RefCell::new(HashMap::from([
            (OPT_IN, "enabled".to_owned()),
            (PAUSE, "invalid".to_owned()),
            (HOURS, "480-1080".to_owned()),
        ]));
        let read = |key: &str| Ok(records.borrow().get(key).cloned());
        let replace = |key: &str, value: &str| {
            let key = [OPT_IN, PAUSE, HOURS]
                .into_iter()
                .find(|field| field == &key)
                .unwrap();
            records.borrow_mut().insert(key, value.to_owned());
            true
        };
        let pause = MessageAlertScheduleField::Pause;
        let hours = MessageAlertScheduleField::WorkingHours;
        assert_eq!(
            load(read),
            Err(MessageAlertReadError::InvalidSchedule(
                InvalidMessageAlertSchedule {
                    pause: true,
                    working_hours: false
                }
            ))
        );
        assert!(!repair(hours, read, replace));
        assert!(!repair(pause, read, |_, _| false));
        assert_eq!(records.borrow()[PAUSE], "invalid");
        assert!(repair(pause, read, replace));
        assert_eq!(records.borrow()[OPT_IN], "enabled");
        assert_eq!(records.borrow()[HOURS], "480-1080");
        assert_eq!(load(read).unwrap().paused_until, None);

        records.borrow_mut().insert(PAUSE, "1800000000".into());
        records.borrow_mut().insert(HOURS, "3600-41".into());
        assert!(repair(hours, read, replace));
        assert_eq!(load(read).unwrap().paused_until, Some(1_800_000_000));
        assert_eq!(load(read).unwrap().working_hours, None);
        assert_eq!(
            load(|_| Err(ErrorKind::PermissionDenied)),
            Err(MessageAlertReadError::Unavailable)
        );
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn repairs_invalid_native_records_and_preserves_the_legacy_opt_in() {
        use crate::native_preference_file::{read_value, write_value};

        let directory = tempfile::tempdir().unwrap();
        let path = |suffix: &str| directory.path().join(format!("account{suffix}"));
        let read = |suffix: &str| read_value(&path(suffix)).map_err(|error| error.kind());
        let write = |suffix: &str, value: &str| write_value(&path(suffix), value).is_ok();
        assert!(write(OPT_IN, "enabled"));
        assert!(write(HOURS, "480-1080"));
        std::fs::write(path(PAUSE), [0xff]).unwrap();

        let pause = MessageAlertScheduleField::Pause;
        assert_eq!(
            load(read),
            Err(MessageAlertReadError::InvalidSchedule(
                InvalidMessageAlertSchedule {
                    pause: true,
                    working_hours: false,
                }
            ))
        );
        // A non-directory parent forces an I/O failure even for a privileged test runner.
        assert!(!repair(pause, read, |suffix, value| {
            write_value(&path(OPT_IN).join(suffix), value).is_ok()
        }));
        assert_eq!(std::fs::read(path(PAUSE)).unwrap(), [0xff]);
        assert!(repair(pause, read, write));
        assert_eq!(
            load(read).unwrap().working_hours,
            WorkingHours::new(480, 1080)
        );

        assert!(write(PAUSE, "1800000000"));
        // The first 32 bytes alone form a valid value. The entire record is invalid.
        assert!(write(HOURS, &format!("{:030}-1suffix", 0)));
        assert_eq!(
            load(read),
            Err(MessageAlertReadError::InvalidSchedule(
                InvalidMessageAlertSchedule {
                    pause: false,
                    working_hours: true,
                }
            ))
        );
        assert!(repair(MessageAlertScheduleField::WorkingHours, read, write));
        assert_eq!(
            load(read),
            Ok(MessageAlertPreferences {
                enabled: true,
                paused_until: Some(1_800_000_000),
                working_hours: None,
            })
        );
    }
}
