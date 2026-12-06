//! Synthetic content used only by the runnable design preview and tests.
//!
//! Production composition must provide real application snapshots instead of
//! treating this module as a fallback when an integration is unavailable.

use matrix_workspace_core::{
    AttachmentInfo, FormattedMessageBody, MatrixSpace, Message, MessageTimestamp, Room, RoomKind,
    WorkspaceSnapshot,
};

use crate::{DirectMessageItem, MessageExtras, WorkspacePresentation};

pub(crate) fn demo_spaces() -> Vec<MatrixSpace> {
    [
        (
            "!company:example.org",
            "Company",
            vec!["!general:example.org"],
        ),
        (
            "!delivery:example.org",
            "Product & Engineering",
            vec![
                "!product:example.org",
                "!design-team:example.org",
                "!engineering:example.org",
            ],
        ),
        (
            "!design-team:example.org",
            "Design",
            vec!["!design:example.org"],
        ),
    ]
    .into_iter()
    .map(|(id, name, children)| MatrixSpace {
        id: id.into(),
        name: name.into(),
        child_ids: children.into_iter().map(str::to_owned).collect(),
    })
    .collect()
}

pub(crate) fn demo_workspace_preview() -> WorkspacePresentation {
    let mut presentation = demo_presentation();
    if let Some(mut room) = presentation.workspace.selected_room().cloned() {
        room.messages.extend([
            Message::new("$preview-brief", "Maya Chen", "09:57", "Project brief.pdf")
                .with_attachment(AttachmentInfo::new("Project brief.pdf", Some(45120))),
            Message::new(
                "$preview-notes",
                "Jordan Lee",
                "09:58",
                "The research notes are at https://example.test/research-notes",
            ),
        ]);
        presentation.workspace.upsert_room(
            room.with_pinned_event_ids(vec!["$welcome".into(), "$review-followup".into()]),
        );
    }
    presentation
}

