use gpui_kit::{
    AnyElement, FontWeight, IntoElement, TestSupportExt as _, div, prelude::*, px, rgb,
};

use crate::design::tokens::{color::Palette, dimension, space, typography};

pub(crate) fn workspace_top_bar(
    search: Option<AnyElement>,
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
                    .w_full()
                    .max_w(px(dimension::WORKSPACE_SEARCH_MAX_WIDTH))
                    .child(search)
                    .into_any_element()
            },
        ));
    let foreground = rgb(if active {
        palette.nav_text
    } else {
        palette.nav_muted
    });
    let background = rgb(palette.nav_rail);
    let border = rgb(palette.nav_border);
    let surface = div().id("workspace-top-bar").test_support().flex_shrink_0();

    #[cfg(target_os = "macos")]
    let surface = surface.child(
        gpui_kit::component::TitleBar::new()
            .bg(background)
            .text_color(foreground)
            .border_color(border)
            .child(contents),
    );

    // Other desktop platforms retain their system chrome. This is app
    // navigation on those platforms and in the browser, not a second title bar.
    #[cfg(not(target_os = "macos"))]
    let surface = surface
        .h(gpui_kit::component::TITLE_BAR_HEIGHT)
        .flex()
        .items_center()
        .bg(background)
        .text_color(foreground)
        .border_b_1()
        .border_color(border)
        .child(contents);

    surface
}
