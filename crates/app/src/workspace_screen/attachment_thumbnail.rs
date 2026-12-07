use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    App, IntoElement, RenderImage, RenderOnce, Role, SharedString, Task, TestSupportExt as _,
    Window, component::button::Button, div, prelude::*, px,
};
use matrix_workspace_core::{AttachmentInfo, RoomAccess};

use super::{attachment_preview::load_attachment_raster, message_actions::MessageActionTarget};
use crate::{
    design::{
        components::{ImageThumbnailContent, attachment_card, image_thumbnail_frame},
        tokens::{color::Palette, dimension, space},
    },
    raster_image::AttachmentImage,
};

// Do not automatically download full-size originals whose transfer cost is
// unknown or large. They still have the same explicit preview and save actions.
const AUTO_THUMBNAIL_FILE_LIMIT: u64 = 4 * 1024 * 1024;

#[derive(IntoElement)]
pub(super) struct AttachmentThumbnail {
    pub(super) target: MessageActionTarget,
    pub(super) source: Rc<dyn RoomAccess>,
    pub(super) file: AttachmentInfo,
    pub(super) palette: Palette,
    pub(super) trigger: Button,
    pub(super) save: Button,
}

enum Thumbnail {
    Loading { _task: Task<()> },
    Ready(Arc<RenderImage>),
    Failed(&'static str),
}

impl RenderOnce for AttachmentThumbnail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self
            .file
            .size()
            .filter(|&bytes| bytes <= AUTO_THUMBNAIL_FILE_LIMIT)
            .map(|_| {
                let key = SharedString::from(format!(
                    "thumbnail-{}-{}-{}-{}",
                    self.target.account.homeserver(),
                    self.target.account.user_id(),
                    self.target.room_id,
                    self.target.message_id,
                ));
                // A virtual row owns its in-memory thumbnail while mounted. A scroll
                // out of view, redaction or account switch releases the keyed state
                // and cancels pending work; nothing is written to a plaintext cache.
                window.use_keyed_state(key, cx, move |window, cx| {
                    cx.on_release_in(window, |thumbnail, window, cx| {
                        if let Thumbnail::Ready(image) = thumbnail {
                            cx.drop_image(image.clone(), Some(window));
                        }
                    })
                    .detach();
                    let download = self.source.download_attachment(
                        self.target.account,
                        self.target.room_id,
                        self.target.message_id,
                    );
                    let background = cx.background_executor().clone();
                    let task = cx.spawn_in(window, async move |thumbnail, cx| {
                        let result = load_attachment_raster(
                            download,
                            background,
                            AttachmentImage::Thumbnail,
                        )
                        .await;
                        let _ = thumbnail.update_in(cx, |thumbnail, _, cx| {
                            *thumbnail = result.map_or_else(Thumbnail::Failed, Thumbnail::Ready);
                            cx.notify();
                        });
                    });
                    Thumbnail::Loading { _task: task }
                })
            });
        let content = match state.as_ref().map(|state| state.read(cx)) {
            Some(Thumbnail::Loading { .. }) => ImageThumbnailContent::Status("Loading image…"),
            Some(Thumbnail::Ready(image)) => ImageThumbnailContent::Ready(image.clone()),
            Some(Thumbnail::Failed(error)) => ImageThumbnailContent::Status(error),
            None => ImageThumbnailContent::Status("Open image to preview"),
        };
        let fallback = !matches!(content, ImageThumbnailContent::Ready(_));
        let height = dimension::IMAGE_THUMBNAIL_HEIGHT;
        // Reserve the same row height throughout the async decode. The fallback
        // controls fit inside the footprint that the ready image will fill.
        let preview_height = if fallback {
            height - dimension::ATTACHMENT_CARD_HEIGHT - space::XS
        } else {
            height
        };
        div()
            .id("inline-image-attachment")
            .test_support()
            .role(Role::Group)
            .aria_label(format!("Image attachment {}", self.file.name()))
            .h(px(height))
            .flex()
            .items_start()
            .gap(px(space::XS))
            .min_w(px(0.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .max_w(px(dimension::IMAGE_THUMBNAIL_WIDTH))
                    .gap(px(space::XS))
                    .child(
                        self.trigger
                            .h(px(preview_height))
                            .child(image_thumbnail_frame(
                                content,
                                self.file.name().to_owned(),
                                self.palette,
                            )),
                    )
                    .children(fallback.then(|| attachment_card(&self.file, self.palette))),
            )
            .child(self.save)
    }
}
