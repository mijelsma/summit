use std::time::Duration;

use matrix_sdk::{
    Client, Room,
    config::RequestConfig,
    ruma::{
        EventId,
        api::client::state::send_state_event,
        events::{
            EmptyStateKey, StateEventType, room::pinned_events::RoomPinnedEventsEventContent,
        },
    },
};
use matrix_workspace_core::PinChangeError;

use crate::room_directory::joined_room;

pub(crate) fn project_pin_ids(room: &Room) -> Vec<String> {
    room.pinned_event_ids()
        .unwrap_or_default()
        .into_iter()
        .map(Into::into)
        .collect()
}

pub(crate) async fn can_manage_pins(room: &Room) -> bool {
    room.power_levels_or_default()
        .await
        .user_can_send_state(room.own_user_id(), StateEventType::RoomPinnedEvents)
}

pub(crate) async fn set_message_pinned(
    client: Client,
    room_id: &str,
    event_id: &str,
    pinned: bool,
) -> Result<(), PinChangeError> {
    let room = joined_room(&client, room_id).ok_or(PinChangeError::Unavailable)?;
    if !can_manage_pins(&room).await {
        return Err(PinChangeError::PermissionDenied);
    }
    let event_id = EventId::parse(event_id).map_err(|_| PinChangeError::Unavailable)?;
    // Read the latest state before replacing the list, including any earlier
    // write whose acknowledgement was lost or has yet to reach local sync.
    let mut ids = room
        .load_pinned_events()
        .await
        .map_err(map_pin_write_error)?
        .unwrap_or_default();
    if ids.contains(&event_id) == pinned {
        return Ok(());
    }
    if pinned {
        ids.push(event_id);
    } else {
        ids.retain(|id| id != &event_id);
    }
    let request = send_state_event::v3::Request::new(
        room.room_id().to_owned(),
        &EmptyStateKey,
        &RoomPinnedEventsEventContent::new(ids),
    )
    .map_err(|_| PinChangeError::RequestFailed)?;
    // Retrying the same replacement could undo another client's subsequent write.
    client
        .send(request)
        .with_request_config(
            RequestConfig::short_retry()
                .disable_retry()
                .timeout(Duration::from_secs(8)),
        )
        .await
        .map_err(|error| map_pin_write_error(error.into()))?;
    Ok(())
}

fn map_pin_write_error(error: matrix_sdk::Error) -> PinChangeError {
    match error
        .as_client_api_error()
        .map(|response| response.status_code.as_u16())
    {
        Some(403) => PinChangeError::PermissionDenied,
        Some(401 | 404) => PinChangeError::Unavailable,
        _ => PinChangeError::RequestFailed,
    }
}
