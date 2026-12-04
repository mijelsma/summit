use std::collections::HashMap;

use matrix_workspace_core::WorkspaceSnapshot;

use super::{DirectMessageItem, MessageExtras, WorkspaceStatus};

pub struct WorkspacePresentation {
    pub(crate) workspace: WorkspaceSnapshot,
    pub(crate) workspace_subtitle: Option<String>,
    pub(crate) direct_messages: Vec<DirectMessageItem>,
    pub(crate) message_extras: HashMap<String, MessageExtras>,
    pub(crate) room_member_counts: HashMap<String, u32>,
    pub(crate) status: Option<WorkspaceStatus>,
}

impl WorkspacePresentation {
    pub fn new(workspace: WorkspaceSnapshot) -> Self {
        Self {
            workspace,
            workspace_subtitle: None,
            direct_messages: Vec::new(),
            message_extras: HashMap::new(),
            room_member_counts: HashMap::new(),
            status: None,
        }
    }

    pub fn with_workspace_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.workspace_subtitle = Some(subtitle.into());
        self
    }

    pub fn with_direct_messages(mut self, direct_messages: Vec<DirectMessageItem>) -> Self {
        self.direct_messages = direct_messages;
        self
    }

    pub fn with_room_member_count(mut self, room_id: impl Into<String>, count: u32) -> Self {
        self.room_member_counts.insert(room_id.into(), count);
        self
    }

    pub fn with_status(mut self, status: WorkspaceStatus) -> Self {
        self.status = Some(status);
        self
    }

    pub fn with_message_extras(
        mut self,
        message_id: impl Into<String>,
        extras: MessageExtras,
    ) -> Self {
        self.message_extras.insert(message_id.into(), extras);
        self
    }

    pub fn workspace(&self) -> &WorkspaceSnapshot {
        &self.workspace
    }

    pub fn direct_messages(&self) -> &[DirectMessageItem] {
        &self.direct_messages
    }

    pub fn workspace_subtitle(&self) -> Option<&str> {
        self.workspace_subtitle.as_deref()
    }

    pub fn message_extras(&self, message_id: &str) -> Option<&MessageExtras> {
        self.message_extras.get(message_id)
    }

    pub fn room_member_count(&self, room_id: &str) -> Option<u32> {
        self.room_member_counts.get(room_id).copied()
    }

    pub fn status(&self) -> Option<WorkspaceStatus> {
        self.status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_presentation_has_no_synthetic_preview_metadata() {
        let workspace = WorkspaceSnapshot::new("Example", Vec::new(), None)
            .expect("an empty workspace fixture should be valid");
        let presentation = WorkspacePresentation::new(workspace);

        assert!(presentation.workspace_subtitle().is_none());
        assert!(presentation.direct_messages().is_empty());
        assert!(presentation.message_extras("missing").is_none());
        assert!(presentation.room_member_count("missing").is_none());
        assert!(presentation.status().is_none());
    }
}
