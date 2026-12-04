use crate::RoomReadState;

pub struct RoomReadUpdate {
    pub room_id: String,
    pub state: RoomReadState,
}
