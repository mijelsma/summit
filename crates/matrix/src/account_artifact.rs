use crate::draft_cipher::{SEALED_DRAFT_LIMIT, draft_room_key};
use crate::workspace_thumbnail_record::THUMBNAIL_RECORD_LIMIT;

/// Application-owned records scoped to the session's unique local store ID.
/// The record names do not overlap. Both share the app-owned directory/prefix
/// retired by account deletion, including in versions that predate thumbnails.
#[derive(Clone, Copy)]
pub(crate) enum AccountArtifact<'a> {
    Draft(&'a str),
    WorkspaceThumbnail,
}

impl AccountArtifact<'_> {
    pub(crate) fn file_name(self) -> String {
        match self {
            Self::Draft(room) => draft_room_key(room),
            Self::WorkspaceThumbnail => Self::THUMBNAIL_KEY.into(),
        }
    }

    pub(crate) fn byte_limit(self) -> usize {
        match self {
            Self::Draft(_) => SEALED_DRAFT_LIMIT,
            Self::WorkspaceThumbnail => THUMBNAIL_RECORD_LIMIT,
        }
    }

    pub(crate) const THUMBNAIL_KEY: &'static str = "workspace-thumbnail.v1";
}
