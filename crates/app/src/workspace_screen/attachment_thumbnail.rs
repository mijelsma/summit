use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    App, IntoElement, RenderImage, RenderOnce, SharedString, Task, Window,
    component::button::Button, prelude::*,
};
use matrix_workspace_core::RoomAccess;

use super::{attachment_preview::load_attachment_raster, message_actions::MessageActionTarget};
use crate::{
    design::{
        components::{ImageThumbnailContent, image_thumbnail_frame},
        tokens::color::Palette,
    },
    raster_image::AttachmentImage,
};

// Do not automatically download full-size originals whose transfer cost is
// unknown or large. They still have the same explicit preview and save actions.
pub(super) const AUTO_THUMBNAIL_FILE_LIMIT: u64 = 4 * 1024 * 1024;

#[derive(IntoElement)]
pub(super) struct AttachmentThumbnail {
    pub(super) target: MessageActionTarget,
    pub(super) source: Rc<dyn RoomAccess>,
    pub(super) filename: String,
    pub(super) palette: Palette,
    pub(super) trigger: Button,
}

enum Thumbnail {
    Loading { _task: Task<()> },
    Ready(Arc<RenderImage>),
    Failed(&'static str),
}

impl RenderOnce for AttachmentThumbnail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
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
        let state = window.use_keyed_state(key, cx, move |window, cx| {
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
                let result =
                    load_attachment_raster(download, background, AttachmentImage::Thumbnail).await;
                let _ = thumbnail.update_in(cx, |thumbnail, _, cx| {
                    *thumbnail = result.map_or_else(Thumbnail::Failed, Thumbnail::Ready);
                    cx.notify();
                });
            });
            Thumbnail::Loading { _task: task }
        });
        let content = match state.read(cx) {
            Thumbnail::Loading { .. } => ImageThumbnailContent::Status("Loading image…"),
            Thumbnail::Ready(image) => ImageThumbnailContent::Ready(image.clone()),
            Thumbnail::Failed(error) => ImageThumbnailContent::Status(error),
        };
        self.trigger
            .child(image_thumbnail_frame(content, self.filename, self.palette))
    }
}
