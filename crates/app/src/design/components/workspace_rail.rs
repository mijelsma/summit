use std::sync::Arc;

use gpui_kit::{AnyElement, IntoElement, RenderImage, div, prelude::*, px, rgb};

use super::{AvatarStyle, SidebarNavigation, avatar, count_badge};
use crate::design::tokens::{color::Palette, dimension, space};

pub(crate) fn workspace_rail(
    palette: Palette,
    workspace: AnyElement,
    account_menu: Option<AnyElement>,
    create_menu: Option<AnyElement>,
    focus_button: AnyElement,
    navigation: Option<SidebarNavigation>,
) -> impl IntoElement {
    div()
        .id("workspace-rail")
        .w(px(dimension::WORKSPACE_RAIL))
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .bg(rgb(palette.nav_rail))
        .text_color(rgb(palette.nav_text))
        .py(px(space::MD))
        .gap(px(space::SM))
        .child(workspace)
        .children(navigation.map(|navigation| navigation.render(true, palette)))
        .child(div().flex_1())
        .children(create_menu)
        .child(focus_button)
        .children(account_menu)
}

pub(crate) fn workspace_mark(
    workspace_name: &str,
    picture: Option<Arc<RenderImage>>,
    unread_count: u32,
    palette: Palette,
) -> impl IntoElement {
    div()
        .id("active-workspace")
        .relative()
        .child(avatar(
            workspace_name,
            picture,
            AvatarStyle::Workspace,
            palette,
        ))
        .when(unread_count > 0, |mark| {
            mark.child(
                count_badge(
                    unread_count,
                    px(dimension::WORKSPACE_UNREAD_BADGE),
                    palette.danger_soft,
                    palette.danger,
                )
                .absolute()
                .top(px(-3.))
                .right(px(-3.)),
            )
        })
}
