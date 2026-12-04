use crate::draft_cipher::{SEALED_DRAFT_LIMIT, draft_room_key};
use crate::workspace_thumbnail_record::THUMBNAIL_RECORD_LIMIT;

/// Application-owned records scoped to the session's unique local store ID.
/// The namespaces are stable across app upgrades and independent of the SDK.
#[derive(Clone, Copy)]
pub(crate) enum AccountArtifact<'a> {
    Draft(&'a str),
    WorkspaceThumbnail,
}

impl AccountArtifact<'_> {
    pub(crate) fn file_name(self) -> String {
        match self {
            Self::Draft(room) => draft_room_key(room),
            Self::WorkspaceThumbnail => "picture".into(),
        }
    }

    pub(crate) fn byte_limit(self) -> usize {
        match self {
            Self::Draft(_) => SEALED_DRAFT_LIMIT,
            Self::WorkspaceThumbnail => THUMBNAIL_RECORD_LIMIT,
        }
    }

    #[cfg(not(target_family = "wasm"))]
    pub(crate) const THUMBNAIL_DIRECTORY: &'static str = "workspace-thumbnails";

    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn directory(self) -> &'static str {
        match self {
            Self::Draft(_) => "drafts",
            Self::WorkspaceThumbnail => Self::THUMBNAIL_DIRECTORY,
        }
    }

    #[cfg(any(target_family = "wasm", test))]
    pub(crate) fn browser_namespace(self) -> &'static str {
        match self {
            Self::Draft(_) => "draft.v1",
            Self::WorkspaceThumbnail => "workspace-thumbnail.v1",
        }
    }
}
