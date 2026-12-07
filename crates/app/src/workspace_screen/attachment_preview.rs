use std::sync::Arc;

use gpui_kit::{
    BackgroundExecutor, Context, IntoElement, ObjectFit, Render, RenderImage, Role, Subscription,
    Task, TestSupportExt as _, WeakEntity, Window,
    component::{
        ActiveTheme as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
    },
    div, img,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{AttachmentKind, DownloadAttachmentFuture};

use super::{
    WorkspaceScreen, attachment_download::download_error, message_actions::MessageActionTarget,
};
use crate::{
    design::tokens::{color, dimension, space, typography},
    raster_image::{AttachmentImage, RasterImageError},
};

struct AttachmentPreview {
    workspace: WeakEntity<WorkspaceScreen>,
    target: MessageActionTarget,
    filename: String,
    phase: PreviewPhase,
    scope: Option<Subscription>,
}

enum PreviewPhase {
    Loading { _task: Task<()> },
    Ready(Arc<RenderImage>),
    Failed(&'static str),
    Closed,
}

impl WorkspaceScreen {
    pub(super) fn open_attachment_preview(
        &self,
        target: MessageActionTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(file) = target.current_attachment(self, cx) else {
            return;
        };
        if file.kind() != AttachmentKind::Image {
            return;
        }
        let Some(live) = self.current_live_rooms(cx) else {
            return;
        };
        let filename = file.name().to_owned();
        let result = live.source.download_attachment(
            target.account.clone(),
            target.room_id.clone(),
            target.message_id.clone(),
        );
        let background = cx.background_executor().clone();
        let workspace = cx.entity();
        let form = cx.new(|cx: &mut Context<AttachmentPreview>| {
            let scope = cx.observe_in(&workspace, window, |preview, workspace, window, cx| {
                if preview.scope.is_some()
                    && preview
                        .target
                        .current_attachment(workspace.read(cx), cx)
                        .is_none()
                {
                    preview.clear(window, cx);
                    window.close_dialog(cx);
                }
            });
            let task = cx.spawn_in(window, async move |form, cx| {
                let result =
                    load_attachment_raster(result, background, AttachmentImage::Preview).await;
                let _ = form.update_in(cx, |preview, _, cx| {
                    if preview.scope.is_none()
                        || preview.workspace.upgrade().is_none_or(|workspace| {
                            preview
                                .target
                                .current_attachment(workspace.read(cx), cx)
                                .is_none()
                        })
                    {
                        return;
                    }
                    preview.phase = result.map_or_else(PreviewPhase::Failed, PreviewPhase::Ready);
                    cx.notify();
                });
            });
            AttachmentPreview {
                workspace: workspace.downgrade(),
                target,
                filename,
                phase: PreviewPhase::Loading { _task: task },
                scope: Some(scope),
            }
        });
        window.open_dialog(cx, move |dialog, window, cx| {
            let preview = form.read(cx);
            let title = preview.filename.clone();
            let open = !matches!(preview.phase, PreviewPhase::Closed);
            let closing = form.clone();
            let saving = form.clone();
            let dismissing = form.clone();
            let palette = color::for_dark_mode(cx.theme().is_dark());
            let dialog = dialog
                .title(title)
                .width(px(dimension::IMAGE_PREVIEW_WIDTH))
                .max_w(window.viewport_size().width - px(space::XL))
                .p(px(space::LG))
                .on_ok(|_, _, _| false)
                .on_close(move |_, window, cx| {
                    closing.update(cx, |preview, cx| preview.clear(window, cx));
                })
                .child(form.clone());
            if !open {
                return dialog;
            }
            dialog.footer(
                div()
                    .id("attachment-preview-actions")
                    .test_support()
                    .role(Role::Group)
                    .aria_label("Image actions")
                    .flex()
                    .justify_end()
                    .gap(px(space::SM))
                    .pt(px(space::SM))
                    .border_t_1()
                    .border_color(rgb(palette.border))
                    .bg(rgb(palette.surface))
                    .child(
                        Button::new("save-previewed-attachment")
                            .secondary()
                            .bg(rgb(palette.surface_subtle))
                            .label("Save image")
                            .on_click(move |_, window, cx| {
                                saving.update(cx, |preview, cx| preview.save(window, cx));
                            }),
                    )
                    .child(
                        Button::new("close-attachment-preview")
                            .primary()
                            .label("Close")
                            .on_click(move |_, window, cx| {
                                dismissing.update(cx, |preview, cx| preview.clear(window, cx));
                                window.close_dialog(cx);
                            }),
                    ),
            )
        });
    }
}

pub(super) async fn load_attachment_raster(
    download: DownloadAttachmentFuture,
    background: BackgroundExecutor,
    presentation: AttachmentImage,
) -> Result<Arc<RenderImage>, &'static str> {
    let bytes = download.await.map_err(download_error)?;
    background
        .spawn(async move { presentation.decode(&bytes).map_err(preview_image_error) })
        .await
}

fn preview_image_error(error: RasterImageError) -> &'static str {
    match error {
        RasterImageError::Unreadable => "The image could not be read.",
        RasterImageError::Unsupported => {
            "Preview supports PNG, JPEG, WebP and GIF. You can still save the file."
        }
        RasterImageError::TooLarge => {
            "This image is too large to preview. You can still save the file."
        }
        RasterImageError::Invalid => {
            "This image could not be decoded. You can still save the file."
        }
    }
}

impl AttachmentPreview {
    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = self.workspace.clone();
        let target = self.target.clone();
        self.clear(window, cx);
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| {
            let _ = workspace.update(cx, |screen, cx| {
                screen.save_message_attachment(target, window, cx);
            });
        });
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Remove the scope observer before closing the dialog can notify it.
        self.scope = None;
        if let PreviewPhase::Ready(image) = std::mem::replace(&mut self.phase, PreviewPhase::Closed)
        {
            cx.drop_image(image, Some(window));
        }
    }
}

impl Render for AttachmentPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        match &self.phase {
            PreviewPhase::Ready(image) => {
                let viewport = window.viewport_size();
                let source = image.size(0);
                let width = (px(dimension::IMAGE_PREVIEW_WIDTH)
                    .min(viewport.width - px(space::XL))
                    - px(2. * space::LG))
                .max(px(0.));
                let height = (width * (source.height.0 as f32 / source.width.0 as f32))
                    .min(viewport.height * 0.6)
                    .min(px(dimension::IMAGE_PREVIEW_HEIGHT));
                div()
                    .id("attachment-image-preview")
                    .test_support()
                    .role(Role::Image)
                    .aria_label(format!("Preview of {}", self.filename))
                    .w_full()
                    .flex_shrink_0()
                    .h(height)
                    .child(
                        img(image.clone())
                            .id("attachment-preview-raster")
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    )
                    .into_any_element()
            }
            PreviewPhase::Loading { .. } | PreviewPhase::Failed(_) => {
                let state = match self.phase {
                    PreviewPhase::Failed(error) => error,
                    _ => "Loading image…",
                };
                div()
                    .id("attachment-image-preview-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(state)
                    .text_size(px(typography::BODY))
                    .text_color(rgb(palette.text_muted))
                    .py(px(space::MD))
                    .child(state)
                    .into_any_element()
            }
            PreviewPhase::Closed => div().into_any_element(),
        }
    }
}
