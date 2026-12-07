use std::{collections::VecDeque, time::Duration};

use matrix_sdk::{Client, Room, timeout::timeout};
use tokio::{task::JoinSet, time::Instant};

use crate::room_history::redaction_rules;

const PAGE_SIZE: u16 = 100;
const PAUSE_BETWEEN_PAGES: Duration = Duration::from_millis(350);
const RETRY_DELAY: Duration = Duration::from_secs(300);
const PAGE_TIMEOUT: Duration = Duration::from_secs(15);

/// The active account owns this task. Dropping it aborts indexing before a
/// switched or revoked account can enqueue more history requests.
#[derive(Default)]
pub(crate) struct EncryptedHistoryIndex {
    task: JoinSet<()>,
    last_start: Option<Instant>,
}

impl EncryptedHistoryIndex {
    pub(crate) fn start(&mut self, client: &Client) {
        self.task.try_join_next();
        if !self.task.is_empty()
            || self
                .last_start
                .is_some_and(|start| start.elapsed() < RETRY_DELAY)
        {
            return;
        }
        let mut rooms: VecDeque<_> = client
            .joined_rooms()
            .into_iter()
            .filter(searchable)
            .map(|room| (room, true))
            .collect();
        if rooms.is_empty() {
            return;
        }
        let client = client.clone();
        self.last_start = Some(Instant::now());
        self.task.spawn(async move {
            // Give the initial sync and visible history requests a head start.
            tokio::time::sleep(Duration::from_secs(2)).await;
            let Some(cache) = client.event_cache() else {
                return;
            };
            while let Some((room, first_page)) = rooms.pop_front() {
                if !searchable(&room) {
                    continue;
                }
                let Ok((history, _keep_cache)) = cache.room(room.room_id()).await else {
                    continue;
                };
                if first_page && let Ok(events) = history.events().await {
                    // Events cached by older builds may predate the search index.
                    let _ = client
                        .search_index()
                        .lock()
                        .await
                        .bulk_handle_timeline_event(
                            events.into_iter(),
                            &history,
                            room.room_id(),
                            &redaction_rules(&room),
                        )
                        .await;
                }
                let Ok(Ok(page)) = timeout(
                    history.pagination().run_backwards_once(PAGE_SIZE),
                    PAGE_TIMEOUT,
                )
                .await
                else {
                    continue;
                };
                // The SDK indexes newly fetched events. Replaying a page also
                // covers events from SDK stores created before search existed.
                let _ = client
                    .search_index()
                    .lock()
                    .await
                    .bulk_handle_timeline_event(
                        page.events.into_iter(),
                        &history,
                        room.room_id(),
                        &redaction_rules(&room),
                    )
                    .await;
                if !page.reached_start {
                    rooms.push_back((room, false));
                }
                tokio::time::sleep(PAUSE_BETWEEN_PAGES).await;
            }
        });
    }

    pub(crate) async fn stop(&mut self) {
        self.task.shutdown().await;
    }
}

fn searchable(room: &Room) -> bool {
    room.state() == matrix_sdk::RoomState::Joined
        && !room.is_space()
        && room.encryption_state().is_encrypted()
}
