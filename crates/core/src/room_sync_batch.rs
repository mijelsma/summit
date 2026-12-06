use crate::{
    IncomingCallAlert, IncomingMessageAlert, RoomDirectory, RoomReadUpdate, RoomTimelineUpdate,
    RoomTypingUpdate,
};

#[derive(Default)]
pub struct RoomSyncBatch {
    pub directory: Option<RoomDirectory>,
    pub timelines: Vec<RoomTimelineUpdate>,
    pub read_updates: Vec<RoomReadUpdate>,
    pub typing_updates: Vec<RoomTypingUpdate>,
    pub message_alerts: Vec<IncomingMessageAlert>,
    pub call_alerts: Vec<IncomingCallAlert>,
    pub notification_rules_changed: bool,
}
