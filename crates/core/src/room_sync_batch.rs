use std::collections::BTreeMap;

use crate::{
    IncomingCallAlert, IncomingMessageAlert, RoomDirectory, RoomFavorite, RoomReadUpdate,
    RoomTimelineUpdate, RoomTypingUpdate,
};

#[derive(Default)]
pub struct RoomSyncBatch {
    pub directory: Option<RoomDirectory>,
    pub pin_updates: BTreeMap<String, Vec<String>>,
    pub favorite_updates: BTreeMap<String, Option<RoomFavorite>>,
    pub timelines: Vec<RoomTimelineUpdate>,
    /// Rooms whose sync timeline omitted events before the returned range.
    pub history_gaps: Vec<String>,
    pub read_updates: Vec<RoomReadUpdate>,
    pub typing_updates: Vec<RoomTypingUpdate>,
    pub message_alerts: Vec<IncomingMessageAlert>,
    pub call_alerts: Vec<IncomingCallAlert>,
    pub notification_rules_changed: bool,
}