pub fn demo_presentation() -> WorkspacePresentation {
    let morning = |minute: u64| {
        let short = format!("09:{minute:02}");
        MessageTimestamp::new(format!("2026-12-03 {short} UTC"), short).with_calendar_time(
            1_796_288_400_000 + minute * 60_000,
            "Thursday, 3 December 2026".into(),
        )
    };
    let messages = vec![
        Message::new(
            "$welcome",
            "Maya Chen",
            morning(12),
            "Good morning! The research notes from yesterday are in the project folder. I pulled the three strongest themes into a short summary for today's review.",
        ),
        Message::new(
            "$standup",
            "Alex Morgan",
            morning(18),
            "Nice. I'll walk through the responsive workspace shell first, then we can decide whether the narrow layout should use drill-in navigation or a drawer.",
        ),
        Message::new(
            "$design-system",
            "Sam Rivera",
            morning(24),
            "I moved the shared color, type, spacing, border, and state decisions into tokens so the next screen inherits the same visual language.",
        ),
        Message::new(
            "$copy",
            "Priya Shah",
            morning(31),
            "The empty and reconnecting copy is ready too. It stays direct about what happened and gives one safe next action instead of dropping people into a blank pane.",
        ),
        Message::new(
            "$feedback",
            "Maya Chen",
            morning(37),
            "One question for review: does the aubergine navigation feel distinctive enough, or should the baseline be more neutral before workspace customization arrives?",
        ),
        Message::new(
            "$breakpoint",
            "Jordan Lee",
            morning(43),
            "At 760 px the conversation becomes the only primary surface. The channel header keeps orientation and exposes navigation without squeezing the timeline.",
        ),
        Message::new(
            "$composer",
            "Alex Morgan",
            morning(49),
            "The composer now uses GPUI Kit's real multiline text control. Sending is intentionally not wired in this design slice, but focus, selection, Unicode, emoji, and IME all have the correct component owner. ✨",
        ),
        Message::new(
            "$review",
            "Sam Rivera",
            morning(55),
            "Ready for a visual pass. Browser fallback should keep 日本語, 简体中文, 繁體中文, and 한국어 readable alongside the Latin interface.",
        ),
        Message::new(
            "$review-followup",
            "Sam Rivera",
            morning(56),
            "I’ll bring the wider screenshot and the phone layout to the review.",
        ),
    ];
    let rust_example = concat!(
        "let status = release_checklist.with_workspace(\"Acme Studio\").with_notes(\"The end of this deliberately long line remains available by horizontal scrolling\");\n",
        "assert!(status.ready());"
    );
    let rich_example = format!(
        "<p><strong>Release checklist</strong> · <a href=\"https://example.test/guide\">read the guide</a></p>\
         <blockquote><p>Keep code on its original lines even in a narrow window.</p></blockquote>\
         <pre><code class=\"language-rust\">{rust_example}</code></pre>\
         <p>Unknown fence labels still show plain code:</p>\
         <pre><code class=\"language-example\">release --dry-run</code></pre>"
    );
    let rooms = vec![
        Room::new(
            "!general:example.org",
            "general",
            "Company-wide updates and the conversations everyone should see",
            0,
            messages,
        ),
        Room::new(
            "!product:example.org",
            "product",
            "Product decisions and customer context",
            4,
            vec![Message::new(
                "$product-empty",
                "Priya Shah",
                "Yesterday",
                "The 0.1.0 feedback checklist is pinned in the channel topic.",
            )],
        ),
        Room::new(
            "!design:example.org",
            "design-system",
            "Shared interface patterns and product design decisions",
            2,
            Vec::new(),
        ),
        Room::new(
            "!engineering:example.org",
            "engineering",
            "Implementation notes, reviews, and release confidence",
            0,
            vec![
                Message::new(
                    "$release-checklist",
                    "Alex Morgan",
                    morning(43),
                    format!("Release checklist\n{rust_example}\nrelease --dry-run"),
                )
                .with_formatted_body(FormattedMessageBody::from_html(&rich_example)),
                Message::new(
                    "$checklist-followup",
                    "Alex Morgan",
                    morning(44),
                    "Keep the dry run in this channel so the release notes stay easy to find.",
                ),
                Message::new(
                    "$checklist-reply",
                    "Maya Chen",
                    morning(47),
                    "I’ve reviewed the checklist. The synthetic dry run is ready.",
                )
                .replying_to(Some("$release-checklist".into())),
                Message::new(
                    "$older-reply",
                    "Alex Morgan",
                    morning(51),
                    "This answer refers to an older message outside the preview.",
                )
                .replying_to(Some("$older-unloaded".into())),
            ],
        ),
        Room::new(
            "!random:example.org",
            "coffee-break",
            "A lighter corner of the workspace",
            0,
            Vec::new(),
        ),
        Room::new(
            "!jordan:example.org",
            "Jordan Lee",
            "",
            0,
            vec![Message::new(
                "$design-note",
                "Jordan Lee",
                morning(57),
                "I’ll send you the notes after the review.",
            )],
        )
        .with_kind(RoomKind::Direct),
        Room::new(
            "!review:example.org",
            "Design review",
            "",
            1,
            vec![Message::new(
                "$group-review",
                "Priya Shah",
                morning(58),
                "The next review is ready. Put any last-minute notes here.",
            )],
        )
        .with_kind(RoomKind::Group),
    ];

    let workspace =
        WorkspaceSnapshot::new("Acme Studio", rooms, Some("!general:example.org".into()))
            .expect("the bundled synthetic workspace must be valid");

    WorkspacePresentation::new(workspace)
        .with_workspace_subtitle("Synthetic design preview")
        .with_direct_messages(vec![
            DirectMessageItem::new("M", "Maya Chen", true),
            DirectMessageItem::new("A", "Alex Morgan", false),
        ])
        .with_message_extras(
            "$design-system",
            MessageExtras::new(vec!["✓  4".into(), "💜  2".into()], None),
        )
        .with_message_extras(
            "$feedback",
            MessageExtras::new(Vec::new(), Some("3 replies  ·  Last reply 2m ago".into())),
        )
        .with_room_member_count("!general:example.org", 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_data_is_realistic_and_has_a_selected_conversation() {
        let presentation = demo_presentation();
        let workspace = presentation.workspace();

        assert_eq!(workspace.rooms().len(), 7);
        assert!(
            workspace
                .selected_room()
                .is_some_and(|room| room.messages.len() >= 8)
        );
    }
}
