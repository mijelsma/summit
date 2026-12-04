use gpui_kit::{
    App, Entity, Focusable as _, IntoElement, KeyDownEvent, Role, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        input::TextareaState,
    },
    div,
    prelude::*,
    px, rgb,
};

use super::composer_format::ComposerFormat;
use crate::design::tokens::{color::Palette, dimension, space};

struct Tool {
    format: ComposerFormat,
    id: &'static str,
    label: &'static str,
    icon: IconName,
    shortcut: Option<(&'static str, bool)>,
}

use ComposerFormat::{Bold, Bullets, Code, CodeBlock, Italic, Link, Numbered, Quote, Strike};

const GROUPS: &[&[Tool]] = &[
    &[
        Tool {
            format: Bold,
            id: "composer-bold",
            label: "Bold",
            icon: IconName::Bold,
            shortcut: Some(("b", false)),
        },
        Tool {
            format: Italic,
            id: "composer-italic",
            label: "Italic",
            icon: IconName::Italic,
            shortcut: Some(("i", false)),
        },
        Tool {
            format: Strike,
            id: "composer-strike",
            label: "Strikethrough",
            icon: IconName::Strikethrough,
            shortcut: Some(("x", true)),
        },
    ],
    &[
        Tool {
            format: Link,
            id: "composer-link",
            label: "Insert link",
            icon: IconName::Link2,
            // The unshifted shortcut belongs to the conversation finder.
            shortcut: Some(("k", true)),
        },
        Tool {
            format: Bullets,
            id: "composer-bullets",
            label: "Bulleted list",
            icon: IconName::List,
            shortcut: None,
        },
        Tool {
            format: Numbered,
            id: "composer-numbered",
            label: "Numbered list",
            icon: IconName::ListOrdered,
            shortcut: None,
        },
        Tool {
            format: Quote,
            id: "composer-quote",
            label: "Block quote",
            icon: IconName::Quote,
            shortcut: None,
        },
    ],
    &[
        Tool {
            format: Code,
            id: "composer-code",
            label: "Inline code",
            icon: IconName::Code,
            shortcut: None,
        },
        Tool {
            format: CodeBlock,
            id: "composer-code-block",
            label: "Code block",
            icon: IconName::SquareCode,
            shortcut: None,
        },
    ],
];

pub(super) fn composer_toolbar(
    editor: &Entity<TextareaState>,
    palette: Palette,
) -> impl IntoElement {
    div()
        .id("composer-formatting")
        .test_support()
        .role(Role::Group)
        .aria_label("Message formatting")
        .flex()
        .flex_wrap()
        .gap(px(space::XS))
        .px(px(space::SM))
        .py(px(space::XS))
        .bg(rgb(palette.surface_subtle))
        .border_b_1()
        .border_color(rgb(palette.border))
        .children(GROUPS.iter().map(|tools| {
            div()
                .flex()
                .flex_shrink_0()
                .children(tools.iter().map(|tool| {
                    let editor = editor.clone();
                    let format = tool.format;
                    Button::new(tool.id)
                        .ghost()
                        .compact()
                        .w(px(dimension::COMPOSER_TOOL))
                        .h(px(dimension::COMPOSER_TOOL))
                        .icon(Icon::from(tool.icon).with_size(px(dimension::COMPOSER_TOOL_ICON)))
                        .accessibility_label(tool.label)
                        .tooltip(tool.tooltip())
                        .on_click(move |_, window, cx| {
                            editor.update(cx, |editor, cx| {
                                apply_format(editor, format, window, cx);
                            });
                        })
                }))
        }))
}

impl Tool {
    fn tooltip(&self) -> String {
        let Some((key, shift)) = self.shortcut else {
            return self.label.into();
        };
        let modifier = if cfg!(target_os = "macos") {
            "⌘"
        } else if cfg!(target_family = "wasm") {
            "Ctrl/⌘+"
        } else {
            "Ctrl+"
        };
        let shift = if shift { "Shift+" } else { "" };
        format!(
            "{} ({modifier}{shift}{})",
            self.label,
            key.to_ascii_uppercase()
        )
    }
}

pub(super) fn format_shortcut(
    editor: &Entity<TextareaState>,
    event: &KeyDownEvent,
    window: &mut Window,
    cx: &mut App,
) {
    let modifiers = event.keystroke.modifiers;
    if !modifiers.secondary(cx)
        || modifiers.number_of_modifiers() != 1 + u8::from(modifiers.shift)
        || event.prefer_character_input
        || !editor.read(cx).focus_handle(cx).is_focused(window)
    {
        return;
    }
    let Some(tool) = GROUPS
        .iter()
        .flat_map(|group| group.iter())
        .find(|tool| tool.shortcut == Some((event.keystroke.key.as_str(), modifiers.shift)))
    else {
        return;
    };
    if !event.is_held {
        editor.update(cx, |editor, cx| {
            apply_format(editor, tool.format, window, cx);
        });
    }
    window.prevent_default();
    cx.stop_propagation();
}

fn apply_format(
    editor: &mut TextareaState,
    format: ComposerFormat,
    window: &mut Window,
    cx: &mut gpui_kit::Context<TextareaState>,
) {
    if editor.is_composing() || !editor.is_editable() {
        return;
    }
    let edit = format.edit(editor.value().as_ref(), editor.selected_range());
    // Replace exactly once with the editor's atomic, undoable edit API. This
    // emits the same draft change as typing without replacing the editor state.
    editor.set_selected_range(edit.range, cx);
    editor.replace(edit.text, window, cx);
    editor.set_selected_range(edit.selection, cx);
    editor.focus_handle(cx).focus(window, cx);
}
