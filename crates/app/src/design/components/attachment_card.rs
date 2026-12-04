use gpui_kit::{
    IntoElement, Role, TestSupportExt as _,
    assets::IconName,
    component::{Icon, Sizable as _},
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::AttachmentInfo;

use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

pub(crate) fn attachment_card(file: &AttachmentInfo, palette: Palette) -> impl IntoElement {
    let byte_count = file.size().map(|size| {
        const KIB: u64 = 1024;
        const MIB: u64 = KIB * 1024;
        if size < KIB {
            format!("{size} B")
        } else if size < MIB {
            format!("{:.1} KiB", size as f64 / KIB as f64)
        } else {
            format!("{:.1} MiB", size as f64 / MIB as f64)
        }
    });
    let label = byte_count.as_ref().map_or_else(
        || file.name().to_owned(),
        |size| format!("{} · {size}", file.name()),
    );
    div()
        .id("attachment-card")
        .test_support()
        .role(Role::Group)
        .aria_label(label)
        .min_w(px(0.))
        .w_full()
        .max_w(px(dimension::ATTACHMENT_CARD_WIDTH))
        .h(px(dimension::ATTACHMENT_CARD_HEIGHT))
        .flex()
        .items_center()
        .gap(px(space::MD))
        .px(px(space::MD))
        .border_1()
        .border_color(rgb(palette.border))
        .rounded(px(radius::MD))
        .bg(rgb(palette.surface_hover))
        .child(Icon::new(IconName::FileText).small())
        .child(
            div()
                .min_w(px(0.))
                .flex_1()
                .truncate()
                .text_size(px(typography::BODY))
                .child(file.name().to_owned()),
        )
        .children(byte_count.map(|label| {
            div()
                .flex_shrink_0()
                .text_size(px(typography::META))
                .text_color(rgb(palette.text_muted))
                .child(label)
        }))
}
