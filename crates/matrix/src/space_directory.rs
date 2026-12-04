use std::{cmp::Reverse, collections::BTreeMap};

use matrix_sdk::{
    Room,
    deserialized_responses::SyncOrStrippedState,
    ruma::{
        OwnedRoomId,
        events::{
            SyncStateEvent, room::create::RoomCreateEventContent,
            space::child::SpaceChildEventContent,
        },
    },
};
use matrix_workspace_core::MatrixSpace;

use crate::room_directory::room_name;

pub(crate) async fn project_spaces(joined_rooms: &BTreeMap<OwnedRoomId, Room>) -> Vec<MatrixSpace> {
    let mut spaces = Vec::new();
    let mut room_created = BTreeMap::new();
    for space in joined_rooms.values().filter(|room| room.is_space()) {
        let events = space
            .get_state_events_static::<SpaceChildEventContent>()
            .await
            .unwrap_or_default();
        let mut children = Vec::new();
        for event in events {
            let Ok(SyncOrStrippedState::Sync(SyncStateEvent::Original(event))) =
                event.deserialize()
            else {
                continue;
            };
            let Some(child) = joined_rooms.get(&event.state_key) else {
                continue;
            };
            if event.content.via.is_empty() || child.room_id() == space.room_id() {
                continue;
            }
            // Matrix orders links by explicit order, then by the child's
            // creation time and room ID. Read each timestamp at most once.
            let room_id = event.state_key;
            let created_at = if let Some(time) = room_created.get(&room_id) {
                *time
            } else {
                let timestamp = created_at(child).await;
                room_created.insert(room_id.clone(), timestamp);
                timestamp
            };
            let order = event.content.order;
            children.push((
                Reverse(order.is_some()),
                order,
                Reverse(created_at.is_some()),
                created_at,
                room_id,
            ));
        }
        children.sort_unstable();
        spaces.push(MatrixSpace {
            id: space.room_id().to_string(),
            name: room_name(space, None).await,
            child_ids: children
                .into_iter()
                .map(|(_, _, _, _, id)| id.to_string())
                .collect(),
        });
    }
    spaces.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| left.id.cmp(&right.id))
    });
    spaces
}

async fn created_at(room: &Room) -> Option<u64> {
    let create = room
        .get_state_event_static::<RoomCreateEventContent>()
        .await
        .ok()??;
    match create.deserialize().ok()? {
        SyncOrStrippedState::Sync(event) => Some(event.origin_server_ts().get().into()),
        SyncOrStrippedState::Stripped(_) => None,
    }
}
