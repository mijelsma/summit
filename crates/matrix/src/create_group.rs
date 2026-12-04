use std::collections::BTreeSet;

use matrix_sdk::{Client, ruma::UserId};
use matrix_workspace_core::{GroupCreationError, MatrixDataSource, Room, RoomKind};

use crate::{private_room_creation::private_encrypted_room, room_directory::project_joined_room};

pub(crate) async fn create_group(
    client: Client,
    peers: Vec<String>,
) -> Result<Room, GroupCreationError> {
    let own_user = client.user_id().ok_or(GroupCreationError::SessionChanged)?;
    let mut invited = BTreeSet::new();
    for peer in peers {
        let peer = UserId::parse(peer.trim()).map_err(|_| GroupCreationError::InvalidUserId)?;
        if peer == own_user {
            return Err(GroupCreationError::OwnAccount);
        }
        invited.insert(peer);
    }
    if invited.len() < 2 {
        return Err(GroupCreationError::MissingPeers);
    }

    let initial_label = invited
        .iter()
        .map(|user| user.localpart())
        .collect::<Vec<_>>()
        .join(", ");
    let mut request = private_encrypted_room();
    // Matrix's direct-chat invite flag and account data identify these rooms
    // across clients, while the private preset keeps participant permissions.
    request.is_direct = true;
    request.invite = invited.into_iter().collect();
    let room = client.create_room(request).await.map_err(|error| {
        if error
            .as_client_api_error()
            .is_some_and(|error| error.status_code.as_u16() == 403)
        {
            GroupCreationError::PermissionDenied
        } else {
            GroupCreationError::RequestFailed
        }
    })?;
    Ok(project_joined_room(
        &room,
        Some((RoomKind::Group, &initial_label)),
        MatrixDataSource::Homeserver,
    )
    .await)
}
