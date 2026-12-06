use gpui_kit::{
    Context, KeyDownEvent, Role, ScrollEvent, ScrollStrategy, TestSupportExt as _, Window,
    component::{ActiveTheme as _, scroll::Scrollbar},
    div,
    prelude::*,
    px, rgb, transparent_black, uniform_list,
};

use super::GifPicker;
use crate::design::tokens::{color, dimension, radius, space};

impl GifPicker {
    pub(super) fn grid(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let columns = if window.viewport_size().width < px(dimension::GIF_PICKER_WIDTH) {
            2
        } else {
            3
        };
        let rows = self.results.len().div_ceil(columns);
        let row_height = px(dimension::GIF_ROW_HEIGHT);
        let visible_height = (row_height * rows as f32)
            .min(px(dimension::GIF_GRID_HEIGHT))
            .min(window.viewport_size().height * 0.42);
        div()
            .id("gif-results-grid")
            .test_support()
            .role(Role::Group)
            .aria_label("GIF results")
            .track_focus(&self.grid_focus)
            .relative()
            .on_key_down(
                cx.listener(move |picker, event: &KeyDownEvent, window, cx| {
                    if !picker.grid_focus.contains_focused(window, cx) || picker.download.is_some()
                    {
                        return;
                    }
                    let current = picker.selected.unwrap_or_default();
                    let last = picker.results.len().saturating_sub(1);
                    let index = match event.keystroke.key.as_str() {
                        "left" => current.saturating_sub(1),
                        "right" => (current + 1).min(last),
                        "up" => current.saturating_sub(columns),
                        "down" => (current + columns).min(last),
                        "home" => 0,
                        "end" => last,
                        "enter" | "space" => {
                            if let Some(index) = picker.selected {
                                picker.attach(index, window, cx);
                            }
                            window.prevent_default();
                            cx.stop_propagation();
                            return;
                        }
                        _ => return,
                    };
                    window.prevent_default();
                    cx.stop_propagation();
                    picker.selected = Some(index);
                    picker
                        .scroll
                        .scroll_to_item(index / columns, ScrollStrategy::Nearest);
                    if index / columns == last / columns && index >= current {
                        picker.load_more(window, cx);
                    }
                    cx.notify();
                }),
            )
            .on_scroll(cx.listener(|picker, event: &ScrollEvent, window, cx| {
                if event.delta.pixel_delta(px(dimension::GIF_ROW_HEIGHT)).y < px(0.) {
                    picker.defer_page_at_grid_end(window, cx);
                }
            }))
            .child(
                uniform_list(
                    "gif-grid-rows",
                    rows,
                    cx.processor(move |picker, range: std::ops::Range<usize>, window, cx| {
                        // The virtual rows also detect reaching the end through a scrollbar.
                        if range.end == rows
                            && picker.scroll.is_scrolled_to_end() == Some(true)
                            && picker.next_offset.is_some()
                        {
                            picker.defer_page_at_grid_end(window, cx);
                        }
                        range
                            .map(|row| picker.grid_row(row, columns, window, cx))
                            .collect()
                    }),
                )
                .h(visible_height)
                .track_scroll(&self.scroll),
            )
            .child(Scrollbar::vertical(&self.scroll).viewport_from_layout())
    }

    fn defer_page_at_grid_end(&self, window: &mut Window, cx: &mut Context<Self>) {
        let generation = self.generation;
        let picker = cx.weak_entity();
        window.defer(cx, move |window, cx| {
            let _ = picker.update(cx, |picker, cx| {
                // The scroll offset is final after the wheel or scrollbar handler.
                if picker.generation == generation
                    && picker.scroll.is_scrolled_to_end() != Some(false)
                {
                    picker.load_more(window, cx);
                }
            });
        });
    }

    fn grid_row(
        &mut self,
        row: usize,
        columns: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let focused = self.grid_focus.contains_focused(window, cx);
        div()
            .h(px(dimension::GIF_ROW_HEIGHT))
            .w_full()
            .flex()
            .gap(px(space::SM))
            .pb(px(space::SM))
            .children((row * columns..(row + 1) * columns).map(|index| {
                let cell = div().flex_1().min_w_0();
                let Some(gif) = self.results.get(index) else {
                    return cell;
                };
                let selected = self.selected == Some(index);
                let label = gif.credit.as_ref().map_or_else(
                    || gif.title.clone(),
                    |artist| format!("{} by {artist}", gif.title),
                );
                let preview = self.preview_at(index, window, cx);
                cell.child(
                    gpui_kit::base::Button::new(("gif-result", index))
                        .accessibility_label(label)
                        .selected(selected)
                        .focusable(false)
                        .size_full()
                        .rounded(px(radius::SM))
                        .border_2()
                        .border_color(if selected {
                            rgb(if focused {
                                palette.focus
                            } else {
                                palette.accent
                            })
                            .into()
                        } else {
                            transparent_black()
                        })
                        .bg(rgb(palette.surface_subtle))
                        .hover(|style| style.border_color(rgb(palette.accent)))
                        .overflow_hidden()
                        .on_click(cx.listener(move |picker, _, window, cx| {
                            picker.selected = Some(index);
                            picker.grid_focus.focus(window, cx);
                            cx.notify();
                        }))
                        .child(preview),
                )
            }))
    }
}
