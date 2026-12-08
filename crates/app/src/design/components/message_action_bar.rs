use gpui_kit::{
    AnyElement, App, Div, FocusHandle, IntoElement, RenderOnce, Role, TestSupportExt as _, Window,
    div, prelude::*, px, rgb,
};

use super::message_row::MESSAGE_ROW_HOVER_GROUP;
use crate::design::tokens::{color::Palette, radius, space};

#[derive(IntoElement)]
pub(crate) struct MessageActionBar {
    pub(crate) focus: FocusHandle,
    pub(crate) palette: Palette,
    pub(crate) buttons: Vec<AnyElement>,
}

impl MessageActionBar {
    pub(crate) fn surface(palette: Palette) -> Div {
        div()
            .flex()
            .items_center()
            .rounded(px(radius::MD))
            .border_1()
            .border_color(rgb(palette.border))
            .bg(rgb(palette.surface))
            .px(px(space::XS))
    }
}

impl RenderOnce for MessageActionBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let reveal_on_focus = (window.last_input_was_keyboard() || window.last_input_was_touch())
            && self.focus.contains_focused(window, cx);
        Self::surface(self.palette)
            .id("message-action-bar")
            .test_support()
            .role(Role::Group)
            .aria_label("Message actions")
            .track_focus(&self.focus)
            .tab_stop(false)
            // Keep the controls in the tab order. Pointer focus alone must
            // not keep the bar visible after the pointer leaves the row.
            .opacity(if reveal_on_focus { 1. } else { 0. })
            .group_hover(MESSAGE_ROW_HOVER_GROUP, |style| style.opacity(1.))
            .children(self.buttons)
    }
}
