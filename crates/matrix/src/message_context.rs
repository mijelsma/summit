use std::time::Duration;

use matrix_sdk::{Client, config::RequestConfig, ruma::EventId};
use matrix_workspace_core::{ConversationTimeline, MessageContextPage, MessageReferenceError};

use crate::{
    message_authors::apply_timeline_authors,
    message_references::reference_error,
    room_directory::joined_room,
    room_history::{project_timeline, redaction_rules},
};

const CONTEXT_EVENTS: u32 = 20;

pub(crate) async fn load_message_context(
    client: Client,
    room_id: &str,
    event_id: &str,
) -> Result<MessageContextPage, MessageReferenceError> {
    let room = joined_room(&client, room_id).ok_or(MessageReferenceError::Unavailable)?;
    let id = EventId::parse(event_id).map_err(|_| MessageReferenceError::Unavailable)?;
    let config = RequestConfig::short_retry()
        .disable_retry()
        .timeout(Duration::from_secs(8));
    let context = room
        .event_with_context(&id, true, CONTEXT_EVENTS.into(), Some(config))
        .await
        .map_err(reference_error)?;
    let target = context
        .event
        .filter(|event| event.event_id() == Some(id.as_ref()))
        .ok_or(MessageReferenceError::Unavailable)?;
    if target.kind.is_utd() {
        return Err(MessageReferenceError::MissingKeys);
    }

    // Matrix returns the events before the target in reverse conversation order.
    let events = context
        .events_before
        .into_iter()
        .rev()
        .chain([target])
        .chain(context.events_after);
    let mut projected = project_timeline(events, &redaction_rules(&room));
    apply_timeline_authors(&room, &mut projected).await;
    let mut timeline = ConversationTimeline::default();
    timeline.append(projected);
    if timeline.is_event_redacted(event_id) {
        return Err(MessageReferenceError::Deleted);
    }
    if !timeline
        .messages()
        .iter()
        .any(|message| message.id == event_id)
    {
        return Err(MessageReferenceError::Unavailable);
    }
    Ok(MessageContextPage {
        messages: timeline.messages().to_vec(),
        missing_keys: timeline.has_unavailable_encrypted_events(),
    })
}
