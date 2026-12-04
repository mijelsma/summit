use matrix_sdk::{
    Client, HttpError, RoomState,
    ruma::{
        RoomId, RoomOrAliasId, api::client::state::get_state_event_for_key::v3::Request,
        events::StateEventType, room::RoomType,
    },
};
use matrix_workspace_core::{ChannelJoinError, MatrixDataSource, Room};

use crate::room_directory::project_joined_room;

pub(crate) async fn join_channel(
    client: Client,
    address: String,
) -> Result<Room, ChannelJoinError> {
    let address = address.trim();
    if address.chars().any(char::is_whitespace) {
        return Err(ChannelJoinError::InvalidAddress);
    }
    let target = RoomOrAliasId::parse(address).map_err(|_| ChannelJoinError::InvalidAddress)?;
    let (room_id, via) = match <&RoomId>::try_from(&*target) {
        Ok(room_id) => (room_id.to_owned(), Vec::new()),
        Err(alias) => {
            let resolved = client
                .resolve_room_alias(alias)
                .await
                .map_err(|error| map_http_error(&error))?;
            (resolved.room_id, resolved.servers)
        }
    };
    let known_room = client.get_room(&room_id);
    if known_room.as_ref().is_some_and(|room| room.is_space()) {
        return Err(ChannelJoinError::Space);
    }
    let room = match known_room {
        Some(room) if room.state() == RoomState::Joined => room,
        _ => client
            .join_room_by_id_or_alias((&*room_id).into(), &via)
            .await
            .map_err(|error| match error {
                matrix_sdk::Error::Http(error) => map_http_error(&error),
                _ => ChannelJoinError::RequestFailed,
            })?,
    };

    // The local SDK room can precede its creation event after joining.
    let room_type = match room.create_content() {
        Some(content) => content.room_type,
        None => client
            .send(Request::new(
                room_id,
                StateEventType::RoomCreate,
                String::new(),
            ))
            .await
            .map_err(|_| ChannelJoinError::RequestFailed)?
            .into_content()
            .get_field::<RoomType>("type")
            .map_err(|_| ChannelJoinError::RequestFailed)?,
    };
    if room_type == Some(RoomType::Space) {
        return Err(ChannelJoinError::Space);
    }
    Ok(project_joined_room(&room, None, MatrixDataSource::Homeserver).await)
}

fn map_http_error(error: &HttpError) -> ChannelJoinError {
    match error
        .as_client_api_error()
        .map(|error| error.status_code.as_u16())
    {
        Some(403) => ChannelJoinError::PermissionDenied,
        Some(404) => ChannelJoinError::NotFound,
        _ => ChannelJoinError::RequestFailed,
    }
}
