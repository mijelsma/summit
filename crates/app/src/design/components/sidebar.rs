use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, Pixels, ScrollHandle, TestSupportExt as _, Window,
    div, prelude::*, px, rgb,
};
use matrix_workspace_core::{Room, RoomKind};

use super::{
    SidebarChannelRow, SidebarDestination, SidebarNavigation, SidebarSpaces,
    avatar::sidebar_avatar, sidebar_room_row::SidebarRoomRow, sidebar_space_row::SidebarSpaceRow,
};
use crate::{
    DirectMessageItem,
    conversation_avatars::ConversationAvatars,
    design::tokens::{color::Palette, dimension, radius, space, typography},
};

pub type SelectRoom = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub(crate) struct SidebarLayout {
    pub(crate) avatars: Option<Rc<ConversationAvatars>>,
    pub(crate) back: Option<AnyElement>,
    pub(crate) workspace_control: Option<AnyElement>,
    pub(crate) account_control: Option<AnyElement>,
    pub(crate) preferences: Option<AnyElement>,
    pub(crate) search: Option<AnyElement>,
    pub(crate) invitations: Vec<AnyElement>,
    pub(crate) start_direct_message: Option<AnyElement>,
    pub(crate) channel_actions: Option<AnyElement>,
    pub(crate) spaces: Option<SidebarSpaces>,
    pub(crate) destination: SidebarDestination,
    pub(crate) navigation: Option<SidebarNavigation>,
    pub(crate) palette: Palette,
    pub(crate) scroll: ScrollHandle,
}

