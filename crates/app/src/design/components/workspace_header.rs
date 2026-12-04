use gpui_kit::{
    AnyElement, FontWeight, IntoElement, Role, TestSupportExt as _,
    assets::IconName,
    component::{Icon, Sizable as _},
    div,
    prelude::*,
    px, relative, rgb,
};

use crate::design::tokens::{color::Palette, dimension, space, typography};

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
    let conversation = matches!(heading, WorkspaceHeading::Conversation { .. });
    let (title, subtitle, member_count) = match heading {
        WorkspaceHeading::Workspace { name, subtitle } => (name, subtitle, None),
        WorkspaceHeading::Conversation {
            name,
            topic,
            member_count,
        } => (
            name,
            (!narrow && !topic.trim().is_empty()).then_some(topic),
            (!narrow).then_some(member_count).flatten(),
        ),
    };
    let inline_topic = conversation && subtitle.is_some();

    div()
        .id("workspace-header")
        .test_support()
        .h(px(dimension::HEADER))
        .flex_shrink_0()
        .px(px(space::LG))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(space::MD))
        .when(!conversation, |header| {
            header.border_b_1().border_color(rgb(palette.border))
        })
        .bg(rgb(palette.surface))
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(space::SM))
                .children(navigation_control)
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .flex()
                        .when(conversation, |heading| {
                            heading.items_center().gap(px(space::MD))
                        })
                        .when(!conversation, |heading| heading.flex_col())
                        .child(
                            div()
                                .id("workspace-heading")
                                .test_support()
                                .role(Role::Heading)
                                .aria_level(1)
                                .aria_label(title.clone())
                                .min_w_0()
                                .when(inline_topic, |title| {
                                    title.max_w(relative(0.55)).flex_shrink_0()
                                })
                                .text_size(px(typography::TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(title),
                        )
                        .children(subtitle.map(|subtitle| {
                            div()
                                .min_w_0()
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
                .children(member_count.map(|count| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::XS))
                        .text_color(rgb(palette.text_muted))
                        .text_size(px(typography::META))
                        .child(Icon::new(IconName::Users).small())
                        .child(count.to_string())
                }))
                .children(notification_control)
                .children(search_control),
        )
}
