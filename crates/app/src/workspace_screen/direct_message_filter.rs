use std::rc::Rc;

use gpui_kit::{
    App, Context, FocusHandle, IntoElement, Window,
    base::Toggle,
    component::button::{Button, ButtonVariants as _},
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::Room;

use super::WorkspaceScreen;
use crate::design::{
    components::{DmRowFocus, SidebarDestination, SidebarDmFilter, UnreadDmSidebar},
    tokens::{color::Palette, dimension, radius, space, typography},
};

pub(super) struct DirectMessageFilter {
    unread_only: bool,
    toggle_focus: FocusHandle,
    rows: DmRowFocus,
}

impl DirectMessageFilter {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            unread_only: false,
            toggle_focus: cx.focus_handle(),
            rows: DmRowFocus::default(),
        }
    }

    pub(super) fn reset(&mut self) {
        self.unread_only = false;
        self.rows.reset();
    }
}

impl WorkspaceScreen {
    pub(super) fn direct_message_filter(
        &self,
        rooms: &mut Vec<Room>,
        palette: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<SidebarDmFilter> {
        if self.sidebar_destination != SidebarDestination::DirectMessages
            || !self.can_show_conversations(cx)
        {
            return None;
        }
        let filter = &self.direct_message_filter;
        let account = self.active_account(cx).cloned();
        let change = Rc::new(cx.listener(move |screen, pressed: &bool, window, cx| {
            if screen.active_account(cx) == account.as_ref()
                && screen.can_show_conversations(cx)
                && screen.sidebar_destination == SidebarDestination::DirectMessages
            {
                screen.direct_message_filter.unread_only = *pressed;
                screen.direct_message_filter.toggle_focus.focus(window, cx);
                screen
                    .sidebar_scroll
                    .set_offset(gpui_kit::point(px(0.), px(0.)));
                cx.notify();
            }
        }));
        let toggle = Toggle::new("unread-dm-filter")
            .track_focus(&filter.toggle_focus)
            .pressed(filter.unread_only)
            .accessibility_label("Unread conversations only")
            .h(px(dimension::HEADER_ACTION))
            .px(px(space::SM))
            .rounded(px(radius::SM))
            .border_2()
            .border_color(rgb(palette.nav_sidebar))
            .text_size(px(typography::META))
            .text_color(rgb(palette.nav_text))
            .bg(rgb(palette.nav_hover))
            .styles(|styles| {
                styles.pressed(|style| {
                    style
                        .bg(rgb(palette.nav_active))
                        .text_color(rgb(palette.nav_active_text))
                })
            })
            .hover(|style| style.border_color(rgb(palette.nav_border)))
            .focus_visible(|style| {
                style.border_color(rgb(if filter.unread_only {
                    palette.nav_active_focus
                } else {
                    palette.focus
                }))
            })
            .on_change({
                let change = change.clone();
                move |pressed, _, window, cx| change(&pressed, window, cx)
            })
            .child("Unread")
            .into_any_element();
        let unread_only = filter.unread_only.then(|| {
            rooms.retain(|room| room.read_state.unread_count > 0);
            if let Some(focused) = window.focused(cx)
                && let Some(room) = filter.rows.focused_room(&focused)
                && !rooms.iter().any(|visible| visible.id == room)
            {
                let toggle_focus = filter.toggle_focus.clone();
                let screen = cx.weak_entity();
                window.defer(cx, move |window, cx| {
                    // A sync update may remove the active row. Preserve focus
                    // moves the reader made after that update was rendered.
                    if focused.is_focused(window)
                        && screen.upgrade().is_some_and(|screen| {
                            let screen = screen.read(cx);
                            screen.sidebar_destination == SidebarDestination::DirectMessages
                                && screen.direct_message_filter.unread_only
                        })
                    {
                        toggle_focus.focus(window, cx);
                    }
                });
            }
            filter.rows.reset();
            UnreadDmSidebar {
                clear: Button::new("clear-unread-dm-filter")
                    .ghost()
                    .compact()
                    .label("Show all DMs")
                    .on_click(move |_, window, cx| change(&false, window, cx))
                    .into_any_element(),
                focus_rows: filter.rows.clone(),
            }
        });
        Some(SidebarDmFilter {
            toggle,
            unread_only,
        })
    }
}
