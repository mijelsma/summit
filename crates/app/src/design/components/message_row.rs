use std::sync::Arc;

use gpui_kit::component::{
    ActiveTheme as _,
    button::{Button, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenuItem},
    text::{TextView, TextViewState, TextViewStyle},
};
use gpui_kit::{
    Anchor, AnyElement, App, AvailableSpace, ClipboardItem, FontWeight, IntoElement, Overflow,
    Pixels, RenderImage, StyleRefinement, TestSupportExt as _, Window, div, prelude::*, px, rems,
    rgb, size,
};
use matrix_workspace_core::{Message, is_message_link, plain_web_links};

use super::{AvatarStyle, MessageActionBar, attachment_card, avatar};

use crate::{
    MessageExtras,
    design::tokens::{
        color::{self, Palette},
        dimension, space, typography,
    },
    open_external_url::open_external_url,
};

pub(super) const MESSAGE_ROW_HOVER_GROUP: &str = "message-row";

pub(crate) enum MessageBodyFormat {
    Matrix,
    PreviewMarkdown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MessageHeader {
    Full,
    Continuation,
}

pub(crate) struct MessageRowStyle {
    pub(crate) narrow: bool,
    pub(crate) width: Pixels,
    pub(crate) palette: Palette,
    pub(crate) format: MessageBodyFormat,
    pub(crate) header: MessageHeader,
}

#[derive(Default)]
pub(crate) struct MessageRowAccessories {
    pub(crate) author_photo: Option<Arc<RenderImage>>,
    pub(crate) action: Option<MessageActionBar>,
    pub(crate) reply: Option<AnyElement>,
    pub(crate) reaction_chips: Vec<AnyElement>,
    pub(crate) attachment: Option<AnyElement>,
    pub(crate) public_read_receipt: Option<String>,
}

pub(crate) fn message_row(
    index: usize,
    message: Message,
    extras: MessageExtras,
    style: MessageRowStyle,
    accessories: MessageRowAccessories,
) -> impl IntoElement {
    let MessageRowStyle {
        narrow,
        width: row_width,
        palette,
        format,
        header,
    } = style;
    let MessageRowAccessories {
        author_photo,
        action,
        reply,
        reaction_chips,
        attachment,
        public_read_receipt,
    } = accessories;
    let edited = message.is_edited();
    let redacted = message.is_redacted();
    let available_body_width = available_body_width(narrow, row_width);
    let body_width = message_body_width(narrow, row_width, header);
    let body = if let Some(attachment) = attachment {
        attachment
    } else if let Some(file) = message.attachment() {
        attachment_card(file, palette).into_any_element()
    } else {
        let body = match (redacted, message.formatted_body(), format) {
            (true, _, _) => TextView::html("message-body", "<p>Message deleted</p>"),
            (false, Some(formatted), _) => {
                TextView::html("message-body", formatted.html().to_owned())
            }
            (false, None, MessageBodyFormat::Matrix) => {
                TextView::html("message-body", plain_text_document(message.body()))
            }
            (false, None, MessageBodyFormat::PreviewMarkdown) => {
                TextView::markdown("message-body", message.body().to_owned())
            }
        };
        styled_message_body(body, body_width, palette, redacted).into_any_element()
    };
    let mut content = div()
        .id(("message-content", index))
        .test_support()
        .w(available_body_width)
        .max_w(available_body_width)
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap(px(space::XS))
        .children((header == MessageHeader::Full).then(|| {
            div()
                .when(action.is_some(), |header| {
                    header.pr(px(if narrow {
                        dimension::MESSAGE_ACTION_NARROW_RESERVE
                    } else {
                        dimension::MESSAGE_ACTION
                    }))
                })
                .flex()
                .items_center()
                .gap(px(space::SM))
                .child(
                    div()
                        .min_w(px(0.))
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(typography::BODY))
                        .child(message.author_label().to_owned()),
                )
                .child(message_details(&message, palette, header, narrow))
                .children(edited.then(|| {
                    div()
                        .flex_shrink_0()
                        .text_size(px(typography::SECTION))
                        .text_color(rgb(palette.text_muted))
                        .child("(edited)")
                }))
        }))
        .children(reply)
        .child(body);

    let reactions = if reaction_chips.is_empty() {
        extras
            .reactions
            .into_iter()
            .map(|label| reaction_pill(label, palette, false).into_any_element())
            .collect()
    } else {
        reaction_chips
    };
    if !reactions.is_empty() {
        content = content.child(
            div()
                .id("message-reactions")
                .h(px(26.))
                .mt(px(space::XS))
                .flex()
                .gap(px(space::SM))
                .overflow_x_scroll()
                .restrict_scroll_to_axis()
                .children(reactions),
        );
    }

