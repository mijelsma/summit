use gpui_kit::{
    AnyElement, FontWeight, IntoElement, assets::IconName, component::Icon, div, prelude::*, px,
    rgb,
};

use super::SidebarNavigation;
use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

pub(crate) fn workspace_rail(
    palette: Palette,
    workspace: AnyElement,
    account_menu: Option<AnyElement>,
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
        .child(rail_activity(palette))
        .child(div().flex_1())
        .children(account_menu)
}

pub(crate) fn workspace_mark(
    workspace_name: &str,
    unread_count: u32,
    palette: Palette,
) -> impl IntoElement {
    let workspace_initial: String = workspace_name
        .chars()
        .next()
        .unwrap_or('W')
        .to_uppercase()
        .collect();
    div()
        .id("active-workspace")
        .relative()
        .size(px(dimension::WORKSPACE_MARK))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius::MD))
        .bg(rgb(palette.nav_text))
        .text_color(rgb(palette.nav_sidebar))
        .font_weight(FontWeight::BOLD)
        .child(workspace_initial)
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

fn rail_activity(palette: Palette) -> impl IntoElement {
    div()
        .id("rail-activity")
        .w(px(52.))
        .py(px(space::XS))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(2.))
        .rounded(px(radius::SM))
        .text_color(rgb(palette.nav_muted))
        .child(Icon::new(IconName::CircleDot).size(px(dimension::RAIL_ICON)))
        .child(div().text_size(px(9.)).child("Activity"))
}
