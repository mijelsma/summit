use matrix_sdk::{
    Client, RoomState,
    ruma::{DirectUserIdentifier, UserId, events::direct::DirectEventContent},
};
use matrix_workspace_core::{DirectChatError, MatrixDataSource, Room, RoomKind};

use crate::room_directory::{direct_peer_names, is_group, project_joined_room};

pub(crate) async fn open_direct_chat(
    client: Client,
    peer: String,
) -> Result<Room, DirectChatError> {
    let peer = UserId::parse(peer.trim()).map_err(|_| DirectChatError::InvalidUserId)?;
    if client.user_id() == Some(peer.as_ref()) {
        return Err(DirectChatError::OwnAccount);
    }

    let mut existing = None;
    for room in client.get_dm_rooms(&peer) {
        if !is_group(
            &room,
            1,
            direct_peer_names(&room, MatrixDataSource::Homeserver)
                .await
                .len(),
        ) {
            existing = Some(room);
            break;
        }
    }
    if existing.is_none() {
        existing = direct_room_before_sync(&client, &peer).await?;
    }
    let room = if let Some(room) = existing {
        room
    } else {
        client.create_dm(&peer).await.map_err(|error| {
            if error
                .as_client_api_error()
                .is_some_and(|error| error.status_code.as_u16() == 403)
            {
                DirectChatError::PermissionDenied
            } else {
                DirectChatError::RequestFailed
            }
        })?
    };
    Ok(project_joined_room(
        &room,
        Some((RoomKind::Direct, peer.as_str())),
        MatrixDataSource::Homeserver,
    )
    .await)
}

async fn direct_room_before_sync(
    client: &Client,
    peer: &UserId,
) -> Result<Option<matrix_sdk::Room>, DirectChatError> {
    // create_dm writes m.direct to the homeserver. A second request can
    // arrive before sync updates the SDK's local DM index.
    let Some(raw) = client
        .account()
        .fetch_account_data_static::<DirectEventContent>()
        .await
        .map_err(|_| DirectChatError::RequestFailed)?
    else {
        return Ok(None);
    };
    let direct = raw
        .deserialize()
        .map_err(|_| DirectChatError::RequestFailed)?;
    let target: &DirectUserIdentifier = peer.into();
    let Some(candidates) = direct.get(target) else {
        return Ok(None);
    };
    for id in candidates {
        let Some(room) = client
            .get_room(id)
            .filter(|room| room.state() == RoomState::Joined)
        else {
            continue;
        };
        let target_count = direct.values().filter(|rooms| rooms.contains(id)).count();
        if !is_group(
            &room,
            target_count,
            direct_peer_names(&room, MatrixDataSource::Homeserver)
                .await
                .len(),
        ) {
            return Ok(Some(room));
        }
    }
    Ok(None)
}
