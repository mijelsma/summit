use matrix_sdk::{
    Client, HttpError, RoomState,
    ruma::{RoomId, api::client::membership::leave_room},
};
use matrix_workspace_core::{InvitationError, InvitationResponse, MatrixDataSource, Room};

use crate::room_directory::project_joined_room;

pub(crate) async fn respond_to_invitation(
    client: Client,
    room_id: String,
    response: InvitationResponse,
) -> Result<Option<Room>, InvitationError> {
    let room_id = RoomId::parse(room_id).map_err(|_| InvitationError::Unavailable)?;
    let room = client
        .get_room(&room_id)
        .filter(|room| room.state() == RoomState::Invited && !room.is_space())
        .ok_or(InvitationError::Unavailable)?;

    match response {
        InvitationResponse::Accept => {
            let joined =
                client
                    .join_room_by_id(room.room_id())
                    .await
                    .map_err(|error| match error {
                        matrix_sdk::Error::Http(error) => map_http_error(&error),
                        _ => InvitationError::RequestFailed,
                    })?;
            Ok(Some(
                project_joined_room(&joined, None, MatrixDataSource::Homeserver).await,
            ))
        }
        InvitationResponse::Decline => {
            // The SDK's Room::leave also leaves predecessor rooms. Declining
            // an invitation changes membership only in the invited room.
            client
                .send(leave_room::v3::Request::new(room_id))
                .await
                .map_err(|error| map_http_error(&error))?;
            Ok(None)
        }
    }
}

fn map_http_error(error: &HttpError) -> InvitationError {
    match error
        .as_client_api_error()
        .map(|error| error.status_code.as_u16())
    {
        Some(403) => InvitationError::PermissionDenied,
        Some(404) => InvitationError::Unavailable,
        _ => InvitationError::RequestFailed,
    }
}