    if let Some(summary) = extras.thread_summary {
        content = content.child(
            div()
                .mt(px(space::XS))
                .text_color(rgb(palette.accent))
                .text_size(px(typography::META))
                .font_weight(FontWeight::SEMIBOLD)
                .child(summary),
        );
    }

    if let Some(readers) = public_read_receipt {
        content = content.child(
            div()
                .id(("message-read-receipt", index))
                .test_support()
                .aria_label(readers.clone())
                .h(px(dimension::MESSAGE_READ_RECEIPT))
                .flex_shrink_0()
                .text_size(px(typography::META))
                .line_height(px(dimension::MESSAGE_READ_RECEIPT))
                .text_color(rgb(palette.text_muted))
                .truncate()
                .child(readers),
        );
    }

    let author_gutter = match header {
        MessageHeader::Full => avatar(
            message.author_label(),
            author_photo,
            AvatarStyle::Author(&message.sender),
            palette,
        ),
        MessageHeader::Continuation => div()
            .w(px(dimension::AVATAR))
            .flex()
            .justify_center()
            .child(message_details(&message, palette, header, narrow)),
    };
    div()
        .id(gpui_kit::SharedString::from(message.id))
        .group(MESSAGE_ROW_HOVER_GROUP)
        .relative()
        .h_full()
        .min_w(px(0.))
        .px(px(if narrow { space::LG } else { space::XXL }))
        .pt(px(if header == MessageHeader::Full {
            space::SM
        } else {
            space::XS / 2.
        }))
        .pb(px(if header == MessageHeader::Full {
            space::XS
        } else {
            space::XS / 2.
        }))
        .flex()
        .gap(px(space::MD))
        .hover(|style| style.bg(rgb(palette.surface_hover)))
        .when_some(
            action.as_ref().map(|actions| actions.focus.clone()),
            |row, focus| {
                row.on_click(move |event, window, cx| {
                    if window.last_input_was_touch()
                        && event.standard_click()
                        && !focus.contains_focused(window, cx)
                    {
                        focus.focus(window, cx);
                    }
                })
            },
        )
        .child(author_gutter.flex_shrink_0())
        .child(content)
        .children(action.map(|action| {
            div()
                .absolute()
                .right(px(space::SM))
                .top(px(if header == MessageHeader::Continuation && !narrow {
                    -space::SM
                } else {
                    0.
                }))
                .child(action)
        }))
}

pub(crate) fn formatted_message_height(
    html: &str,
    width: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Pixels {
    // Measure the same document without touching a visible row's selection state.
    let state = cx.new(|cx| TextViewState::html(html, cx));
    let palette = color::for_dark_mode(cx.theme().is_dark());
    styled_message_body(TextView::new(&state), width, palette, false)
        .into_any_element()
        .layout_as_root(
            size(AvailableSpace::Definite(width), AvailableSpace::MaxContent),
            window,
            cx,
        )
        .height
}

fn styled_message_body(
    body: TextView,
    body_width: Pixels,
    palette: Palette,
    redacted: bool,
) -> TextView {
    let mut code = StyleRefinement::default()
        .whitespace_nowrap()
        .pt(px(dimension::MESSAGE_CODE_HEADER))
        .pb(px(space::SM))
        .bg(rgb(palette.surface_subtle))
        .border_color(rgb(palette.border));
    code.overflow.x = Some(Overflow::Scroll);
    // Keep vertical mouse-wheel gestures for the conversation rather than
    // converting them into horizontal movement inside the code block.
    code.restrict_scroll_to_axis = Some(true);
    body.style(
        TextViewStyle::default()
            .paragraph_gap(rems(0.5))
            .code_block(code),
    )
    .code_block_actions(move |block, _, _| {
        let code = block.code();
        div()
            .flex()
            .items_center()
            .gap(px(space::SM))
            .text_size(px(typography::SECTION))
            .text_color(rgb(palette.text_muted))
            .child(block.lang().unwrap_or_else(|| "Code".into()))
            .child(
                Button::new("copy-code")
                    .ghost()
                    .compact()
                    .h(px(space::XL))
                    .label("Copy")
                    .accessibility_label("Copy code")
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));
                    }),
            )
    })
    .link(|link, _| is_message_link(link.url.as_str()).then(|| link.clone()))
    .on_link_click(|url, _, _, cx| {
        if is_message_link(url.as_str()) {
            open_external_url(url.as_str(), cx);
        }
    })
    .selectable(true)
    .scrollable(false)
    .w(body_width)
    .max_w(body_width)
    .min_w(px(0.))
    .whitespace_normal()
    .text_size(px(typography::BODY))
    .when(redacted, |text| text.text_color(rgb(palette.text_muted)))
    .line_height(px(dimension::MESSAGE_LINE))
}

