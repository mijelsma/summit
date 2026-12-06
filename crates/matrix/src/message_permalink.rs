use matrix_sdk::{
    Client, RoomState,
    ruma::{EventId, RoomId},
};
use matrix_workspace_core::MessagePermalinkError;

pub(crate) async fn message_permalink(
    client: Client,
    room_id: String,
    event_id: String,
) -> Result<String, MessagePermalinkError> {
    let room_id = RoomId::parse(&room_id).map_err(|_| MessagePermalinkError::Unavailable)?;
    let event_id = EventId::parse(&event_id).map_err(|_| MessagePermalinkError::Unavailable)?;
    let room = client
        .get_room(&room_id)
        .filter(|room| room.state() == RoomState::Joined && !room.is_space())
        .ok_or(MessagePermalinkError::Unavailable)?;
    room.matrix_to_event_permalink(event_id)
        .await
        .map(|link| link.to_string())
        .map_err(|_| MessagePermalinkError::Unavailable)
}
