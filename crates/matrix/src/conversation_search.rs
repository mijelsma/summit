use matrix_sdk::{
    Client, Room, deserialized_responses::TimelineEvent,
    ruma::api::client::search::search_events::v3,
};
use matrix_workspace_core::{
    ConversationSearchError, ConversationSearchPage, ConversationTimeline, Message,
};

use crate::{
    message_authors::apply_timeline_authors,
    room_directory::joined_room,
    room_history::{project_timeline, redaction_rules},
};

const SEARCH_PAGE_SIZE: u32 = 10;

pub(crate) async fn search_conversation(
    client: Client,
    room_id: String,
    query: String,
    next: Option<String>,
) -> Result<ConversationSearchPage, ConversationSearchError> {
    let room = joined_room(&client, &room_id).ok_or(ConversationSearchError::RoomUnavailable)?;
    if query.trim().is_empty() {
        return Ok(ConversationSearchPage::default());
    }
    let mut encryption = room.encryption_state();
    if encryption.is_unknown() {
        // Never send a query until the room is known to be unencrypted.
        encryption = room
            .latest_encryption_state()
            .await
            .map_err(|_| ConversationSearchError::RequestFailed)?;
    }
    if encryption.is_unknown() {
        return Err(ConversationSearchError::RequestFailed);
    }
    if encryption.is_encrypted() {
        #[cfg(not(target_family = "wasm"))]
        return search_local(&client, &room, &query, next).await;
        #[cfg(target_family = "wasm")]
        return Err(ConversationSearchError::EncryptedSearchUnavailable);
    }
    search_server(&client, &room, query, next).await
}

async fn search_server(
    client: &Client,
    room: &Room,
    query: String,
    next: Option<String>,
) -> Result<ConversationSearchPage, ConversationSearchError> {
    let mut criteria = v3::Criteria::new(query);
    criteria.filter.rooms = Some(vec![room.room_id().to_owned()]);
    criteria.filter.limit = Some(SEARCH_PAGE_SIZE.into());
    criteria.order_by = Some(v3::OrderBy::Recent);
    criteria.event_context.before_limit = 0u32.into();
    criteria.event_context.after_limit = 0u32.into();
    let mut categories = v3::Categories::new();
    categories.room_events = Some(criteria);
    let mut request = v3::Request::new(categories);
    request.next_batch = next.clone();
    let result = client
        .send(request)
        .await
        .map_err(|_| ConversationSearchError::RequestFailed)?
        .search_categories
        .room_events;
    let events = result.results.into_iter().filter_map(|hit| {
        let event = hit.result?;
        let hit_room = event.get_field::<String>("room_id").ok().flatten()?;
        (hit_room == room.room_id().as_str()).then(|| TimelineEvent::from_plaintext(event.cast()))
    });
    Ok(ConversationSearchPage {
        messages: project_search_results(room, events).await,
        next: result
            .next_batch
            .filter(|cursor| Some(cursor) != next.as_ref()),
    })
}

#[cfg(not(target_family = "wasm"))]
async fn search_local(
    client: &Client,
    room: &Room,
    query: &str,
    next: Option<String>,
) -> Result<ConversationSearchPage, ConversationSearchError> {
    let offset = match next {
        Some(value) => value
            .parse()
            .map_err(|_| ConversationSearchError::RequestFailed)?,
        None => 0,
    };
    let page_size = SEARCH_PAGE_SIZE as usize;
    let matches = room
        .search(query, page_size + 1, Some(offset))
        .await
        .map_err(|_| ConversationSearchError::RequestFailed)?;
    let next = (matches.events.len() > page_size).then(|| (offset + page_size).to_string());
    let (cache, _keep_cache) = client
        .event_cache()
        .ok_or(ConversationSearchError::RequestFailed)?
        .room(room.room_id())
        .await
        .map_err(|_| ConversationSearchError::RequestFailed)?;
    let events = futures_util::future::join_all(matches.events.into_iter().take(page_size).map(
        |(_, id)| {
            let cache = &cache;
            async move { cache.find_event(&id).await.ok().flatten() }
        },
    ))
    .await;
    Ok(ConversationSearchPage {
        messages: project_search_results(room, events.into_iter().flatten()).await,
        next,
    })
}

async fn project_search_results(
    room: &Room,
    events: impl IntoIterator<Item = TimelineEvent>,
) -> Vec<Message> {
    let mut projected = project_timeline(events, &redaction_rules(room));
    apply_timeline_authors(room, &mut projected).await;
    let mut timeline = ConversationTimeline::default();
    timeline.append(projected);
    timeline
        .messages()
        .iter()
        .rev()
        .filter(|message| !message.is_redacted())
        .cloned()
        .collect()
}
