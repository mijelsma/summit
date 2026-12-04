use matrix_sdk::{
    Client, Error,
    media::{MediaFormat, MediaRequestParameters},
    ruma::{
        EventId,
        events::{AnySyncMessageLikeEvent, AnySyncTimelineEvent},
    },
};
use matrix_workspace_core::{ATTACHMENT_BUFFER_LIMIT, DownloadAttachmentError};

use crate::{attachment_metadata::read_attachment, room_directory::joined_room};

pub(crate) async fn download_attachment(
    client: Client,
    room_id: &str,
    event_id: &str,
) -> Result<Vec<u8>, DownloadAttachmentError> {
    let room = joined_room(&client, room_id).ok_or(DownloadAttachmentError::Unavailable)?;
    let event_id = EventId::parse(event_id).map_err(|_| DownloadAttachmentError::Unavailable)?;
    // Recheck the live event so a redaction can revoke access between rendering
    // the timeline card and requesting the media.
    let event = room.event(&event_id, None).await.map_err(download_error)?;
    if event.kind.is_utd() {
        return Err(DownloadAttachmentError::MissingKeys);
    }
    let AnySyncTimelineEvent::MessageLike(AnySyncMessageLikeEvent::RoomMessage(event)) = event
        .raw()
        .deserialize()
        .map_err(|_| DownloadAttachmentError::Unavailable)?
    else {
        return Err(DownloadAttachmentError::Unavailable);
    };
    let event = event
        .as_original()
        .ok_or(DownloadAttachmentError::Unavailable)?;
    let (file, source) =
        read_attachment(&event.content.msgtype).ok_or(DownloadAttachmentError::Unavailable)?;
    if file
        .size()
        .is_some_and(|size| size > ATTACHMENT_BUFFER_LIMIT as u64)
    {
        return Err(DownloadAttachmentError::TooLarge);
    }
    // The SDK handles authenticated MXC downloads, encrypted-file hash
    // validation and decryption. Keep plaintext out of its media cache.
    let request = MediaRequestParameters {
        source: source.clone(),
        format: MediaFormat::File,
    };
    let bytes = client
        .media()
        .get_media_content(&request, false)
        .await
        .map_err(download_error)?;
    if bytes.len() > ATTACHMENT_BUFFER_LIMIT {
        return Err(DownloadAttachmentError::TooLarge);
    }
    Ok(bytes)
}

fn download_error(error: Error) -> DownloadAttachmentError {
    match error
        .as_client_api_error()
        .map(|response| response.status_code.as_u16())
    {
        Some(401 | 403 | 404) => DownloadAttachmentError::Unavailable,
        Some(413) => DownloadAttachmentError::TooLarge,
        _ => DownloadAttachmentError::RequestFailed,
    }
}
