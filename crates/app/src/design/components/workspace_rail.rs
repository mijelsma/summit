use std::sync::Arc;

use gpui_kit::{AnyElement, IntoElement, RenderImage, div, prelude::*, px, rgb};

use super::{AvatarStyle, SidebarNavigation, avatar};
use crate::design::tokens::{color::Palette, dimension, space, typography};

pub(crate) fn workspace_rail(
    palette: Palette,
    workspace: AnyElement,
    account_menu: Option<AnyElement>,
    create_menu: Option<AnyElement>,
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
                div()
                    .absolute()
                    .top(px(-3.))
                    .right(px(-3.))
                    .min_w(px(17.))
                    .h(px(17.))
                    .px(px(space::XS))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(rgb(palette.danger_soft))
                    .text_color(rgb(palette.danger))
                    .text_size(px(typography::SECTION))
                    .child(unread_count.to_string()),
            )
        })
}
