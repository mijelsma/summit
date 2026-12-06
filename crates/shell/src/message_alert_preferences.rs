use std::io::ErrorKind;

use matrix_workspace_core::{
    CallRingtone, DockAlertPreferences, InvalidMessageAlertSchedule, MessageAlertChange,
    MessageAlertPreferences, MessageAlertPreferencesRead, MessageAlertReadError,
    MessageAlertScheduleField, MessageAlertScope, MessageAlertSound, NotificationSoundEvent,
    SummitSound, WorkingDays, WorkingHours, WorkingTimeRange,
};

const OPT_IN: &str = "";
const PAUSE: &str = ".pause";
const HOURS: &str = ".hours";
const SOUND: &str = ".sound";
const SCOPE: &str = ".scope";
const SHOW_PREVIEW: &str = ".show-preview";
const MUTE_SOUNDS: &str = ".mute-sounds";
const DOCK_BADGE: &str = ".dock-badge";
const DOCK_BOUNCE: &str = ".dock-bounce";
const DOCK_BOUNCE_ONCE: &str = ".dock-bounce-once";
const CUSTOM_HOURS_PREFIX: &str = "custom:";

#[cfg(not(target_family = "wasm"))]
pub(crate) fn read_native_record(
    record: &std::path::Path,
    suffix: &str,
) -> Result<Option<String>, ErrorKind> {
    use crate::native_preference_file::{read_bounded_value, read_value};

    // Seven ranges of up to nine bytes, separated by six commas.
    let result = if suffix == HOURS {
        read_bounded_value(record, CUSTOM_HOURS_PREFIX.len() as u64 + 7 * 9 + 6)
    } else {
        read_value(record)
    };
    result.map_err(|error| error.kind())
}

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
            scope: match read(SCOPE) {
                Ok(None) => MessageAlertScope::Everything,
                Ok(Some(value)) if value == "everything" => MessageAlertScope::Everything,
                // A failed read must not expand an account's notification scope.
                _ => MessageAlertScope::MentionsAndDirectMessages,
            },
            show_preview: matches!(read(SHOW_PREVIEW), Ok(Some(value)) if value == "true"),
            mute_sounds: match read(MUTE_SOUNDS) {
                Ok(None) => false,
                // An unreadable record should never unmute a device.
                value => !matches!(value, Ok(Some(value)) if value == "false"),
            },
            dock: DockAlertPreferences {
                badge: match read(DOCK_BADGE) {
                    Ok(None) => true,
                    value => matches!(value, Ok(Some(value)) if value == "true"),
                },
                bounce: matches!(read(DOCK_BOUNCE), Ok(Some(value)) if value == "true"),
                // Missing or damaged options cannot enable a repeated bounce.
                bounce_once: !matches!(read(DOCK_BOUNCE_ONCE), Ok(Some(value)) if value == "false"),
            },
            sound: read_sound(&mut read, NotificationSoundEvent::NewMessage),
            sent_sound: read_sound(&mut read, NotificationSoundEvent::MessageSent),
            open_conversation_sound: read_sound(
                &mut read,
                NotificationSoundEvent::OpenConversation,
            ),
            call_sound: read_sound(&mut read, NotificationSoundEvent::IncomingCall),
        }),
        (pause, hours) => Err(MessageAlertReadError::InvalidSchedule(
            InvalidMessageAlertSchedule {
                pause: pause.is_err(),
                working_hours: hours.is_err(),
            },
        )),
    }
}

fn sound_record(event: NotificationSoundEvent) -> &'static str {
    match event {
        NotificationSoundEvent::NewMessage => SOUND,
        NotificationSoundEvent::MessageSent => ".sound-sent",
        NotificationSoundEvent::OpenConversation => ".sound-open-conversation",
        NotificationSoundEvent::IncomingCall => ".sound-call",
    }
}

fn read_sound(
    read: &mut impl FnMut(&str) -> Result<Option<String>, ErrorKind>,
    event: NotificationSoundEvent,
) -> MessageAlertSound {
    match read(sound_record(event)) {
        Ok(Some(value)) => match value.as_str() {
            "system" if event.uses_system_notification() => MessageAlertSound::SystemDefault,
            key => SummitSound::ALL
                .into_iter()
                .chain(
                    CallRingtone::ALL
                        .into_iter()
                        .filter(|_| event == NotificationSoundEvent::IncomingCall)
                        .map(SummitSound::Ringtone),
                )
                .find(|sound| sound.preference_key() == key)
                .map_or(MessageAlertSound::Silent, MessageAlertSound::Custom),
        },
        Ok(None) => event.default_sound(),
        // A failed read must not make an otherwise quiet device play sound.
        Err(_) => MessageAlertSound::Silent,
    }
}

