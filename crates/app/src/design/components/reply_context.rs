use gpui_kit::{FontWeight, IntoElement, Role, TestSupportExt as _, div, prelude::*, px, rgb};
use matrix_workspace_core::Message;

use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

pub(crate) struct ReplyContext {
    title: String,
    excerpt: Option<String>,
    available: bool,
}

impl ReplyContext {
    pub(crate) fn from_message(message: Option<&Message>) -> Self {
        match message {
            Some(message) if message.is_redacted() => Self {
                title: "Original message deleted".into(),
                excerpt: None,
                available: false,
            },
            Some(message) => {
                let author = message.author_label();
                Self {
                    title: format!("Reply to {author}"),
                    excerpt: message.excerpt(),
                    available: true,
                }
            }
            None => Self {
                title: "Original message unavailable".into(),
                excerpt: None,
                available: false,
            },
        }
    }

    pub(crate) fn label(&self) -> String {
        self.excerpt.as_ref().map_or_else(
            || self.title.clone(),
            |excerpt| format!("{} · {excerpt}", self.title),
        )
    }

    pub(crate) fn render(self, palette: Palette) -> impl IntoElement {
        div()
            .id("reply-context")
            .test_support()
            .role(Role::Group)
            .aria_label(self.label())
            .min_w(px(0.))
            .w_full()
            .h(px(dimension::MESSAGE_REPLY_CONTEXT))
            .rounded(px(radius::SM))
            .bg(rgb(palette.surface_subtle))
            .border_l_2()
            .border_color(rgb(if self.available {
                palette.accent
            } else {
                palette.border_strong
            }))
            .px(px(space::SM))
            .flex()
            .flex_col()
            .justify_center()
            .text_color(rgb(palette.text_muted))
            .text_size(px(typography::SECTION))
            .line_height(px(15.))
            .child(
                div()
                    .truncate()
                    .text_color(rgb(if self.available {
                        palette.text
                    } else {
                        palette.text_muted
                    }))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title),
            )
            .children(self.excerpt.map(|excerpt| div().truncate().child(excerpt)))
    }
}
