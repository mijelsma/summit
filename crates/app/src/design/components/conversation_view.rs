use gpui_kit::{
    App, ClickEvent, FontWeight, IntoElement, TestSupportExt as _, Window,
    assets::IconName,
    base::{Tab, Tabs},
    component::{Icon, Sizable as _},
    div,
    prelude::*,
    px, rgb, transparent_black,
};
use matrix_workspace_core::{Room, RoomKind};

use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ConversationView {
    #[default]
    Messages,
    Details,
}

impl ConversationView {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Messages => "Messages",
            Self::Details => "Details",
        }
    }

    pub(crate) fn tabs(
        self,
        palette: Palette,
        select: impl Fn(Self, &ClickEvent, &mut Window, &mut App) + Clone + 'static,
    ) -> impl IntoElement {
        Tabs::new("conversation-views")
            .h(px(dimension::CONVERSATION_TABS))
            .flex()
            .flex_shrink_0()
            .px(px(space::LG))
            .gap(px(space::XS))
            .border_b_1()
            .border_color(rgb(palette.border))
            .children(
                [
                    (
                        Self::Messages,
                        "conversation-messages-tab",
                        IconName::MessageSquare,
                    ),
                    (
                        Self::Details,
                        "conversation-details-tab",
                        IconName::FileText,
                    ),
                ]
                .into_iter()
                .enumerate()
                .map(move |(index, (view, id, icon))| {
                    let select = select.clone();
                    let selected = self == view;
                    Tab::new(id)
                        .accessibility_label(view.label())
                        .set_position(index + 1, 2)
                        .selected(selected)
                        .relative()
                        .h_full()
                        .px(px(space::MD))
                        .gap(px(space::SM))
                        .border_2()
                        .border_color(transparent_black())
                        .rounded_t(px(radius::SM))
                        .text_size(px(typography::META))
                        .text_color(rgb(if selected {
                            palette.text
                        } else {
                            palette.text_muted
                        }))
                        .when(selected, |tab| tab.font_weight(FontWeight::SEMIBOLD))
                        .hover(|style| style.bg(rgb(palette.surface_hover)))
                        .focus_visible(|style| style.border_color(rgb(palette.tab_indicator)))
                        .child(Icon::new(icon).small())
                        .child(view.label())
                        .when(selected, |tab| {
                            tab.child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .bottom_0()
                                    .h(px(dimension::TAB_INDICATOR))
                                    .bg(rgb(palette.tab_indicator)),
                            )
                        })
                        .on_click(move |event, window, cx| select(view, event, window, cx))
                }),
            )
    }
}

pub(crate) fn conversation_details(
    room: &Room,
    member_count: Option<u32>,
    palette: Palette,
) -> impl IntoElement {
    let kind = match room.kind {
        RoomKind::Channel => "Channel",
        RoomKind::Direct => "Direct message",
        RoomKind::Group => "Group conversation",
    };
    div()
        .id("conversation-details")
        .test_support()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(px(space::XL))
        .py(px(space::LG))
        .child(
            div()
                .w_full()
                .max_w(px(dimension::CONVERSATION_DETAILS_MAX_WIDTH))
                .flex()
                .flex_col()
                .gap(px(space::LG))
                .child(detail("Type", kind.to_owned(), palette))
                .when(!room.topic.trim().is_empty(), |details| {
                    details.child(detail("Topic", room.topic.clone(), palette))
                })
                .children(member_count.map(|count| detail("Members", count.to_string(), palette))),
        )
}

fn detail(label: &'static str, value: String, palette: Palette) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XS))
        .child(
            div()
                .text_size(px(typography::META))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(palette.text_muted))
                .child(label),
        )
        .child(div().text_size(px(typography::BODY)).child(value))
}