fn parse_hours(record: &str) -> Option<WorkingHours> {
    if let Some(record) = record.strip_prefix(CUSTOM_HOURS_PREFIX) {
        let mut ranges = record.split(',');
        let mut week = [None; 7];
        for day in &mut week {
            let value = ranges.next()?;
            if value != "off" {
                *day = Some(parse_range(value)?);
            }
        }
        return ranges
            .next()
            .is_none()
            .then_some(WorkingHours::Custom(week));
    }
    let (value, days) = match record.strip_suffix(":weekdays") {
        Some(value) => (value, WorkingDays::Weekdays),
        None => (record, WorkingDays::EveryDay),
    };
    Some(WorkingHours::Repeating {
        range: parse_range(value)?,
        days,
    })
}

fn parse_range(value: &str) -> Option<WorkingTimeRange> {
    let (start, end) = value.split_once('-')?;
    WorkingTimeRange::new(start.parse().ok()?, end.parse().ok()?)
}

fn hour_record(hours: WorkingHours) -> String {
    fn interval(range: WorkingTimeRange) -> String {
        format!("{}-{}", range.start(), range.end())
    }

    match hours {
        WorkingHours::Repeating {
            range,
            days: WorkingDays::EveryDay,
        } => interval(range),
        WorkingHours::Repeating {
            range,
            days: WorkingDays::Weekdays,
        } => {
            format!("{}:weekdays", interval(range))
        }
        WorkingHours::Custom(week) => {
            let days = week.map(|range| range.map_or_else(|| "off".into(), interval));
            format!("{CUSTOM_HOURS_PREFIX}{}", days.join(","))
        }
    }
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
        MessageAlertChange::WorkingHours(hours) => {
            (HOURS, hours.map(hour_record).unwrap_or_default())
        }
        MessageAlertChange::Scope(scope) => (
            SCOPE,
            match scope {
                MessageAlertScope::Everything => "everything",
                MessageAlertScope::MentionsAndDirectMessages => "mentions-and-dms",
            }
            .into(),
        ),
        MessageAlertChange::ShowPreview(show) => (SHOW_PREVIEW, show.to_string()),
        MessageAlertChange::MuteSounds(mute) => (MUTE_SOUNDS, mute.to_string()),
        MessageAlertChange::DockBadge(enabled) => (DOCK_BADGE, enabled.to_string()),
        MessageAlertChange::DockBounce(enabled) => (DOCK_BOUNCE, enabled.to_string()),
        MessageAlertChange::DockBounceOnce(enabled) => (DOCK_BOUNCE_ONCE, enabled.to_string()),
        MessageAlertChange::Sound(event, sound) => (
            sound_record(event),
            match sound {
                MessageAlertSound::Silent => "silent",
                MessageAlertSound::SystemDefault => "system",
                MessageAlertSound::Custom(sound) => sound.preference_key(),
            }
            .into(),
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
        let weekdays = WorkingHours::Repeating {
            range: WorkingTimeRange::new(540, 1020).unwrap(),
            days: WorkingDays::Weekdays,
        };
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
    fn custom_hours_require_exactly_seven_valid_ranges_or_days_off() {
        let hours = WorkingHours::Custom([
            None,
            WorkingTimeRange::new(600, 615),
            WorkingTimeRange::new(1320, 360),
            None,
            WorkingTimeRange::new(480, 720),
            None,
            None,
        ]);
        assert_eq!(
            record(MessageAlertChange::WorkingHours(Some(hours))),
            (
                HOURS,
                "custom:off,600-615,1320-360,off,480-720,off,off".into()
            )
        );
        assert_eq!(parse_hours(&hour_record(hours)), Some(hours));
        for value in [
            "custom:off,off,off,off,off,off",
            "custom:off,off,off,off,off,off,off,off",
            "custom:off,off,off,off,off,off,1440-1",
            "custom:off,off,off,off,off,off,300-300",
            "custom:off,off,off,off,off,off,",
        ] {
            assert_eq!(parse_hours(value), None, "{value}");
        }
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn the_native_store_accepts_a_full_custom_week_and_rejects_an_oversized_record() {
        use crate::native_preference_file::write_value;

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("account.hours");
        let hours = WorkingHours::Custom([WorkingTimeRange::new(1020, 1320); 7]);
        let read = |suffix: &str| {
            if suffix == HOURS {
                read_native_record(&path, suffix)
            } else {
                Ok(None)
            }
        };
        assert!(save(
            MessageAlertChange::WorkingHours(Some(hours)),
            read,
            |suffix, value| {
                assert_eq!(suffix, HOURS);
                assert!(value.len() > 32);
                write_value(&path, value).is_ok()
            }
        ));
        assert_eq!(load(read).unwrap().working_hours, Some(hours));
        write_value(&path, &format!("{}x", hour_record(hours))).unwrap();
        assert_eq!(
            read_native_record(&path, HOURS),
            Err(ErrorKind::InvalidData)
        );
    }

    #[test]
    fn scope_preserves_legacy_delivery_and_round_trips_independently() {
        let records = std::cell::RefCell::new(HashMap::from([(OPT_IN, "enabled".to_owned())]));
        let read = |key: &str| Ok(records.borrow().get(key).cloned());
        assert_eq!(load(read).unwrap().scope, MessageAlertScope::Everything);
        assert!(save(
            MessageAlertChange::Scope(MessageAlertScope::MentionsAndDirectMessages),
            read,
            |key, value| {
                assert_eq!(key, SCOPE);
                records.borrow_mut().insert(SCOPE, value.into());
                true
            }
        ));
        let prefs = load(read).unwrap();
        assert_eq!(prefs.scope, MessageAlertScope::MentionsAndDirectMessages);
        assert!(prefs.enabled);
        assert_eq!(records.borrow()[OPT_IN], "enabled");
        assert_eq!(records.borrow()[SCOPE], "mentions-and-dms");
    }

    #[test]
    fn summit_is_the_default_sound_without_overriding_saved_choices() {
        let defaults = load(|_| Ok(None)).unwrap();
        assert_eq!(
            defaults.sound,
            MessageAlertSound::Custom(SummitSound::Beacon)
        );
        assert_eq!(SummitSound::Beacon.name(), "Summit");

        for (saved, expected) in [
            ("system", MessageAlertSound::SystemDefault),
            ("silent", MessageAlertSound::Silent),
            ("summit", MessageAlertSound::Custom(SummitSound::Signature)),
            ("beacon", MessageAlertSound::Custom(SummitSound::Beacon)),
        ] {
            let prefs = load(|key| Ok((key == SOUND).then(|| saved.to_owned()))).unwrap();
            assert_eq!(prefs.sound, expected);
        }
    }

    #[test]
    fn ringtone_preferences_apply_only_to_calls_and_preserve_saved_choices() {
        let defaults = load(|_| Ok(None)).unwrap();
        assert_eq!(
            defaults.sound,
            MessageAlertSound::Custom(SummitSound::Beacon)
        );
        assert_eq!(defaults.sent_sound, MessageAlertSound::Silent);
        assert_eq!(
            defaults.open_conversation_sound,
            MessageAlertSound::Custom(SummitSound::Pebble)
        );
        assert_eq!(defaults.call_sound, MessageAlertSound::SystemDefault);
        assert_eq!(
            defaults.call_sound.call_ringtone(),
            Some(CallRingtone::Switchboard)
        );

        for tone in CallRingtone::ALL {
            let sound = MessageAlertSound::Custom(SummitSound::Ringtone(tone));
            let (key, saved) = record(MessageAlertChange::Sound(
                NotificationSoundEvent::IncomingCall,
                sound,
            ));
            let preferences =
                load(|suffix| Ok((suffix == key || suffix == SOUND).then(|| saved.clone())))
                    .unwrap();
            assert_eq!(preferences.call_sound, sound);
            assert_eq!(preferences.sound, MessageAlertSound::Silent);
        }
    }

    #[test]
    fn original_sounds_round_trip_independently_for_each_category() {
        for event in NotificationSoundEvent::ALL {
            for sound in SummitSound::ALL {
                let sound = MessageAlertSound::Custom(sound);
                let (key, saved) = record(MessageAlertChange::Sound(event, sound));
                let prefs = load(|suffix| Ok((suffix == key).then(|| saved.clone()))).unwrap();
                for category in NotificationSoundEvent::ALL {
                    let expected = if category == event {
                        sound
                    } else {
                        category.default_sound()
                    };
                    assert_eq!(prefs.effective_sound(category), expected);
                }
            }
        }
    }

    #[test]
    fn sound_writes_only_its_own_record_and_unknown_values_stay_silent() {
        let records = std::cell::RefCell::new(HashMap::from([
            (OPT_IN, "enabled".to_owned()),
            (PAUSE, "1800000000".to_owned()),
            (HOURS, "540-1020:weekdays".to_owned()),
            (SOUND, "unknown".to_owned()),
        ]));
        let read = |key: &str| Ok(records.borrow().get(key).cloned());
        assert_eq!(load(read).unwrap().sound, MessageAlertSound::Silent);
        assert!(save(
            MessageAlertChange::Sound(
                NotificationSoundEvent::NewMessage,
                MessageAlertSound::SystemDefault
            ),
            read,
            |key, value| {
                assert_eq!(key, SOUND);
                records.borrow_mut().insert(SOUND, value.to_owned());
                true
            }
        ));
        let prefs = load(read).unwrap();
        assert_eq!(prefs.sound, MessageAlertSound::SystemDefault);
        assert!(prefs.enabled);
        assert_eq!(prefs.paused_until, Some(1_800_000_000));
        assert_eq!(prefs.working_hours, parse_hours("540-1020:weekdays"));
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
    fn dock_preferences_have_safe_defaults_and_save_independently() {
        let mut records = HashMap::from([(OPT_IN, "enabled".to_owned())]);
        let legacy = load(|key| Ok(records.get(key).cloned())).unwrap();
        assert!(legacy.dock.badge && legacy.dock.bounce_once);
        assert_eq!(legacy.dock.bounce_mode(), None);

        for change in [
            MessageAlertChange::DockBadge(false),
            MessageAlertChange::DockBounce(true),
            MessageAlertChange::DockBounceOnce(false),
        ] {
            let (key, value) = record(change);
            records.insert(key, value);
        }
        let configured = load(|key| Ok(records.get(key).cloned())).unwrap();
        assert!(configured.enabled && !configured.dock.badge);
        assert_eq!(
            configured.dock.bounce_mode(),
            Some(matrix_workspace_core::DockBounce::UntilActive)
        );

        let (key, value) = record(MessageAlertChange::DockBounce(false));
        records.insert(key, value);
        let disabled = load(|key| Ok(records.get(key).cloned())).unwrap();
        assert_eq!(disabled.dock.bounce_mode(), None);
        assert!(!disabled.dock.bounce_once);

        records.insert(DOCK_BOUNCE, "true".into());
        let damaged = load(|key| match key {
            DOCK_BADGE | DOCK_BOUNCE_ONCE => Err(ErrorKind::InvalidData),
            _ => Ok(records.get(key).cloned()),
        })
        .unwrap();
        assert!(!damaged.dock.badge);
        assert_eq!(
            damaged.dock.bounce_mode(),
            Some(matrix_workspace_core::DockBounce::Once)
        );
    }

    #[test]
    fn appearance_choices_round_trip_without_changing_the_selected_sound() {
        let mut records = HashMap::from([(SOUND, "system".to_owned())]);
        let legacy = load(|key| Ok(records.get(key).cloned())).unwrap();
        assert!(!legacy.show_preview && !legacy.mute_sounds);
        assert_eq!(
            legacy.effective_sound(NotificationSoundEvent::NewMessage),
            MessageAlertSound::SystemDefault
        );

        for change in [
            MessageAlertChange::ShowPreview(true),
            MessageAlertChange::MuteSounds(true),
        ] {
            let (key, value) = record(change);
            records.insert(key, value);
        }
        let muted = load(|key| Ok(records.get(key).cloned())).unwrap();
        assert!(muted.show_preview && muted.mute_sounds);
        assert_eq!(muted.sound, MessageAlertSound::SystemDefault);
        assert_eq!(
            muted.effective_sound(NotificationSoundEvent::NewMessage),
            MessageAlertSound::Silent
        );
        let (key, value) = record(MessageAlertChange::MuteSounds(false));
        records.insert(key, value);
        let unmuted = load(|key| Ok(records.get(key).cloned())).unwrap();
        assert!(unmuted.show_preview);
        assert_eq!(
            unmuted.effective_sound(NotificationSoundEvent::NewMessage),
            MessageAlertSound::SystemDefault
        );

        let damaged = load(|key| match key {
            SHOW_PREVIEW | MUTE_SOUNDS => Err(ErrorKind::InvalidData),
            _ => Ok(records.get(key).cloned()),
        })
        .unwrap();
        assert!(!damaged.show_preview && damaged.mute_sounds);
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
                working_hours: hours,
                ..Default::default()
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
        use crate::native_preference_file::write_value;

        let directory = tempfile::tempdir().unwrap();
        let path = |suffix: &str| directory.path().join(format!("account{suffix}"));
        let read = |suffix: &str| read_native_record(&path(suffix), suffix);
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
        // The leading interval is valid. The entire record is invalid.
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
                ..Default::default()
            })
        );
    }
}
