/// Independently stored parts of a device-local message notification schedule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageAlertScheduleField {
    Pause,
    WorkingHours,
}
