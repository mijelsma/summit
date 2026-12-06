use std::sync::Arc;

use gpui_kit::{
    IntoElement, ObjectFit, RenderImage, Role, TestSupportExt as _, div, img, prelude::*, px, rgb,
};

use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

pub(crate) enum ImageThumbnailContent {
    Ready(Arc<RenderImage>),
    Status(&'static str),
}

pub(crate) fn image_thumbnail_frame(
    content: ImageThumbnailContent,
    description: String,
    palette: Palette,
) -> impl IntoElement {
    div()
        .id("attachment-thumbnail")
        .test_support()
        .w_full()
        .max_w(px(dimension::IMAGE_THUMBNAIL_WIDTH))
        .h(px(dimension::IMAGE_THUMBNAIL_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(px(radius::MD))
        .border_1()
        .border_color(rgb(palette.border))
        .bg(rgb(palette.surface_subtle))
        .child(match content {
            ImageThumbnailContent::Ready(image) => div()
                .id("attachment-thumbnail-image")
                .test_support()
                .role(Role::Image)
                .aria_label(description)
                .size_full()
                .child(
                    img(image)
                        .id("thumbnail-raster")
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element(),
            ImageThumbnailContent::Status(status) => div()
                .id("attachment-thumbnail-status")
                .test_support()
                .role(Role::Status)
                .aria_label(status)
                .w_full()
                .min_w(px(0.))
                .px(px(space::SM))
                .whitespace_normal()
                .text_center()
                .text_size(px(typography::META))
                .text_color(rgb(palette.text_muted))
                .child(status)
                .into_any_element(),
        })
}
