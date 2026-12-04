use gpui_kit::{
    AnyElement, FontWeight, IntoElement,
    assets::IconName,
    component::{Icon, Sizable as _},
    div,
    prelude::*,
    px, rgb,
};

use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

pub(crate) enum WorkspaceHeading {
    Workspace {
        name: String,
        subtitle: Option<String>,
    },
    Conversation {
        name: String,
        topic: String,
        member_count: Option<u32>,
    },
}

pub(crate) fn workspace_header(
    heading: WorkspaceHeading,
    narrow: bool,
    navigation_control: Option<AnyElement>,
    search_control: Option<AnyElement>,
    notification_control: Option<AnyElement>,
    palette: Palette,
) -> impl IntoElement {
    let (title, subtitle, member_count) = match heading {
        WorkspaceHeading::Workspace { name, subtitle } => (name, subtitle, None),
        WorkspaceHeading::Conversation {
            name,
            topic,
            member_count,
        } => (name, (!topic.is_empty()).then_some(topic), member_count),
    };
    let member_action = (!narrow)
        .then(|| member_count.map(|count| format!("{count} members")))
        .flatten();

    div()
        .id("workspace-header")
        .h(px(dimension::HEADER))
        .flex_shrink_0()
        .px(px(if narrow { space::LG } else { space::XXL }))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(space::SM))
        .border_b_1()
        .border_color(rgb(palette.border))
        .bg(rgb(palette.surface))
        .child(
            div()
                .min_w(px(0.))
                .flex()
                .items_center()
                .gap(px(space::MD))
                .children(navigation_control)
                .child(
                    div()
                        .min_w(px(0.))
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(typography::TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(title),
                        )
                        .children(subtitle.map(|subtitle| {
                            div()
                                .text_size(px(typography::META))
                                .text_color(rgb(palette.text_muted))
                                .truncate()
                                .child(subtitle)
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(space::SM))
                .children(member_action.map(|label| header_member_count(label, palette)))
                .children(notification_control)
                .children(search_control),
        )
}

fn header_member_count(label: String, palette: Palette) -> impl IntoElement {
    div()
        .h(px(dimension::HEADER_ACTION))
        .min_w(px(dimension::HEADER_ACTION))
        .flex_shrink_0()
        .px(px(space::SM))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(space::XS))
        .rounded(px(radius::SM))
        .border_1()
        .border_color(rgb(palette.border))
        .text_color(rgb(palette.text_muted))
        .text_size(px(typography::META))
        .hover(|style| style.bg(rgb(palette.surface_hover)))
        .child(Icon::new(IconName::Users).small())
        .child(label)
}
