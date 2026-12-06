use std::time::Duration;

use matrix_sdk::{
    Client,
    room::{IncludeRelations, RelationsOptions},
    ruma::{EventId, events::relation::RelationType},
    timeout::timeout,
};
use matrix_workspace_core::{ConversationTimeline, MessageReferenceError, MessageThreadPage};

use crate::{
    message_authors::apply_timeline_authors,
    message_references::{load_message_reference, reference_error},
    room_directory::joined_room,
    room_history::{project_timeline, redaction_rules},
};

const REPLIES_PER_PAGE: u32 = 30;

pub(crate) async fn load_message_thread(
    client: Client,
    room_id: &str,
    root_id: &str,
    before: Option<String>,
) -> Result<MessageThreadPage, MessageReferenceError> {
    let room = joined_room(&client, room_id).ok_or(MessageReferenceError::Unavailable)?;
    let event_id = EventId::parse(root_id).map_err(|_| MessageReferenceError::Unavailable)?;
    let options = RelationsOptions {
        from: before.clone(),
        limit: Some(REPLIES_PER_PAGE.into()),
        // Filtering on plaintext event type here would exclude encrypted replies.
        include_relations: IncludeRelations::RelationsOfType(RelationType::Thread),
        ..Default::default()
    };
    let (page, root) = futures_util::join!(
        timeout(
            room.relations(event_id.clone(), options),
            Duration::from_secs(8)
        ),
        async {
            if before.is_none() {
                Some(load_message_reference(&room, &event_id).await)
            } else {
                None
            }
        }
    );
    let page = page
        .map_err(|_| MessageReferenceError::RequestFailed)?
        .map_err(reference_error)?;
    let mut timeline = project_timeline(page.chunk.into_iter().rev(), &redaction_rules(&room));
    timeline
        .messages
        .retain(|message| message.thread_root() == Some(root_id));
    apply_timeline_authors(&room, &mut timeline).await;
    let missing_keys = timeline.has_unavailable_encrypted_events;
    let mut conversation = ConversationTimeline::default();
    conversation.append(timeline);
    Ok(MessageThreadPage {
        root,
        replies: conversation.messages().to_vec(),
        older: page
            .next_batch_token
            .filter(|token| Some(token) != before.as_ref()),
        missing_keys,
    })
}
