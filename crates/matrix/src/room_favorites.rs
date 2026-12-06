use matrix_sdk::{
    Client,
    ruma::events::tag::{TagInfo, TagName, Tags},
};
use matrix_workspace_core::{RoomFavorite, RoomFavoriteError};

use crate::room_directory::joined_room;

pub(crate) fn project_favorite(tags: &Tags) -> Option<RoomFavorite> {
    tags.get(&TagName::Favorite)
        .map(|info| RoomFavorite::new(info.order))
}

pub(crate) async fn set_room_favorite(
    client: Client,
    room_id: &str,
    favorite: bool,
) -> Result<(), RoomFavoriteError> {
    let room = joined_room(&client, room_id)
        .filter(|room| room.direct_targets().is_empty())
        .ok_or(RoomFavoriteError::RoomUnavailable)?;
    // The SDK's set_is_favourite also edits m.lowpriority. Only the favorite
    // tag is in scope. Retrying an existing favorite should preserve its order.
    if favorite {
        if room.is_favourite() {
            return Ok(());
        }
        room.set_tag(TagName::Favorite, TagInfo::new())
            .await
            .map(|_| ())
    } else {
        room.remove_tag(TagName::Favorite).await.map(|_| ())
    }
    .map_err(|_| RoomFavoriteError::RequestFailed)
}
