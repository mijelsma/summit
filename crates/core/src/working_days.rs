#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorkingDays {
    #[default]
    EveryDay,
    Weekdays,
}
