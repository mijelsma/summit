use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, ScrollHandle, TestSupportExt as _, Window, div,
    prelude::*, px, rgb,
};
use matrix_workspace_core::Room;

use super::{
    SidebarDestination, SidebarNavigation, SidebarSpaces, sidebar_room_list::SidebarRoomList,
};
use crate::{
    DirectMessageItem,
    conversation_avatars::ConversationAvatars,
    design::tokens::{color::Palette, dimension, space, typography},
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
    let list = SidebarRoomList {
        avatars,
        selected_room_id,
        on_select,
        palette,
        scroll,
        row_height,
    }
    .render(
        destination,
        rooms,
        direct_messages,
        spaces,
        channel_actions,
        start_direct_message,
    );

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
        .when(destination == SidebarDestination::Activity, |sidebar| {
            sidebar.child(
                div()
                    .id("activity-heading")
                    .test_support()
                    .px(px(space::LG))
                    .pt(px(space::LG))
                    .flex_shrink_0()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(typography::TITLE))
                    .child("Activity"),
            )
        })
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
        .child(list)
}
