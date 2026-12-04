use crate::InvalidMessageAlertSchedule;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageAlertReadError {
    Unavailable,
    InvalidOptIn,
    InvalidSchedule(InvalidMessageAlertSchedule),
}
