use matrix_sdk::Client;
use matrix_workspace_core::{ChannelCreationError, MatrixDataSource, Room, RoomKind};

use crate::{private_room_creation::private_encrypted_room, room_directory::project_joined_room};

pub(crate) async fn create_channel(
    client: Client,
    name: String,
) -> Result<Room, ChannelCreationError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ChannelCreationError::MissingName);
    }

    let mut request = private_encrypted_room();
    request.name = Some(name.to_owned());
    let room = client.create_room(request).await.map_err(|error| {
        if error
            .as_client_api_error()
            .is_some_and(|error| error.status_code.as_u16() == 403)
        {
            ChannelCreationError::PermissionDenied
        } else {
            ChannelCreationError::RequestFailed
        }
    })?;
    Ok(project_joined_room(
        &room,
        Some((RoomKind::Channel, name)),
        MatrixDataSource::Homeserver,
    )
    .await)
}
