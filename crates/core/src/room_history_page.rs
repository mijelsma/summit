use crate::{MatrixDataSource, RoomTimeline};

#[derive(Clone, Default, Eq, PartialEq)]
pub struct RoomHistoryPage {
    pub source: MatrixDataSource,
    pub timeline: RoomTimeline,
    /// Opaque position for requesting earlier events in the same room and account.
    pub previous: Option<String>,
}