pub(crate) fn conversation_sidebar(
    workspace_name: String,
    workspace_subtitle: Option<String>,
    rooms: Vec<Room>,
    selected_room_id: Option<String>,
    direct_messages: Vec<DirectMessageItem>,
    on_select: SelectRoom,
    layout: SidebarLayout,
) -> impl IntoElement {
    let SidebarLayout {
        avatars,
        back,
        workspace_control,
        account_control,
        preferences,
        search,
        invitations,
        start_direct_message,
        channel_actions,
        spaces,
        destination,
        navigation,
        palette,
        scroll,
    } = layout;
    let fills_window = back.is_some();
    let row_height = px(if fills_window {
        dimension::CONVERSATION_ROW_NARROW
    } else {
        dimension::CONVERSATION_ROW
    });
    let show_channels = destination == SidebarDestination::Home;
    let (channels, conversations): (Vec<_>, Vec<_>) = rooms
        .into_iter()
        .partition(|room| room.kind == RoomKind::Channel);
    let (direct_rooms, groups): (Vec<_>, Vec<_>) = conversations
        .into_iter()
        .partition(|room| room.kind == RoomKind::Direct);
    let (channels, on_toggle) = match spaces {
        Some(spaces) => (spaces.rows, Some(spaces.on_toggle)),
        None if show_channels => (
            channels
                .into_iter()
                .map(SidebarChannelRow::ungrouped_channel)
                .collect(),
            None,
        ),
        None => (Vec::new(), None),
    };
    let channel_header_count = usize::from(show_channels);
    let channel_row_count = channel_header_count + channels.len();
    let channel_count = channels
        .iter()
        .filter(|row| matches!(row, SidebarChannelRow::Channel { .. }))
        .count();
    let show_direct_section = !show_channels
        || !direct_rooms.is_empty()
        || !direct_messages.is_empty()
        || start_direct_message.is_some();
    let empty_direct_view = !show_channels
        && direct_rooms.is_empty()
        && direct_messages.is_empty()
        && groups.is_empty();
    let group_index = channel_count + direct_rooms.len();
    let group_scroll_index = channel_row_count
        + usize::from(show_direct_section)
        + direct_rooms.len()
        + direct_messages.len()
        + 1;
    let row = |index, scroll_index, room: Room, depth, focus_scope| SidebarRoomRow {
        index,
        scroll_index,
        depth,
        focus_scope,
        is_selected: selected_room_id.as_deref() == Some(room.id.as_str()),
        avatars: room.direct_peer_avatar().and(avatars.as_ref()).cloned(),
        room,
        on_select: on_select.clone(),
        palette,
        scroll: scroll.clone(),
        height: row_height,
    };

    div()
        .id("conversation-sidebar")
        .test_support()
        .when(fills_window, |sidebar| sidebar.w_full())
        .when(!fills_window, |sidebar| sidebar.w(px(dimension::SIDEBAR)))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .bg(rgb(palette.nav_sidebar))
        .text_color(rgb(palette.nav_text))
        .child(
            div()
                .h(px(dimension::HEADER))
                .px(px(space::LG))
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(rgb(palette.nav_hover))
                .child(workspace_control.unwrap_or_else(|| {
                    div()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(16.))
                                .child(workspace_name),
                        )
                        .children(workspace_subtitle.map(|subtitle| {
                            div()
                                .text_size(px(typography::SECTION))
                                .text_color(rgb(palette.nav_muted))
                                .child(subtitle)
                        }))
                        .into_any_element()
                }))
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap(px(space::SM))
                        .children(preferences)
                        .children(account_control)
                        .children(back),
                ),
        )
        .children(navigation.map(|navigation| {
            div()
                .mt(px(space::SM))
                .flex_shrink_0()
                .child(navigation.render(false, palette))
        }))
        .children(search.map(|search| {
            div()
                .mx(px(space::MD))
                .mt(px(space::MD))
                .flex_shrink_0()
                .child(search)
        }))
        .when(!invitations.is_empty(), |sidebar| {
            sidebar.child(
                div()
                    .id("room-invitations")
                    .test_support()
                    .flex()
                    .flex_col()
                    .flex_shrink_0()
                    .max_h(px(dimension::INVITATION_LIST_MAX))
                    .overflow_y_scroll()
                    .gap(px(space::XS))
                    .child(
                        div()
                            .px(px(space::LG))
                            .pt(px(space::LG))
                            .text_size(px(typography::SECTION))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.nav_muted))
                            .child("Invitations"),
                    )
                    .children(invitations),
            )
        })
        .child(
            div()
                .id("conversation-sidebar-list")
                .test_support()
                .min_h(px(0.))
                .flex_1()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .when(show_channels, |list| {
                    list.child(
                        conversation_section_heading(
                            "channels-section",
                            "Channels",
                            palette,
                            channel_actions,
                        )
                        .mt(px(space::MD)),
                    )
                })
                .children({
                    let mut room_index = 0;
                    channels
                        .into_iter()
                        .enumerate()
                        .filter_map(|(index, item)| {
                            let index = index + channel_header_count;
                            match item {
                                SidebarChannelRow::Channel {
                                    room,
                                    depth,
                                    focus_scope,
                                } => {
                                    let channel = row(room_index, index, room, depth, focus_scope);
                                    room_index += 1;
                                    Some(channel.into_any_element())
                                }
                                SidebarChannelRow::Space {
                                    id,
                                    name,
                                    depth,
                                    expanded,
                                } => on_toggle.as_ref().map(|on_toggle| {
                                    SidebarSpaceRow {
                                        id,
                                        name,
                                        depth,
                                        expanded,
                                        index,
                                        on_toggle: on_toggle.clone(),
                                        palette,
                                        scroll: scroll.clone(),
                                        height: row_height,
                                    }
                                    .into_any_element()
                                }),
                                SidebarChannelRow::EmptySpace { depth } => Some(
                                    div()
                                        .pl(px(space::LG + dimension::space_indent(depth)))
                                        .py(px(space::SM))
                                        .flex_shrink_0()
                                        .text_size(px(typography::META))
                                        .text_color(rgb(palette.nav_muted))
                                        .child("No joined channels")
                                        .into_any_element(),
                                ),
                                SidebarChannelRow::UngroupedHeading => Some(
                                    div()
                                        .id("ungrouped-channel-heading")
                                        .test_support()
                                        .px(px(space::LG))
                                        .pt(px(space::SM))
                                        .pb(px(space::XS))
                                        .flex_shrink_0()
                                        .text_size(px(typography::SECTION))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(palette.nav_muted))
                                        .child("Ungrouped")
                                        .into_any_element(),
                                ),
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .when(show_direct_section, |sidebar| {
                    sidebar
                        .child(
                            conversation_section_heading(
                                "direct-messages-section",
                                "Direct messages",
                                palette,
                                start_direct_message,
                            )
                            .mt(px(if show_channels {
                                space::XL
                            } else {
                                space::MD
                            })),
                        )
                        .children(direct_rooms.into_iter().enumerate().map(|(index, room)| {
                            // The section heading is also a child of the scroll container.
                            row(
                                channel_count + index,
                                channel_row_count + index + 1,
                                room,
                                0,
                                String::new(),
                            )
                        }))
                        .children(
                            direct_messages
                                .into_iter()
                                .map(|item| direct_message(item, row_height, palette)),
                        )
                })
                .when(!groups.is_empty(), |sidebar| {
                    sidebar
                        .child(
                            conversation_section_heading(
                                "group-conversations-section",
                                "Group conversations",
                                palette,
                                None,
                            )
                            .mt(px(space::MD)),
                        )
                        .children(groups.into_iter().enumerate().map(|(index, room)| {
                            row(
                                group_index + index,
                                group_scroll_index + index,
                                room,
                                0,
                                String::new(),
                            )
                        }))
                })
                .when(empty_direct_view, |sidebar| {
                    sidebar.child(
                        div()
                            .px(px(space::LG))
                            .text_size(px(typography::META))
                            .text_color(rgb(palette.nav_muted))
                            .child("No direct messages or groups yet"),
                    )
                }),
        )
}

fn conversation_section_heading(
    id: &'static str,
    label: &'static str,
    palette: Palette,
    action: Option<AnyElement>,
) -> impl IntoElement + Styled {
    div()
        .id(id)
        .test_support()
        .px(px(space::LG))
        .pb(px(space::SM))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(typography::SECTION))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.nav_muted))
        .child(label)
        .children(action)
}

fn direct_message(item: DirectMessageItem, height: Pixels, palette: Palette) -> impl IntoElement {
    div()
        .mx(px(space::SM))
        .h(height)
        .flex_shrink_0()
        .px(px(space::SM))
        .flex()
        .items_center()
        .gap(px(space::SM))
        .rounded(px(radius::SM))
        .hover(|style| style.bg(rgb(palette.nav_hover)))
        .child(sidebar_avatar(item.initial, None, item.online, palette))
        .child(item.name)
}
