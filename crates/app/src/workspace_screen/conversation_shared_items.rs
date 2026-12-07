use std::{collections::HashSet, rc::Rc};

use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, Pixels, Role, TestSupportExt as _,
    UniformListScrollHandle, Window,
    assets::IconName,
    base::Button as BaseButton,
    component::{Icon, Selectable as _, Sizable as _, button::Button},
    div,
    prelude::*,
    px, rgb, uniform_list,
};
use matrix_workspace_core::{Message, Room, is_message_link};

use super::{WorkspaceScreen, room_history::EarlierHistorySurface};
use crate::design::tokens::{color::Palette, radius, space, typography};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum SharedFilter {
    #[default]
    Files,
    Links,
}

impl SharedFilter {
    fn label(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Links => "Links",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Files => IconName::FileText,
            Self::Links => IconName::Link2,
        }
    }

    fn empty(self) -> &'static str {
        match self {
            Self::Files => "No files in the loaded messages",
            Self::Links => "No links in the loaded messages",
        }
    }
}

pub(super) struct SharedItemsView {
    filter: SharedFilter,
    revision: Option<u64>,
    items: Rc<SharedItems>,
    scroll: UniformListScrollHandle,
}

impl Default for SharedItemsView {
    fn default() -> Self {
        Self {
            filter: SharedFilter::default(),
            revision: None,
            items: Rc::default(),
            scroll: UniformListScrollHandle::new(),
        }
    }
}

#[derive(Default)]
struct SharedItems {
    files: Vec<SharedItem>,
    links: Vec<SharedItem>,
}

struct SharedItem {
    event_id: String,
    occurrence: usize,
    label: String,
    byline: String,
}

impl SharedItems {
    fn collect(messages: &[Message]) -> Self {
        let mut items = Self::default();
        for message in messages
            .iter()
            .rev()
            .filter(|message| !message.is_redacted())
        {
            let item = |occurrence, label: &str| SharedItem {
                event_id: message.id.clone(),
                occurrence,
                label: label.to_owned(),
                byline: format!("{} · {}", message.author_label(), message.timestamp.full()),
            };
            if let Some(attachment) = message.attachment() {
                items.files.push(item(0, attachment.name()));
            }
            // Formatted text already provides validated links with the Matrix
            // reply fallback and code blocks excluded. Plain text has no markup.
            if let Some(formatted) = message.formatted_body() {
                items.links.extend(
                    formatted
                        .links()
                        .iter()
                        .enumerate()
                        .map(|(index, link)| item(index, link)),
                );
            } else if message.attachment().is_none() {
                items.links.extend(
                    plain_links(message.body())
                        .enumerate()
                        .map(|(index, link)| item(index, link)),
                );
            }
        }
        items
    }

    fn filtered(&self, filter: SharedFilter) -> &[SharedItem] {
        match filter {
            SharedFilter::Files => &self.files,
            SharedFilter::Links => &self.links,
        }
    }
}

fn plain_links(text: &str) -> impl Iterator<Item = &str> {
    let mut seen = HashSet::new();
    text.split_whitespace()
        .map(|word| {
            let word = word.trim_end_matches(['.', ',', ';', '!']);
            let word = word
                .strip_prefix('(')
                .and_then(|inner| inner.strip_suffix(')'))
                .unwrap_or(word);
            word.trim_matches(['<', '>', '"', '\''])
        })
        .filter(move |link| {
            link.split_once("://").is_some_and(|(scheme, _)| {
                scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http")
            }) && is_message_link(link)
                && seen.insert(*link)
        })
}

