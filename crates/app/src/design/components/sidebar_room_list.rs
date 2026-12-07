use std::rc::Rc;

use gpui_kit::{
    AnyElement, FontWeight, IntoElement, Pixels, ScrollHandle, TestSupportExt as _,
    assets::IconName,
    component::{Icon, Sizable as _},
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{Room, RoomKind};

use super::{
    SidebarChannelRow, SidebarDestination, SidebarSpaces, UnreadDmSidebar,
    avatar::sidebar_avatar,
    sidebar::SelectRoom,
    sidebar_room_row::{STARRED_ROOM_SCOPE, SidebarRoomRow},
    sidebar_space_row::SidebarSpaceRow,
};
use crate::{
    DirectMessageItem,
    conversation_avatars::ConversationAvatars,
    design::tokens::{color::Palette, dimension, radius, space, typography},
};

pub(super) struct SidebarRoomList {
    pub(super) avatars: Option<Rc<ConversationAvatars>>,
    pub(super) selected_room_id: Option<String>,
    pub(super) on_select: SelectRoom,
    pub(super) palette: Palette,
    pub(super) scroll: ScrollHandle,
    pub(super) row_height: Pixels,
    pub(super) unread_only: Option<UnreadDmSidebar>,
}

impl SidebarRoomList {
    pub(super) fn render(
        self,
        destination: SidebarDestination,
        rooms: Vec<Room>,
        direct_messages: Vec<DirectMessageItem>,
        spaces: Option<SidebarSpaces>,
        channel_actions: Option<AnyElement>,
        start_direct_message: Option<AnyElement>,
    ) -> impl IntoElement {
        let palette = self.palette;
        let scroll = self.scroll.clone();
        let list = div()
            .id("conversation-sidebar-list")
            .test_support()
            .min_h(px(0.))
            .flex_1()
            .flex()
            .flex_col()
            // Count the leading space in the scroll range so the last row can clear the edge.
            .pt(px(space::MD))
            .overflow_y_scroll()
            .track_scroll(&scroll);
        match destination {
            SidebarDestination::Activity => {
                let mut unread = rooms
                    .into_iter()
                    .filter(|room| room.read_state.unread_count > 0)
                    .peekable();
                let empty = unread.peek().is_none();
                list.child(conversation_section_heading(
                    "unread-conversations-section",
                    "Unread conversations",
                    IconName::Bell,
                    palette,
                    None,
                ))
                .when(empty, |list| {
                    list.child(
                        div()
                            .id("activity-empty")
                            .test_support()
                            .px(px(space::LG))
                            .text_size(px(typography::META))
                            .text_color(rgb(palette.nav_muted))
                            .child("No unread conversations"),
                    )
                })
                .children(
                    unread.enumerate().map(|(index, room)| {
                        self.row(index, index + 1, room, 0, "activity".into())
                    }),
                )
            }
            SidebarDestination::Home | SidebarDestination::DirectMessages => {
                let direct_messages = if self.unread_only.is_some() {
                    Vec::new()
                } else {
                    direct_messages
                };
                let show_channels = destination == SidebarDestination::Home;
                let (channels, conversations): (Vec<_>, Vec<_>) = rooms
                    .into_iter()
                    .partition(|room| room.kind == RoomKind::Channel);
                let mut favorites = Vec::new();
                if show_channels {
                    favorites.extend(
                        channels
                            .iter()
                            .filter_map(|room| Some((room.favorite?, room.clone()))),
                    );
                    favorites.sort_by(|(left_tag, left), (right_tag, right)| {
                        left_tag
                            .compare_positions(*right_tag)
                            .then_with(|| left.name.cmp(&right.name))
                            .then_with(|| left.id.cmp(&right.id))
                    });
                }
                let favorite_count = favorites.len();
                let favorite_row_count = favorite_count + usize::from(favorite_count > 0);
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
                let channel_row_count = favorite_row_count + channel_header_count + channels.len();
                let channel_count = channels
                    .iter()
                    .filter(|row| matches!(row, SidebarChannelRow::Channel { .. }))
                    .count();
                let show_direct_section = (!show_channels && self.unread_only.is_none())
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
                list.when(favorite_count > 0, |list| {
                    list.child(conversation_section_heading(
                        "starred-section",
                        "Starred",
                        IconName::Star,
                        palette,
                        None,
                    ))
                    .children(favorites.into_iter().enumerate().map(|(index, (_, room))| {
                        self.row(index, index + 1, room, 0, STARRED_ROOM_SCOPE.into())
                    }))
                })
                .when(show_channels, |list| {
                    list.child(
                        conversation_section_heading(
                            "channels-section",
                            "Channels",
                            IconName::Hash,
                            palette,
                            channel_actions,
                        )
                        .mt(px(if favorite_count > 0 {
                            space::MD
                        } else {
                            0.
                        })),
                    )
                })
                .children({
                    let mut room_index = 0;
                    channels
                        .into_iter()
                        .enumerate()
                        .filter_map(|(index, item)| {
                            let index = index + favorite_row_count + channel_header_count;
                            match item {
                                SidebarChannelRow::Channel {
                                    room,
                                    depth,
                                    focus_scope,
                                } => {
                                    let channel =
                                        self.row(room_index, index, room, depth, focus_scope);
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
                                        height: self.row_height,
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
                                IconName::MessagesSquare,
                                palette,
                                start_direct_message,
                            )
                            .mt(px(if show_channels {
                                space::XL
                            } else {
                                0.
                            })),
                        )
                        .children(direct_rooms.into_iter().enumerate().map(|(index, room)| {
                            // The section heading is also a child of the scroll container.
                            self.row(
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
                                .map(|item| direct_message(item, self.row_height, palette)),
                        )
                })
                .when(!groups.is_empty(), |sidebar| {
                    sidebar
                        .child(
                            conversation_section_heading(
                                "group-conversations-section",
                                "Group conversations",
                                IconName::Users,
                                palette,
                                None,
                            )
                            .mt(px(
                                if show_channels || show_direct_section {
                                    space::MD
                                } else {
                                    0.
                                },
                            )),
                        )
                        .children(groups.into_iter().enumerate().map(|(index, room)| {
                            self.row(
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
                            .id("direct-messages-empty")
                            .test_support()
                            .px(px(space::LG))
                            .text_size(px(typography::META))
                            .text_color(rgb(palette.nav_muted))
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(space::XS))
                            .child(if self.unread_only.is_some() {
                                "No unread conversations"
                            } else {
                                "No direct messages or groups yet"
                            })
                            .children(self.unread_only.map(|filter| filter.clear)),
                    )
                })
            }
        }
    }

    fn row(
        &self,
        index: usize,
        scroll_index: usize,
        room: Room,
        depth: usize,
        focus_scope: String,
    ) -> SidebarRoomRow {
        SidebarRoomRow {
            index,
            scroll_index,
            depth,
            focus_scope,
            dm_row_focus: self
                .unread_only
                .as_ref()
                .map(|filter| filter.focus_rows.clone()),
            is_selected: self.selected_room_id.as_deref() == Some(room.id.as_str()),
            avatars: room
                .direct_peer_avatar()
                .and(self.avatars.as_ref())
                .cloned(),
            room,
            on_select: self.on_select.clone(),
            palette: self.palette,
            scroll: self.scroll.clone(),
            height: self.row_height,
        }
    }
}

fn conversation_section_heading(
    id: &'static str,
    label: &'static str,
    icon: IconName,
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
        .text_size(px(typography::META))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette.nav_muted))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(space::SM))
                .child(Icon::new(icon).small())
                .child(label),
        )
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
