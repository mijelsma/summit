use std::{collections::HashSet, time::Duration};

use futures_util::{StreamExt as _, stream};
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
use matrix_workspace_core::{Message, PinChangeError, PinnedMessageError, PinnedMessages};

use crate::{
    message_authors::apply_timeline_authors,
    room_directory::joined_room,
    room_history::{project_timeline, redaction_rules},
};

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

pub(crate) async fn load_pinned_messages(
    client: Client,
    room_id: &str,
    event_ids: Vec<String>,
) -> Result<PinnedMessages, PinnedMessageError> {
    let room = joined_room(&client, room_id).ok_or(PinnedMessageError::Unavailable)?;
    let pins: HashSet<_> = room
        .pinned_event_ids()
        .unwrap_or_default()
        .into_iter()
        .collect();
    let results = stream::iter(event_ids)
        .map(|id| async {
            let result = match EventId::parse(&id) {
                Ok(event_id) if pins.contains(&event_id) => load_pin(&room, &event_id).await,
                _ => Err(PinnedMessageError::Unavailable),
            };
            (id, result)
        })
        .buffer_unordered(4)
        .collect()
        .await;
    Ok(results)
}

async fn load_pin(room: &Room, event_id: &EventId) -> Result<Message, PinnedMessageError> {
    let config = RequestConfig::short_retry()
        .disable_retry()
        .timeout(Duration::from_secs(8));
    let event = room.event(event_id, Some(config)).await.map_err(|error| {
        match error
            .as_client_api_error()
            .map(|response| response.status_code.as_u16())
        {
            Some(401 | 403 | 404) => PinnedMessageError::Unavailable,
            _ => PinnedMessageError::RequestFailed,
        }
    })?;
    if event.kind.is_utd() {
        return Err(PinnedMessageError::MissingKeys);
    }
    let mut timeline = project_timeline([event], &redaction_rules(room));
    if timeline.redactions.iter().any(|id| id == event_id.as_str()) {
        return Err(PinnedMessageError::Deleted);
    }
    apply_timeline_authors(room, &mut timeline).await;
    timeline
        .messages
        .into_iter()
        .find(|message| message.id == event_id.as_str())
        .ok_or(PinnedMessageError::Unavailable)
}
