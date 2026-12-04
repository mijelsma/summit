use chrono::{DateTime, Utc};

pub(crate) fn utc_datetime(millis: u64) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp_millis(i64::try_from(millis).ok()?)
}

pub(crate) fn utc_minute_label(time: DateTime<Utc>) -> String {
    time.format("%Y-%m-%d %H:%M UTC").to_string()
}
