use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, Pixels, RenderOnce, ScrollHandle, SharedString,
    Window,
    assets::IconName,
    base::Button,
    canvas,
    component::{Icon, Sizable as _},
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{Room, RoomKind};

use super::{
    DmRowFocus,
    avatar::{initials, sidebar_avatar},
    sidebar::SelectRoom,
    sidebar_row_focus::sidebar_row_focus,
};
use crate::{
    conversation_avatars::ConversationAvatars,
    design::tokens::{color::Palette, dimension, radius, space, typography},
    presentation::conversation_label,
};

#[derive(IntoElement)]
pub(super) struct SidebarRoomRow {
    pub(super) index: usize,
    pub(super) scroll_index: usize,
    pub(super) focus_scope: String,
    pub(super) dm_row_focus: Option<DmRowFocus>,
    pub(super) depth: usize,
    pub(super) room: Room,
    pub(super) avatars: Option<Rc<ConversationAvatars>>,
    pub(super) is_selected: bool,
    pub(super) on_select: SelectRoom,
    pub(super) palette: Palette,
    pub(super) scroll: ScrollHandle,
    pub(super) height: Pixels,
}

impl RenderOnce for SidebarRoomRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            index,
            scroll_index,
            focus_scope,
            dm_row_focus,
            depth,
            room,
            avatars,
            is_selected,
            on_select,
            palette,
            scroll,
            height,
        } = self;
        let key = SharedString::from(format!("sidebar-room-focus:{} {}", room.id, focus_scope));
        let focus = sidebar_row_focus(key, scroll, scroll_index, window, cx);
        if let Some(rows) = dm_row_focus {
            rows.register(&room.id, &focus);
        }
        let unread = room.read_state.unread_count > 0;
        let symbol_color = if is_selected {
            palette.nav_active_text
        } else {
            palette.nav_muted
        };
        let label_color = if !is_selected && unread {
            palette.nav_text
        } else {
            symbol_color
        };
        let (badge_fill, badge_text) = if is_selected {
            (palette.nav_active_text, palette.nav_active)
        } else {
            (palette.nav_text, palette.nav_sidebar)
        };
        let symbol = match room.kind {
            RoomKind::Channel => div()
                .flex_shrink_0()
                .text_color(rgb(symbol_color))
                .child("#")
                .into_any_element(),
            RoomKind::Direct => direct_avatar(&room, avatars, palette),
            RoomKind::Group => Icon::new(IconName::Users)
                .small()
                .text_color(rgb(symbol_color))
                .into_any_element(),
        };
        Button::new(("room", index))
            .track_focus(&focus)
            .accessibility_label(format!("Open {}", conversation_label(&room)))
            .mx(px(space::SM))
            .h(height)
            .flex_shrink_0()
            .px(px(space::SM))
            .pl(px(space::SM + dimension::space_indent(depth)))
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(radius::SM))
            .cursor_pointer()
            .when(is_selected, |row| row.bg(rgb(palette.nav_active)))
            .when(!is_selected, |row| {
                row.hover(|style| style.bg(rgb(palette.nav_hover)))
            })
            .focus_visible(|style| {
                style.border_2().border_color(rgb(if is_selected {
                    palette.nav_active_focus
                } else {
                    palette.focus
                }))
            })
            .on_click(move |_, window, cx| on_select(room.id.clone(), window, cx))
            .child(
                div()
                    .min_w(px(0.))
                    .flex()
                    .items_center()
                    .gap(px(space::SM))
                    .text_color(rgb(label_color))
                    .font_weight(if unread {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(symbol)
                    .child(div().min_w(px(0.)).truncate().child(room.name)),
            )
            .when(unread, |row| {
                row.child(
                    div()
                        .min_w(px(20.))
                        .flex_shrink_0()
                        .h(px(20.))
                        .px(px(space::XS))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(rgb(badge_fill))
                        .text_color(rgb(badge_text))
                        .text_size(px(typography::SECTION))
                        .child(room.read_state.unread_count.to_string()),
                )
            })
    }
}

fn direct_avatar(
    room: &Room,
    avatars: Option<Rc<ConversationAvatars>>,
    palette: Palette,
) -> AnyElement {
    let initials = initials(&room.name);
    let (Some(avatars), Some(reference)) = (avatars, room.direct_peer_avatar().cloned()) else {
        return sidebar_avatar(initials, None, false, palette).into_any_element();
    };
    let room_id = room.id.clone();
    // The full sidebar keeps offscreen rows mounted for keyboard focus.
    // Prepaint knows their actual clipped bounds, including after scrolling.
    canvas(
        move |bounds, window, cx| {
            if bounds.intersect(&window.content_mask().bounds).is_empty() {
                return None;
            }
            let photo = avatars.photo(&room_id, &reference, window, cx);
            let mut element = sidebar_avatar(initials, photo, false, palette).into_any_element();
            element.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
            Some(element)
        },
        |_, element, window, cx| {
            if let Some(mut element) = element {
                element.paint(window, cx);
            }
        },
    )
    .size(px(dimension::COMPACT_AVATAR))
    .flex_shrink_0()
    .into_any_element()
}
