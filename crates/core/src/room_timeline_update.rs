use crate::RoomTimeline;

/// Timeline events received for one joined Matrix room in a sync response.
pub struct RoomTimelineUpdate {
    pub room_id: String,
    pub timeline: RoomTimeline,
}
