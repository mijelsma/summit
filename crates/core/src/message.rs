use crate::{
    AttachmentInfo, FormattedMessageBody, MemberAvatar, MessageEdit, MessageTimestamp,
    display_label::{MEMBER_LABEL_LIMIT, bounded_label, user_local_name},
    message_excerpt::message_excerpt,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Message {
    pub id: String,
    pub sender: String,
    pub timestamp: MessageTimestamp,
    display_name: Option<String>,
    author_avatar: Option<MemberAvatar>,
    body: String,
    formatted: Option<FormattedMessageBody>,
    reply_to: Option<String>,
    thread_root: Option<String>,
    attachment: Option<AttachmentInfo>,
    edits: Vec<MessageEdit>,
    redacted: bool,
}

impl Message {
    pub fn new(
        id: impl Into<String>,
        sender: impl Into<String>,
        timestamp: impl Into<MessageTimestamp>,
        body: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            sender: sender.into(),
            timestamp: timestamp.into(),
            display_name: None,
            author_avatar: None,
            body: body.into(),
            formatted: None,
            reply_to: None,
            thread_root: None,
            attachment: None,
            edits: Vec::new(),
            redacted: false,
        }
    }

    pub fn with_attachment(mut self, attachment: AttachmentInfo) -> Self {
        self.body = attachment.name().to_owned();
        self.attachment = Some(attachment);
        self
    }

    pub fn attachment(&self) -> Option<&AttachmentInfo> {
        self.attachment.as_ref()
    }
    pub fn with_formatted_body(mut self, body: Option<FormattedMessageBody>) -> Self {
        self.formatted = body;
        self
    }

    pub fn body(&self) -> &str {
        self.edits
            .last()
            .map_or(self.body.as_str(), |edit| edit.body.as_str())
    }

    pub fn excerpt(&self) -> Option<String> {
        if self.is_redacted() {
            return None;
        }
        self.formatted_body()
            .and_then(FormattedMessageBody::excerpt)
            .map(str::to_owned)
            .or_else(|| message_excerpt(self.body()))
    }

    pub fn set_display_name(&mut self, display_name: Option<&str>) {
        self.display_name = display_name.and_then(|name| bounded_label(name, MEMBER_LABEL_LIMIT));
    }

    pub fn author_label(&self) -> &str {
        self.display_name
            .as_deref()
            .unwrap_or_else(|| user_local_name(&self.sender))
    }

    pub fn set_author_avatar(&mut self, avatar: Option<MemberAvatar>) {
        self.author_avatar = avatar;
    }

    pub fn author_avatar(&self) -> Option<&MemberAvatar> {
        self.author_avatar.as_ref()
    }

    pub fn formatted_body(&self) -> Option<&FormattedMessageBody> {
        self.edits
            .last()
            .map_or(self.formatted.as_ref(), |edit| edit.formatted.as_ref())
    }

    pub fn web_links(&self) -> Vec<&str> {
        if self.is_redacted() || self.attachment().is_some() {
            return Vec::new();
        }
        if let Some(formatted) = self.formatted_body() {
            return formatted.links().iter().map(String::as_str).collect();
        }
        let body = self.body();
        let mut seen = std::collections::HashSet::new();
        crate::plain_web_links(body)
            .map(|range| &body[range])
            .filter(|link| seen.insert(*link))
            .collect()
    }

    pub fn replying_to(mut self, event_id: Option<String>) -> Self {
        self.reply_to = event_id;
        self
    }

    pub fn reply_to(&self) -> Option<&str> {
        self.reply_to.as_deref()
    }

    pub fn in_thread(mut self, root: Option<String>) -> Self {
        self.thread_root = root;
        self
    }

    pub fn thread_root(&self) -> Option<&str> {
        self.thread_root.as_deref()
    }

    pub fn is_edited(&self) -> bool {
        !self.edits.is_empty()
    }

    pub fn is_redacted(&self) -> bool {
        self.redacted
    }

    pub(crate) fn apply_edit(&mut self, edit: MessageEdit) -> bool {
        if self.redacted
            || self.attachment.is_some()
            || self.id != edit.target_id
            || self.sender != edit.sender
            || self
                .edits
                .iter()
                .any(|current| current.event_id == edit.event_id)
        {
            return false;
        }
        let index = self
            .edits
            .partition_point(|current| edit.is_newer_than(current));
        let changed = index == self.edits.len();
        self.edits.insert(index, edit);
        changed
    }

    pub(crate) fn redact(&mut self) -> bool {
        if self.redacted {
            return false;
        }
        self.body.clear();
        self.formatted = None;
        self.reply_to = None;
        self.thread_root = None;
        self.attachment = None;
        self.edits.clear();
        self.redacted = true;
        true
    }

    pub(crate) fn redact_edit(&mut self, target: &str) -> bool {
        let Some(index) = self.edits.iter().position(|edit| edit.event_id == target) else {
            return false;
        };
        self.edits.remove(index);
        index == self.edits.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_names_preserve_matrix_identity_and_have_a_readable_fallback() {
        let mut message = Message::new("$one", "@someone:example.org", "09:12", "Synthetic");
        assert_eq!(message.author_label(), "someone");
        message.set_display_name(Some("  Alex\u{202e}\n Chen "));
        assert_eq!(message.author_label(), "Alex Chen");
        assert_eq!(message.sender, "@someone:example.org");
        message.set_display_name(Some("\u{202e}\n"));
        assert_eq!(message.author_label(), "someone");
    }

    #[test]
    fn reply_excerpt_uses_sanitized_visible_content_and_never_uses_redacted_text() {
        let mut message = Message::new("$draft", "@someone:example.org", "09:12", "**Fallback**")
            .with_formatted_body(FormattedMessageBody::from_html(
                "<mx-reply>Old private quote</mx-reply><p><strong>Hello!</strong> <a href=\"https://example.test/guide\">Read the guide</a></p>",
            ));
        assert_eq!(message.excerpt().as_deref(), Some("Hello! Read the guide"));
        assert!(message.redact());
        assert!(message.excerpt().is_none());
    }
}
