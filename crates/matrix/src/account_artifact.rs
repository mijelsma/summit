use sha2::{Digest as _, Sha256};

use crate::draft_cipher::SEALED_DRAFT_LIMIT;
use crate::workspace_thumbnail_record::THUMBNAIL_RECORD_LIMIT;

/// Application-owned records scoped to the session's unique local store ID.
/// These records share the app-owned location removed with retained account data.
#[derive(Clone, Copy)]
pub(crate) enum AccountArtifact<'a> {
    Draft(&'a str),
    WorkspaceThumbnail,
    Bookmark { room: &'a str, event: &'a str },
}

impl AccountArtifact<'_> {
    pub(crate) fn file_name(self) -> String {
        match self {
            Self::Draft(room) => artifact_key_part(room),
            Self::WorkspaceThumbnail => Self::THUMBNAIL_KEY.into(),
            Self::Bookmark { room, event } => format!(
                "{}{}",
                Self::bookmark_prefix(room),
                artifact_key_part(event)
            ),
        }
    }

    pub(crate) fn byte_limit(self) -> usize {
        match self {
            Self::Draft(_) => SEALED_DRAFT_LIMIT,
            Self::WorkspaceThumbnail => THUMBNAIL_RECORD_LIMIT,
            Self::Bookmark { .. } => Self::BOOKMARK_RECORD_LIMIT,
        }
    }

    pub(crate) fn bookmark_prefix(room: &str) -> String {
        format!("{}{}.", Self::BOOKMARK_PREFIX, artifact_key_part(room))
    }

    pub(crate) fn matches_bookmark_filename(name: &str) -> bool {
        name.strip_prefix(Self::BOOKMARK_PREFIX)
            .and_then(|suffix| suffix.split_once('.'))
            .is_some_and(|(room, event)| {
                crate::session_store_identity::is_sha256_id(room)
                    && crate::session_store_identity::is_sha256_id(event)
            })
    }

    pub(crate) const BOOKMARK_RECORD_LIMIT: usize = 4096;
    const BOOKMARK_PREFIX: &'static str = "bookmark.v1.";
    pub(crate) const THUMBNAIL_KEY: &'static str = "workspace-thumbnail.v1";
}

fn artifact_key_part(id: &str) -> String {
    hex::encode(Sha256::digest(id.as_bytes()))
}
