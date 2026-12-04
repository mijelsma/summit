#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoomInvitation {
    pub room_id: String,
    pub name: String,
    pub inviter: Option<String>,
}
