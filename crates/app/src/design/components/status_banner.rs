use gpui_kit::{
    AnyElement, FontWeight, IntoElement, Role, TestSupportExt as _, div, prelude::*, px, rgb,
};

use crate::{
    WorkspaceStatus,
    design::tokens::{color::Palette, space, typography},
};

pub fn status_banner(
    kind: WorkspaceStatus,
    palette: Palette,
    action: Option<AnyElement>,
) -> impl IntoElement {
    let (background, foreground, symbol, label) = match kind {
        WorkspaceStatus::Preview => (
            palette.accent_soft,
            palette.accent,
            "◇",
            "Preview mode · realistic synthetic conversation data",
        ),
        WorkspaceStatus::Offline => (
            palette.warning_soft,
            palette.warning,
            "↻",
            "You're offline · drafts remain available while we reconnect",
        ),
        WorkspaceStatus::StorageUnavailable => (
            palette.warning_soft,
            palette.warning,
            "↻",
            "Local Matrix storage is unavailable · retrying sync",
        ),
        WorkspaceStatus::SessionExpired => (
            palette.danger_soft,
            palette.danger,
            "!",
            "Matrix session expired · sign out to sign in again",
        ),
        WorkspaceStatus::Error => (
            palette.danger_soft,
            palette.danger,
            "!",
            "Messages could not refresh · Retry",
        ),
        WorkspaceStatus::EncryptedHistory => (
            palette.warning_soft,
            palette.warning,
            "!",
            "Some encrypted messages could not be decrypted",
        ),
        WorkspaceStatus::ReactionDenied => (
            palette.danger_soft,
            palette.danger,
            "!",
            "The homeserver declined this reaction change",
        ),
        WorkspaceStatus::ReactionFailed => (
            palette.danger_soft,
            palette.danger,
            "!",
            "Couldn’t update the reaction",
        ),
        WorkspaceStatus::IncomingCall => (
            palette.accent_soft,
            palette.accent,
            "♪",
            "Incoming Matrix call",
        ),
        WorkspaceStatus::CopyingMessageLink => (
            palette.accent_soft,
            palette.accent,
            "↻",
            "Copying message link…",
        ),
        #[cfg(target_arch = "wasm32")]
        WorkspaceStatus::MessageLinkReady => (
            palette.accent_soft,
            palette.accent,
            "↗",
            "Message link ready",
        ),
        WorkspaceStatus::MessageLinkCopied => (
            palette.accent_soft,
            palette.accent,
            "✓",
            "Message link copied",
        ),
        WorkspaceStatus::MessageLinkFailed => (
            palette.danger_soft,
            palette.danger,
            "!",
            "Couldn’t copy the message link",
        ),
        WorkspaceStatus::SavingMessagePin => (
            palette.accent_soft,
            palette.accent,
            "↻",
            "Saving pin change…",
        ),
        WorkspaceStatus::MessagePinDenied => (
            palette.danger_soft,
            palette.danger,
            "!",
            "You don’t have permission to change pins in this conversation",
        ),
        WorkspaceStatus::MessagePinFailed => (
            palette.danger_soft,
            palette.danger,
            "!",
            "Couldn’t update the pinned messages",
        ),
        WorkspaceStatus::BookmarkSaveFailed => (
            palette.danger_soft,
            palette.danger,
            "!",
            "Couldn’t update the bookmarks",
        ),
        WorkspaceStatus::UpdateAvailable => (
            palette.accent_soft,
            palette.accent,
            "↑",
            "A Summit update is available",
        ),
    };

    div()
        .id(("status-banner", kind as usize))
        .test_support()
        .when(
            match kind {
                WorkspaceStatus::IncomingCall
                | WorkspaceStatus::CopyingMessageLink
                | WorkspaceStatus::MessageLinkCopied
                | WorkspaceStatus::MessageLinkFailed
                | WorkspaceStatus::SavingMessagePin
                | WorkspaceStatus::MessagePinDenied
                | WorkspaceStatus::MessagePinFailed
                | WorkspaceStatus::BookmarkSaveFailed => true,
                #[cfg(target_arch = "wasm32")]
                WorkspaceStatus::MessageLinkReady => true,
                _ => false,
            },
            |banner| banner.role(Role::Status).aria_label(label),
        )
        .min_h(px(32.))
        .when(action.is_some(), |banner| {
            banner.py(px(space::XS)).flex_wrap()
        })
        .px(px(space::LG))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(space::SM))
        .bg(rgb(background))
        .text_color(rgb(foreground))
        .text_size(px(typography::META))
        .font_weight(FontWeight::MEDIUM)
        .child(symbol)
        .child(label)
        .children(action)
}
