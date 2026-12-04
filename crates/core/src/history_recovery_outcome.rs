/// Result of requesting the available keys for the account's joined rooms.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryRecoveryOutcome {
    Finished,
    Partial,
}
