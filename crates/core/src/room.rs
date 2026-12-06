use std::collections::HashSet;

use crate::{MemberAvatar, Message, RoomFavorite, RoomKind, RoomReadState};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub kind: RoomKind,
    pub topic: String,
    pub favorite: Option<RoomFavorite>,
    pub read_state: RoomReadState,
    pub messages: Vec<Message>,
    pinned_event_ids: Vec<String>,
    can_manage_pins: bool,
    canonical_alias: Option<String>,
    direct_peer_avatar: Option<MemberAvatar>,
}

impl Room {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        topic: impl Into<String>,
        unread_count: u32,
        messages: Vec<Message>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: RoomKind::Channel,
            topic: topic.into(),
            favorite: None,
            read_state: RoomReadState {
                unread_count,
                marker: None,
            },
            messages,
            pinned_event_ids: Vec::new(),
            can_manage_pins: false,
            canonical_alias: None,
            direct_peer_avatar: None,
        }
    }

    pub fn with_kind(mut self, kind: RoomKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn with_canonical_alias(mut self, alias: Option<String>) -> Self {
        self.canonical_alias = alias;
        self
    }

    pub fn canonical_alias(&self) -> Option<&str> {
        self.canonical_alias.as_deref()
    }

    pub fn with_direct_peer_avatar(mut self, avatar: Option<MemberAvatar>) -> Self {
        self.direct_peer_avatar = avatar;
        self
    }

    pub fn with_pin_management(mut self, allowed: bool) -> Self {
        self.can_manage_pins = allowed;
        self
    }

    pub fn can_manage_pins(&self) -> bool {
        self.can_manage_pins
    }

    pub fn with_pinned_event_ids(mut self, event_ids: Vec<String>) -> Self {
        self.set_pinned_event_ids(event_ids);
        self
    }

    pub fn pinned_event_ids(&self) -> &[String] {
        &self.pinned_event_ids
    }

    pub(crate) fn set_pinned_event_ids(&mut self, mut event_ids: Vec<String>) -> bool {
        let mut seen = HashSet::new();
        event_ids.retain(|id| seen.insert(id.clone()));
        if self.pinned_event_ids == event_ids {
            return false;
        }
        self.pinned_event_ids = event_ids;
        true
    }

    pub fn direct_peer_avatar(&self) -> Option<&MemberAvatar> {
        self.direct_peer_avatar.as_ref()
    }
}
