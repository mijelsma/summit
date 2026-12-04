use crate::{AttachmentKind, display_label::bounded_label};

/// Safe timeline metadata. Media retrieval uses the room and event ID.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AttachmentInfo {
    name: String,
    size: Option<u64>,
    kind: AttachmentKind,
}

impl AttachmentInfo {
    pub fn new(name: &str, size: Option<u64>) -> Self {
        let name = name.replace(['/', '\\'], "_");
        Self {
            name: bounded_label(&name, 180).unwrap_or_else(|| "Attachment".into()),
            size,
            kind: AttachmentKind::File,
        }
    }

    pub fn with_kind(mut self, kind: AttachmentKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn kind(&self) -> AttachmentKind {
        self.kind
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn size(&self) -> Option<u64> {
        self.size
    }
}
