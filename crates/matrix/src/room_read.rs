use matrix_sdk::{
    Client, Room,
    room::Receipts,
    ruma::{EventId, events::fully_read::FullyReadEventContent},
};
use matrix_workspace_core::{MarkRoomReadError, RoomReadState};

use crate::room_directory::joined_room;

pub(crate) async fn project_room_read_state(room: &Room) -> RoomReadState {
    let marker = room
        .account_data_static::<FullyReadEventContent>()
        .await
        .ok()
        .flatten()
        .and_then(|event| event.deserialize().ok())
        .map(|event| String::from(event.content.event_id));
    let receipts = room.read_receipts();
    // On a cold sync the event cache may not have resolved the marker yet.
    // Its partial timeline can otherwise count earlier messages as unread.
    let knows_position = receipts.pending.is_empty()
        && receipts.latest_active.as_ref().is_some_and(|receipt| {
            marker
                .as_deref()
                .is_none_or(|marker| receipt.event_id.as_str() == marker)
        });
    let unread_count = if knows_position {
        receipts.num_unread
    } else {
        room.unread_notification_counts().notification_count
    };
    RoomReadState {
        unread_count: u32::try_from(unread_count).unwrap_or(u32::MAX),
        marker,
    }
}

pub(crate) async fn mark_room_read(
    client: Client,
    room_id: &str,
    event_id: &str,
) -> Result<(), MarkRoomReadError> {
    let room = joined_room(&client, room_id).ok_or(MarkRoomReadError::RoomUnavailable)?;
    let event_id = EventId::parse(event_id).map_err(|_| MarkRoomReadError::RoomUnavailable)?;
    // The marker is account data used to restore position. The private
    // receipt also clears notification counts without publishing activity.
    let receipts = Receipts::new()
        .fully_read_marker(event_id.clone())
        .private_read_receipt(event_id);
    room.send_multiple_receipts(receipts)
        .await
        .map_err(|_| MarkRoomReadError::RequestFailed)
}
