use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};

use gpui_kit::{
    Context, Entity, IntoElement, ObjectFit, Render, RenderImage, Task, Window,
    assets::IconName,
    component::{Icon, Sizable as _},
    div, img,
    prelude::*,
    px,
};
use image::{DynamicImage, Frame, RgbaImage};

use super::GifPicker;
use crate::{design::tokens::radius, raster_image::AttachmentImage};

const ANIMATION_BUDGET: usize = 96 * 1024 * 1024;
const STILL_EDGE: u32 = 96;

/// Presented previews belong to the current query, independent of mounted rows.
#[derive(Default)]
pub(super) struct GridPreviews {
    tiles: HashMap<usize, Entity<GifPreview>>,
    animations: VecDeque<(usize, usize)>,
    animation_bytes: usize,
}

impl GridPreviews {
    fn remember_animation(
        &mut self,
        index: usize,
        image: &RenderImage,
        window: &mut Window,
        cx: &mut Context<GifPicker>,
    ) {
        if image.frame_count() <= 1 {
            return;
        }
        let bytes = image.as_bytes(0).map_or(0, |frame| frame.len()) * image.frame_count();
        // Keep the most recent previews animated. The first frame remains on
        // earlier tiles so revisiting them needs no network request.
        while self.animation_bytes + bytes > ANIMATION_BUDGET {
            let Some((old_index, old_bytes)) = self.animations.pop_front() else {
                break;
            };
            self.animation_bytes -= old_bytes;
            self.tiles[&old_index].update(cx, |tile, cx| tile.freeze(window, cx));
        }
        self.animations.push_back((index, bytes));
        self.animation_bytes += bytes;
    }
}

impl GifPicker {
    pub(super) fn preview_at(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<GifPreview> {
        if let Some(tile) = self.previews.tiles.get(&index) {
            return tile.clone();
        }
        let item = &self.results[index];
        let generation = self.generation;
        let picker = cx.weak_entity();
        let work = (!item.previews.is_empty()).then(|| self.service.preview(item.clone()));
        let tile = cx.new(|cx| {
            cx.on_release_in(window, |tile: &mut GifPreview, window, cx| {
                if let GifPreview::Ready(image) = tile {
                    cx.drop_image(image.clone(), Some(window));
                }
            })
            .detach();
            let Some(work) = work else {
                return GifPreview::Failed;
            };
            let background = cx.background_executor().clone();
            let task = cx.spawn_in(window, async move |tile, cx| {
                let image = match work.await {
                    Ok(bytes) => {
                        background
                            .spawn(async move { AttachmentImage::Thumbnail.decode(&bytes).ok() })
                            .await
                    }
                    Err(_) => None,
                };
                let _ = picker.update_in(cx, |picker, window, cx| {
                    if picker.generation != generation {
                        return;
                    }
                    if let Some(image) = &image {
                        picker.previews.remember_animation(index, image, window, cx);
                    }
                    let _ = tile.update(cx, |tile, cx| {
                        *tile = image.map_or(GifPreview::Failed, GifPreview::Ready);
                        cx.notify();
                    });
                });
            });
            GifPreview::Loading { _task: task }
        });
        self.previews.tiles.insert(index, tile.clone());
        tile
    }
}

pub(super) enum GifPreview {
    Loading { _task: Task<()> },
    Ready(Arc<RenderImage>),
    Failed,
}

impl GifPreview {
    fn freeze(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Self::Ready(animation) = self else { return };
        let size = animation.size(0);
        let Some(still) = animation.as_bytes(0).and_then(|frame| {
            RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, frame.to_vec())
        }) else {
            return;
        };
        // The frame already contains the BGRA channel order GPUI expects.
        let still = DynamicImage::ImageRgba8(still).thumbnail(STILL_EDGE, STILL_EDGE);
        cx.drop_image(animation.clone(), Some(window));
        *self = Self::Ready(Arc::new(RenderImage::new([Frame::new(still.into_rgba8())])));
        cx.notify();
    }
}

impl Render for GifPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let frame = div().size_full();
        match self {
            Self::Ready(image) => frame.child(
                img(image.clone())
                    .id("giphy-preview-image")
                    .size_full()
                    .rounded(px(radius::SM))
                    .object_fit(ObjectFit::Cover),
            ),
            Self::Loading { .. } => frame,
            Self::Failed => frame
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(IconName::Film).small()),
        }
    }
}
