use crate::MessageAlertScheduleField;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidMessageAlertSchedule {
    pub pause: bool,
    pub working_hours: bool,
}

impl InvalidMessageAlertSchedule {
    pub fn contains(self, field: MessageAlertScheduleField) -> bool {
        match field {
            MessageAlertScheduleField::Pause => self.pause,
            MessageAlertScheduleField::WorkingHours => self.working_hours,
        }
    }
}
