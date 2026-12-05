use crate::{MemberAvatar, Message, RoomKind, RoomReadState};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub kind: RoomKind,
    pub topic: String,
    pub read_state: RoomReadState,
    pub messages: Vec<Message>,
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
            read_state: RoomReadState {
                unread_count,
                marker: None,
            },
            messages,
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

    pub fn direct_peer_avatar(&self) -> Option<&MemberAvatar> {
        self.direct_peer_avatar.as_ref()
    }
}
