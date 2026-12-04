use gpui_kit::{
    AnyElement, FontWeight, IntoElement, Role, TestSupportExt as _,
    assets::IconName,
    component::{Icon, Sizable as _},
    div,
    prelude::*,
    px, rgb,
};

use crate::design::tokens::{color::Palette, radius, space, typography};

pub(crate) enum WorkspaceEmptyState {
    SignIn {
        action: AnyElement,
    },
    Workspace,
    CachedRoomsEmpty,
    Unselected,
    Channel,
    LoadingChannels,
    ChannelsUnavailable {
        detail: &'static str,
        retry: AnyElement,
    },
    HistoryLoading,
    HistoryFailed {
        detail: &'static str,
        retry: AnyElement,
    },
    RecentHistoryEmpty,
    CachedHistoryEmpty,
    EncryptedHistory {
        action: Option<AnyElement>,
    },
}

pub(crate) fn workspace_empty_state(
    state: WorkspaceEmptyState,
    palette: Palette,
) -> impl IntoElement {
    let (id, icon, title, detail, action) = match state {
        WorkspaceEmptyState::SignIn { action } => (
            "workspace-signed-out",
            IconName::LogIn,
            "Welcome to Summit",
            Some("Sign in with your Matrix account."),
            Some(action),
        ),
        WorkspaceEmptyState::Workspace => (
            "workspace-without-channels",
            IconName::House,
            "No channels to show",
            None,
            None,
        ),
        WorkspaceEmptyState::CachedRoomsEmpty => (
            "workspace-cached-rooms-empty",
            IconName::House,
            "No conversations saved on this device",
            None,
            None,
        ),
        WorkspaceEmptyState::Unselected => (
            "workspace-without-selection",
            IconName::Menu,
            "Choose a conversation",
            None,
            None,
        ),
        WorkspaceEmptyState::Channel => (
            "channel-without-messages",
            IconName::MessageSquare,
            "No messages yet",
            None,
            None,
        ),
        WorkspaceEmptyState::LoadingChannels => (
            "workspace-loading-channels",
            IconName::House,
            "Loading channels",
            None,
            None,
        ),
        WorkspaceEmptyState::ChannelsUnavailable { detail, retry } => (
            "workspace-channels-unavailable",
            IconName::House,
            "Could not load channels",
            Some(detail),
            Some(retry),
        ),
        WorkspaceEmptyState::HistoryLoading => (
            "channel-history-loading",
            IconName::MessageSquare,
            "Loading recent messages",
            None,
            None,
        ),
        WorkspaceEmptyState::HistoryFailed { detail, retry } => (
            "channel-history-failed",
            IconName::MessageSquare,
            "Could not load messages",
            Some(detail),
            Some(retry),
        ),
        WorkspaceEmptyState::RecentHistoryEmpty => (
            "channel-recent-history-empty",
            IconName::MessageSquare,
            "No recent text messages",
            None,
            None,
        ),
        WorkspaceEmptyState::CachedHistoryEmpty => (
            "channel-cached-history-empty",
            IconName::MessageSquare,
            "No messages saved on this device",
            None,
            None,
        ),
        WorkspaceEmptyState::EncryptedHistory { action } => (
            "channel-history-encrypted",
            IconName::MessageSquare,
            "Encrypted messages are unavailable",
            None,
            action,
        ),
    };

    div()
        .id(id)
        .test_support()
        .role(Role::Status)
        .aria_label(title)
        .min_h(px(0.))
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .p(px(space::LG))
        .bg(rgb(palette.surface_subtle))
        .child(
            div()
                .max_w(px(380.))
                .p(px(space::XL))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(space::SM))
                .rounded(px(radius::LG))
                .border_1()
                .border_color(rgb(palette.border))
                .bg(rgb(palette.surface))
                .text_align(gpui_kit::TextAlign::Center)
                .child(Icon::new(icon).large().text_color(rgb(palette.accent)))
                .child(
                    div()
                        .text_size(px(typography::TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .children(detail.map(|detail| {
                    div()
                        .text_size(px(typography::BODY))
                        .text_color(rgb(palette.text_muted))
                        .child(detail)
                }))
                .children(action),
        )
}
