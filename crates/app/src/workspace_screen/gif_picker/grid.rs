use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    App, Context, IntoElement, KeyDownEvent, ObjectFit, RenderImage, RenderOnce, Role, ScrollEvent,
    ScrollStrategy, SharedString, Task, TestSupportExt as _, Window,
    assets::IconName,
    component::{ActiveTheme as _, Icon, Sizable as _, scroll::Scrollbar},
    div, img,
    prelude::*,
    px, rgb, transparent_black, uniform_list,
};
use matrix_workspace_core::{GifIntegration, GifResult};

use super::GifPicker;
use crate::{
    design::tokens::{color, dimension, radius, space},
    raster_image::AttachmentImage,
};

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
        let generation = self.generation;
        div()
            .id("gif-results-grid")
            .test_support()
            .role(Role::Group)
            .aria_label("GIF results")
            .track_focus(&self.grid_focus)
            .tab_stop(true)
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
            .on_scroll(cx.listener(move |_, event: &ScrollEvent, window, cx| {
                if event.delta.pixel_delta(px(dimension::GIF_ROW_HEIGHT)).y >= px(0.) {
                    return;
                }
                let picker = cx.weak_entity();
                window.defer(cx, move |window, cx| {
                    let _ = picker.update(cx, |picker, cx| {
                        if picker.generation == generation
                            && picker.scroll.is_scrolled_to_end() != Some(false)
                        {
                            picker.load_more(window, cx);
                        }
                    });
                });
            }))
            .child(
                uniform_list(
                    "gif-grid-rows",
                    rows,
                    cx.processor(move |picker, range: std::ops::Range<usize>, window, cx| {
                        // The virtual rows also detect reaching the end through a scrollbar.
                        if range.end == rows
                            && picker.scroll.is_scrolled_to_end() == Some(true)
                            && picker
                                .displayed
                                .as_ref()
                                .is_some_and(|(_, next)| next.is_some())
                        {
                            let view = cx.weak_entity();
                            window.defer(cx, move |window, cx| {
                                let _ = view.update(cx, |picker, cx| {
                                    if picker.generation == generation
                                        && picker.scroll.is_scrolled_to_end() == Some(true)
                                    {
                                        picker.load_more(window, cx);
                                    }
                                });
                            });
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

    fn grid_row(
        &self,
        row: usize,
        columns: usize,
        window: &Window,
        cx: &Context<Self>,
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
                        .child(GifPreview {
                            key: format!(
                                "giphy-preview-{}-{}-{index}",
                                cx.entity_id(),
                                self.generation
                            )
                            .into(),
                            item: gif.clone(),
                            service: self.service.clone(),
                        }),
                )
            }))
    }
}

#[derive(IntoElement)]
struct GifPreview {
    key: SharedString,
    item: GifResult,
    service: Rc<dyn GifIntegration>,
}

enum Preview {
    Loading { _task: Task<()> },
    Ready(Arc<RenderImage>),
    Failed,
}

impl RenderOnce for GifPreview {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let image_id = self.key.clone();
        let state = window.use_keyed_state(self.key, cx, move |window, cx| {
            cx.on_release_in(window, |preview, window, cx| {
                if let Preview::Ready(image) = preview {
                    cx.drop_image(image.clone(), Some(window));
                }
            })
            .detach();
            if self.item.preview.is_none() {
                return Preview::Failed;
            }
            let work = self.service.preview(self.item);
            let background = cx.background_executor().clone();
            let task = cx.spawn_in(window, async move |preview, cx| {
                let image = match work.await {
                    Ok(bytes) => {
                        background
                            .spawn(async move { AttachmentImage::Thumbnail.decode(&bytes).ok() })
                            .await
                    }
                    Err(_) => None,
                };
                let _ = preview.update_in(cx, |preview, _, cx| {
                    *preview = image.map_or(Preview::Failed, Preview::Ready);
                    cx.notify();
                });
            });
            Preview::Loading { _task: task }
        });
        let frame = div().size_full();
        match state.read(cx) {
            Preview::Ready(image) => frame.child(
                img(image.clone())
                    .id(image_id)
                    .size_full()
                    .rounded(px(radius::SM))
                    .object_fit(ObjectFit::Cover),
            ),
            Preview::Loading { .. } => frame,
            Preview::Failed => frame
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(IconName::Film).small()),
        }
    }
}
