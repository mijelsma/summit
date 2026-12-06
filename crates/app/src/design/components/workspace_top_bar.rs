use gpui_kit::{
    AnyElement, FontWeight, IntoElement, TestSupportExt as _, div, prelude::*, px, rgb,
};

use crate::design::tokens::{color::Palette, dimension, space, typography};

pub(crate) fn workspace_top_bar(
    search: Option<AnyElement>,
    focus_control: Option<AnyElement>,
    active: bool,
    palette: Palette,
) -> impl IntoElement {
    let contents = div()
        .w_full()
        .min_w_0()
        .px(px(space::MD))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(space::SM))
        .child(search.map_or_else(
            || {
                div()
                    .text_size(px(typography::META))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Summit")
                    .into_any_element()
            },
            |search| {
                div()
                    .flex_1()
                    .min_w_0()
                    .max_w(px(dimension::WORKSPACE_SEARCH_MAX_WIDTH))
                    .child(search)
                    .into_any_element()
            },
        ))
        .children(focus_control);
    let foreground = rgb(if active {
        palette.nav_text
    } else {
        palette.nav_muted
    });
    let background = rgb(palette.nav_rail);
    let surface = div().id("workspace-top-bar").test_support().flex_shrink_0();

    #[cfg(target_os = "macos")]
    let surface = surface.child(
        gpui_kit::component::TitleBar::new()
            .h(px(dimension::WORKSPACE_TOP_BAR))
            .bg(background)
            .text_color(foreground)
            .border_color(background)
            .child(contents),
    );

    // Other desktop platforms retain their system chrome. This is app
    // navigation on those platforms and in the browser, not a second title bar.
    #[cfg(not(target_os = "macos"))]
    let surface = surface
        .h(px(dimension::WORKSPACE_TOP_BAR))
        .flex()
        .items_center()
        .bg(background)
        .text_color(foreground)
        .child(contents);

    surface
}
