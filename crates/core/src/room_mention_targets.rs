use crate::RoomParticipant;

/// Members and the room notification capability for one joined conversation.
pub struct RoomMentionTargets {
    pub members: Vec<RoomParticipant>,
    pub can_mention_room: bool,
}
