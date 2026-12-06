use gpui_kit::{
    AnyElement, App, Div, IntoElement, RenderOnce, Role, TestSupportExt as _, Window, div,
    prelude::*, px, rgb,
};

use super::message_row::MESSAGE_ROW_HOVER_GROUP;
use crate::design::tokens::{color::Palette, radius, space};

#[derive(IntoElement)]
pub(crate) struct MessageActionBar {
    pub(crate) narrow: bool,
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
        let focus = window
            .use_keyed_state("message-action-bar-focus", cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let touch = window.last_input_was_touch();
        Self::surface(self.palette)
            .id("message-action-bar")
            .test_support()
            .role(Role::Group)
            .aria_label("Message actions")
            .track_focus(&focus)
            .tab_stop(false)
            // Transparent (not hidden) at rest so its buttons remain in the
            // tab order. Focus anywhere in the group reveals the same bar.
            .when(!self.narrow && !touch, |bar| {
                bar.opacity(0.)
                    .in_focus(|style| style.opacity(1.))
                    .group_hover(MESSAGE_ROW_HOVER_GROUP, |style| style.opacity(1.))
            })
            .children(self.buttons)
    }
}
