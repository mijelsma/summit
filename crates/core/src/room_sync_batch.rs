use std::collections::BTreeMap;

use crate::{
    IncomingMessageAlert, RoomDirectory, RoomReadUpdate, RoomTimelineUpdate, RoomTypingUpdate,
};

#[derive(Default)]
pub struct RoomSyncBatch {
    pub directory: Option<RoomDirectory>,
    pub pin_updates: BTreeMap<String, Vec<String>>,
    pub timelines: Vec<RoomTimelineUpdate>,
    pub read_updates: Vec<RoomReadUpdate>,
    pub typing_updates: Vec<RoomTypingUpdate>,
    pub message_alerts: Vec<IncomingMessageAlert>,
    pub notification_rules_changed: bool,
}