impl WorkspaceScreen {
    pub(super) fn render_shared_items(
        &mut self,
        room: &Room,
        narrow: bool,
        width: Pixels,
        palette: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let history = self.current_live_rooms(cx).map(|live| &live.history);
        if history.is_some_and(|history| {
            history.timeline().is_none_or(|timeline| {
                timeline.messages().is_empty() && timeline.has_unavailable_encrypted_events()
            })
        }) {
            return self.render_room_history(narrow, width, palette, window, cx);
        }
        let revision = history.map(|history| history.message_revision());
        if revision.is_none() || revision != self.shared_items.revision {
            self.shared_items.items = Rc::new(SharedItems::collect(self.conversation_messages(cx)));
            self.shared_items.revision = revision;
        }
        let filter = self.shared_items.filter;
        let items = self.shared_items.items.clone();
        let item_count = items.filtered(filter).len();
        let account = self.active_account(cx).cloned();
        let room_id = room.id.clone();
        let list_focus =
            window.use_keyed_state("shared-items-list-focus", cx, |_, cx| cx.focus_handle());
        let list_focus = list_focus.read(cx).clone();
        let filters = [SharedFilter::Files, SharedFilter::Links].map(|choice| {
            let selected = choice == filter;
            Button::new(match choice {
                SharedFilter::Files => "shared-files-filter",
                SharedFilter::Links => "shared-links-filter",
            })
            .compact()
            .label(choice.label())
            .selected(selected)
            .toggled(selected)
            .on_click(cx.listener(move |screen, _, _, cx| {
                if screen.shared_items.filter != choice {
                    screen.shared_items.filter = choice;
                    screen.shared_items.scroll = UniformListScrollHandle::new();
                    cx.notify();
                }
            }))
        });
        div()
            .id("conversation-shared-items")
            .test_support()
            .min_h_0()
            .flex_1()
            .flex()
            .flex_col()
            .px(px(space::LG))
            .pt(px(space::MD))
            .child(
                div()
                    .flex()
                    .gap(px(space::XS))
                    .pb(px(space::SM))
                    .children(filters),
            )
            .child(if item_count == 0 {
                div()
                    .id("shared-items-empty")
                    .test_support()
                    .role(Role::Status)
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(space::SM))
                    .text_color(rgb(palette.text_muted))
                    .child(Icon::new(filter.icon()))
                    .child(filter.empty())
                    .into_any_element()
            } else {
                let scroll = self.shared_items.scroll.clone();
                let base_scroll = scroll.0.borrow().base_handle.clone();
                let list = uniform_list(
                    "shared-item-list",
                    item_count,
                    cx.processor(move |_screen, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|index| {
                                let item = &items.filtered(filter)[index];
                                let event_id = item.event_id.clone();
                                let room_id = room_id.clone();
                                let account = account.clone();
                                BaseButton::new(format!(
                                    "shared-item:{}:{}",
                                    item.event_id, item.occurrence
                                ))
                                .w_full()
                                .h(px(48.))
                                .px(px(space::SM))
                                .flex()
                                .justify_start()
                                .gap(px(space::SM))
                                .rounded(px(radius::SM))
                                .border_1()
                                .border_color(rgb(palette.surface))
                                .text_color(rgb(palette.text))
                                .hover(|row| row.bg(rgb(palette.surface_hover)))
                                .focus_visible(|row| row.border_color(rgb(palette.focus)))
                                .accessibility_label(format!(
                                    "{} · {} · Open message",
                                    item.label, item.byline
                                ))
                                .child(
                                    Icon::new(filter.icon())
                                        .small()
                                        .text_color(rgb(palette.text_muted)),
                                )
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .items_start()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .w_full()
                                                .truncate()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(item.label.clone()),
                                        )
                                        .child(
                                            div()
                                                .w_full()
                                                .truncate()
                                                .text_size(px(typography::META))
                                                .text_color(rgb(palette.text_muted))
                                                .child(item.byline.clone()),
                                        ),
                                )
                                .child(
                                    Icon::new(IconName::ChevronRight)
                                        .small()
                                        .text_color(rgb(palette.text_muted)),
                                )
                                .on_click(cx.listener(
                                    move |screen, _, window, cx| {
                                        if screen.is_selected_conversation(
                                            account.as_ref(),
                                            &room_id,
                                            cx,
                                        ) && screen.conversation_messages(cx).iter().any(
                                            |message| {
                                                message.id == event_id && !message.is_redacted()
                                            },
                                        ) {
                                            screen.reveal_message(event_id.clone(), window, cx);
                                        }
                                    },
                                ))
                            })
                            .collect()
                    }),
                )
                .track_scroll(&scroll)
                .min_h_0()
                .flex_1();
                div()
                    .id("shared-items-keyboard")
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .flex_1()
                    .track_focus(&list_focus)
                    .tab_stop(true)
                    .aria_label(filter.label())
                    .border_1()
                    .border_color(rgb(palette.surface))
                    .focus_visible(|style| style.border_color(rgb(palette.focus)))
                    .on_key_down(move |event, window, cx| {
                        let mut offset = base_scroll.offset();
                        let Some(y) = super::page_offset(
                            &event.keystroke.key,
                            offset.y,
                            base_scroll.bounds().size.height,
                            base_scroll.max_offset().y,
                        ) else {
                            return;
                        };
                        offset.y = y;
                        base_scroll.set_offset(offset);
                        list_focus.focus(window, cx);
                        window.prevent_default();
                        cx.stop_propagation();
                        window.refresh();
                    })
                    .child(list)
                    .into_any_element()
            })
            .children(self.has_earlier_history_control(cx).then(|| {
                self.render_earlier_history(
                    palette,
                    cx.weak_entity(),
                    EarlierHistorySurface::SharedItems,
                    None,
                    cx,
                )
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_standalone_web_urls_once_and_rejects_other_schemes_and_userinfo() {
        let text = "Read (https://example.test/wiki/Topic_(A)), then <https://example.test/page>. \
                    Skip https://user@example.test/path, javascript:bad and https://example.test/page.";
        assert_eq!(
            plain_links(text).collect::<Vec<_>>(),
            [
                "https://example.test/wiki/Topic_(A)",
                "https://example.test/page",
            ]
        );
    }
}