fn message_details(
    message: &Message,
    palette: Palette,
    header: MessageHeader,
    narrow: bool,
) -> AnyElement {
    let full = message.timestamp.full();
    let compact = message.timestamp.compact();
    let links = message.web_links();
    if full == compact && links.is_empty() {
        return div()
            .flex_shrink_0()
            .text_size(px(typography::META))
            .text_color(rgb(palette.text_muted))
            .child(full.to_owned())
            .into_any_element();
    }
    let full = full.to_owned();
    let sender = message.sender.clone();
    let links: Vec<_> = links.into_iter().map(str::to_owned).collect();
    let label = if header == MessageHeader::Continuation {
        format!("Message details · {} · {full}", message.author_label())
    } else {
        format!("Message details · {full}")
    };
    Button::new("message-details")
        .ghost()
        .compact()
        .flex_shrink_0()
        .h(px(space::XL))
        .px(px(if header == MessageHeader::Continuation {
            0.
        } else {
            space::XS
        }))
        .text_size(px(if header == MessageHeader::Continuation {
            typography::SECTION
        } else {
            typography::META
        }))
        .text_color(rgb(palette.text_muted))
        .label(compact.to_owned())
        .accessibility_label(label)
        .when(!narrow, |button| {
            button.tooltip(format!("{full} · {sender}"))
        })
        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
            let mut menu = menu
                .accessibility_label("Message details")
                .item(PopupMenuItem::label(full.clone()))
                .item(PopupMenuItem::label(sender.clone()));
            // TextView links respond to the pointer. The message's existing
            // keyboard-reachable details menu exposes the same safe URLs.
            if !links.is_empty() {
                menu = menu
                    .separator()
                    .item(PopupMenuItem::label("Links in this message"));
                for url in &links {
                    let url = url.clone();
                    menu = menu.item(PopupMenuItem::new(url.clone()).on_click(move |_, _, cx| {
                        open_external_url(&url, cx);
                    }));
                }
            }
            menu
        })
        .into_any_element()
}

pub(crate) fn message_body_width(narrow: bool, row_width: Pixels, header: MessageHeader) -> Pixels {
    let width = available_body_width(narrow, row_width);
    let width = if header == MessageHeader::Continuation {
        width
            - px(if narrow {
                dimension::MESSAGE_ACTION_NARROW_RESERVE
            } else {
                dimension::MESSAGE_ACTION
            })
    } else {
        width
    };
    width.max(px(1.)).min(px(760.))
}

fn available_body_width(narrow: bool, row_width: Pixels) -> Pixels {
    let horizontal_padding = if narrow { space::LG } else { space::XXL } * 2.;
    (row_width - px(horizontal_padding + dimension::AVATAR + space::MD)).max(px(1.))
}

fn plain_text_document(text: &str) -> String {
    let mut html = String::from("<p>");
    let mut start = 0;
    for link in plain_web_links(text) {
        push_escaped_message_text(&mut html, &text[start..link.start]);
        let url = &text[link.clone()];
        html.push_str("<a href=\"");
        push_escaped_message_text(&mut html, url);
        html.push_str("\">");
        push_escaped_message_text(&mut html, url);
        html.push_str("</a>");
        start = link.end;
    }
    push_escaped_message_text(&mut html, &text[start..]);
    html.push_str("</p>");
    html
}

fn push_escaped_message_text(html: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => html.push_str("&amp;"),
            '<' => html.push_str("&lt;"),
            '>' => html.push_str("&gt;"),
            '"' => html.push_str("&quot;"),
            '\n' => html.push_str("<br>"),
            _ => html.push(ch),
        }
    }
}

pub(crate) fn reaction_pill(label: String, palette: Palette, selected: bool) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .h(px(24.))
        .px(px(space::SM))
        .flex()
        .items_center()
        .rounded_full()
        .border_1()
        .border_color(rgb(if selected {
            palette.accent
        } else {
            palette.border
        }))
        .bg(rgb(if selected {
            palette.accent_soft
        } else {
            palette.surface_subtle
        }))
        .text_size(px(typography::META))
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_message_markup_remains_literal() {
        assert_eq!(
            plain_text_document("<img src=\"url\"> & **text**\nnext"),
            "<p>&lt;img src=&quot;url&quot;&gt; &amp; **text**<br>next</p>",
        );
    }

    #[test]
    fn plain_text_links_keep_the_same_visible_text_and_escape_the_href() {
        assert_eq!(
            plain_text_document(
                "Read (https://example.test/?x=1&y=2#part), then\nhttps://example.test/again."
            ),
            "<p>Read (<a href=\"https://example.test/?x=1&amp;y=2#part\">https://example.test/?x=1&amp;y=2#part</a>), then<br><a href=\"https://example.test/again\">https://example.test/again</a>.</p>"
        );
    }
}
