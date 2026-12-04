pub struct RoomTypingUpdate {
    pub room_id: String,
    pub participant_count: usize,
    pub participant_labels: Vec<String>,
}
