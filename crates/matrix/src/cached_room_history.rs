use matrix_sdk::{
    Client,
    cross_process_lock::MappedCrossProcessLockState,
    deserialized_responses::TimelineEvent,
    linked_chunk::{ChunkContent, LinkedChunkId},
    ruma::{EventId, RoomId},
};
use matrix_workspace_core::RoomHistoryError;

const MAX_CHUNKS_PER_READ: usize = 6;

/// A bounded snapshot of adjacent events from the SDK's persisted timeline.
pub(crate) struct CachedRoomHistory {
    pub(crate) events: Vec<TimelineEvent>,
    pub(crate) has_earlier: bool,
}

impl CachedRoomHistory {
    pub(crate) async fn read(
        client: &Client,
        room: &RoomId,
        before: Option<&EventId>,
        limit: usize,
    ) -> Result<Self, RoomHistoryError> {
        let lock = client
            .event_cache_store()
            .lock()
            .await
            .map_err(|_| RoomHistoryError::RequestFailed)?;
        // Read under the SDK lock. The SDK remains responsible for reconciling
        // its in-memory state when the lock reports a change by another owner.
        let store = match lock {
            MappedCrossProcessLockState::Clean(store)
            | MappedCrossProcessLockState::Dirty(store) => store,
        };
        let room = LinkedChunkId::Room(room);
        let (mut current, _) = store
            .load_last_chunk(room)
            .await
            .map_err(|_| RoomHistoryError::RequestFailed)?;
        let mut before_index = None;
        if let Some(anchor) = before {
            // Event IDs survive most chunk rewrites. The current position, and
            // not a saved chunk offset, identifies the edge to paginate from.
            let matches = store
                .filter_duplicated_events(room, vec![anchor.to_owned()])
                .await
                .map_err(|_| RoomHistoryError::RequestFailed)?;
            let Some((_, position)) = matches.first() else {
                return Ok(Self {
                    events: Vec::new(),
                    has_earlier: true,
                });
            };
            let identifier = position.chunk_identifier();
            if current
                .as_ref()
                .is_none_or(|chunk| chunk.identifier != identifier)
            {
                let metadata = store
                    .load_all_chunks_metadata(room)
                    .await
                    .map_err(|_| RoomHistoryError::RequestFailed)?;
                let next = metadata
                    .into_iter()
                    .find(|chunk| chunk.identifier == identifier)
                    .and_then(|chunk| chunk.next)
                    .ok_or(RoomHistoryError::RequestFailed)?;
                current = store
                    .load_previous_chunk(room, next)
                    .await
                    .map_err(|_| RoomHistoryError::RequestFailed)?;
                if current
                    .as_ref()
                    .is_none_or(|chunk| chunk.identifier != identifier)
                {
                    return Err(RoomHistoryError::RequestFailed);
                }
            }
            before_index = Some(position.index());
        }

        let mut events = Vec::new();
        let mut has_earlier = false;
        for _ in 0..MAX_CHUNKS_PER_READ {
            let Some(chunk) = current else {
                break;
            };
            let ChunkContent::Items(mut items) = chunk.content else {
                // Pointers to older chunks across a gap establish no
                // continuity. The SDK paginator must resolve the gap.
                has_earlier = true;
                break;
            };
            if let Some(index) = before_index.take() {
                if items.get(index).and_then(TimelineEvent::event_id) != before {
                    return Err(RoomHistoryError::RequestFailed);
                }
                items.truncate(index);
            }
            let remaining = limit - events.len();
            has_earlier = items.len() > remaining || chunk.previous.is_some();
            events.extend(items.into_iter().rev().take(remaining));
            if events.len() == limit || chunk.previous.is_none() {
                break;
            }
            current = store
                .load_previous_chunk(room, chunk.identifier)
                .await
                .map_err(|_| RoomHistoryError::RequestFailed)?;
        }
        events.reverse();
        Ok(Self {
            events,
            has_earlier,
        })
    }
}
