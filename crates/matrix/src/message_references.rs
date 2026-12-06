use std::{collections::HashSet, time::Duration};

use futures_util::{StreamExt as _, stream};
use matrix_sdk::{Client, Room, config::RequestConfig, ruma::EventId};
use matrix_workspace_core::{
    Message, MessageReferenceError, MessageReferenceSource, ReferencedMessages,
};

use crate::{
    message_authors::apply_timeline_authors,
    room_directory::joined_room,
    room_history::{project_timeline, redaction_rules},
};

pub(crate) async fn load_message_references(
    client: Client,
    room_id: &str,
    event_ids: Vec<String>,
    scope: MessageReferenceSource,
) -> Result<ReferencedMessages, MessageReferenceError> {
    let room = joined_room(&client, room_id).ok_or(MessageReferenceError::Unavailable)?;
    let pins: Option<HashSet<_>> = (scope == MessageReferenceSource::Pins).then(|| {
        room.pinned_event_ids()
            .unwrap_or_default()
            .into_iter()
            .collect()
    });
    let results = stream::iter(event_ids)
        .map(|id| async {
            let result = match EventId::parse(&id) {
                Ok(event_id) if pins.as_ref().is_none_or(|pins| pins.contains(&event_id)) => {
                    load_message_reference(&room, &event_id).await
                }
                _ => Err(MessageReferenceError::Unavailable),
            };
            (id, result)
        })
        .buffer_unordered(4)
        .collect()
        .await;
    Ok(results)
}

pub(crate) async fn load_message_reference(
    room: &Room,
    event_id: &EventId,
) -> Result<Message, MessageReferenceError> {
    let config = RequestConfig::short_retry()
        .disable_retry()
        .timeout(Duration::from_secs(8));
    let event = room
        .event(event_id, Some(config))
        .await
        .map_err(reference_error)?;
    if event.kind.is_utd() {
        return Err(MessageReferenceError::MissingKeys);
    }
    let mut timeline = project_timeline([event], &redaction_rules(room));
    if timeline.redactions.iter().any(|id| id == event_id.as_str()) {
        return Err(MessageReferenceError::Deleted);
    }
    apply_timeline_authors(room, &mut timeline).await;
    timeline
        .messages
        .into_iter()
        .find(|message| message.id == event_id.as_str())
        .ok_or(MessageReferenceError::Unavailable)
}

pub(crate) fn reference_error(error: matrix_sdk::Error) -> MessageReferenceError {
    match error
        .as_client_api_error()
        .map(|response| response.status_code.as_u16())
    {
        Some(401 | 403 | 404) => MessageReferenceError::Unavailable,
        _ => MessageReferenceError::RequestFailed,
    }
}
