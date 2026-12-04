use std::{io::Cursor, rc::Rc, sync::Arc};

use gpui_kit::{
    App, Context, Entity, IntoElement, Render, RenderImage, Role, Subscription, Task,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme as _, Disableable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::*,
    px, rgb,
};
use image::ImageFormat;
use matrix_workspace_core::{
    AccountProfile, AuthenticatedAccount, PROFILE_PICTURE_EDGE, PROFILE_PICTURE_FILE_LIMIT,
    ProfileError, ProfilePictureEdit, WorkspaceThumbnail,
};

use super::{WorkspaceConnection, account_picture::AccountPicturePreview};
use crate::{
    design::{
        components::{AvatarStyle, avatar},
        tokens::{color, space, typography},
    },
    local_file_picker::{PickerError, pick_local_file},
    raster_image::{
        PREVIEW_DIMENSION_LIMIT, RasterImageError, decode_raster, render_raster,
        workspace_thumbnail,
    },
};

enum PictureChange {
    Remove,
    Replace {
        png: Vec<u8>,
        preview: Arc<RenderImage>,
        thumbnail: Option<WorkspaceThumbnail>,
    },
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum PictureWork {
    Choose,
    Save,
}

struct PendingPictureWork {
    work: PictureWork,
    _task: Task<()>,
}

struct ProfilePictureDialog {
    account: AuthenticatedAccount,
    service: Rc<dyn AccountProfile>,
    connection: Entity<WorkspaceConnection>,
    change: Option<PictureChange>,
    pending: Option<PendingPictureWork>,
    error: Option<&'static str>,
    account_updates: Option<Subscription>,
}

impl WorkspaceConnection {
    pub(super) fn open_profile_picture(&self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(account), Some(service)) =
            (self.managed_account().cloned(), self.profile.clone())
        else {
            return;
        };
        let connection = cx.entity();
        let form =
            cx.new(|cx| ProfilePictureDialog::new(account, service, &connection, window, cx));
        window.open_dialog(cx, move |dialog, window, _| {
            let cancelling = form.clone();
            let closing = form.clone();
            dialog
                .title("Profile picture")
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_cancel(move |_, _, cx| !cancelling.read(cx).saving())
                .on_close(move |_, window, cx| {
                    closing.update(cx, |form, cx| form.clear(window, cx))
                })
                .child(form.clone())
        });
    }
}

impl ProfilePictureDialog {
    fn new(
        account: AuthenticatedAccount,
        service: Rc<dyn AccountProfile>,
        connection: &Entity<WorkspaceConnection>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let account_updates = cx.observe_in(connection, window, |form, connection, window, cx| {
            if form.account_updates.is_none() {
                return;
            }
            if connection.read(cx).managed_account() != Some(&form.account) {
                form.clear(window, cx);
                window.close_dialog(cx);
            } else {
                cx.notify();
            }
        });
        Self {
            account,
            service,
            connection: connection.clone(),
            change: None,
            pending: None,
            error: None,
            account_updates: Some(account_updates),
        }
    }

    fn saved<'a>(&self, cx: &'a App) -> &'a AccountPicturePreview {
        self.connection
            .read(cx)
            .account_picture(&self.account)
            .unwrap_or(&AccountPicturePreview::Loading)
    }

    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() || !self.saved_is_known(cx) {
            return;
        }
        self.error = None;
        let selection = pick_local_file("Choose a profile picture", PROFILE_PICTURE_FILE_LIMIT, cx);
        let background = cx.background_executor().clone();
        let task = cx.spawn_in(window, async move |form, cx| {
            let result = match selection.await {
                Ok(Some(file)) => background
                    .spawn(async move { prepare_picture(&file.bytes) })
                    .await
                    .map(Some),
                Ok(None) => Ok(None),
                Err(PickerError::Unreadable) => Err("This file could not be opened."),
                Err(PickerError::TooLarge) => Err("Choose an image up to 5 MiB."),
            };
            let _ = form.update_in(cx, |form, window, cx| {
                form.pending = None;
                match result {
                    Ok(Some(change)) => form.set_change(Some(change), window, cx),
                    Ok(None) => {}
                    Err(error) => form.error = Some(error),
                }
                cx.notify();
            });
        });
        self.pending = Some(PendingPictureWork {
            work: PictureWork::Choose,
            _task: task,
        });
        cx.notify();
    }

    fn remove(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() || !self.saved_is_known(cx) {
            return;
        }
        let change = matches!(
            self.saved(cx),
            AccountPicturePreview::Image(_) | AccountPicturePreview::Unpreviewable
        )
        .then_some(PictureChange::Remove);
        self.set_change(change, window, cx);
        self.error = None;
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        let Some(change) = &self.change else {
            return;
        };
        let (edit, thumbnail) = match change {
            PictureChange::Remove => (ProfilePictureEdit::Clear, None),
            PictureChange::Replace { png, thumbnail, .. } => (
                ProfilePictureEdit::ReplacePng(png.clone()),
                thumbnail.clone(),
            ),
        };
        self.error = None;
        let operation = self
            .service
            .save_profile_picture(self.account.clone(), edit);
        let task = cx.spawn_in(window, async move |form, cx| {
            let result = async {
                // Invalidate the saved photo first. A failed local delete must
                // leave the Matrix profile editable without restoring stale artwork.
                if let Some(write) = &operation.thumbnail {
                    write(None)
                        .await
                        .map_err(|_| "Couldn’t clear the saved workspace photo. Try again.")?;
                }
                operation.request.await.map_err(|error| {
                    picture_error(
                        error,
                        "Couldn’t save your picture. Your change is still here.",
                    )
                })?;
                if let (Some(write), Some(thumbnail)) = (operation.thumbnail, thumbnail) {
                    let _ = write(Some(thumbnail)).await;
                }
                Ok::<_, &'static str>(())
            }
            .await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.pending = None;
                if let Err(error) = result {
                    form.error = Some(error);
                    cx.notify();
                } else {
                    // Transfer the saved raster to the account; the editor only
                    // releases images that it still owns when it closes.
                    let preview = match form.change.take() {
                        Some(PictureChange::Replace { preview, .. }) => {
                            AccountPicturePreview::Image(preview)
                        }
                        _ => AccountPicturePreview::Unset,
                    };
                    form.connection.update(cx, |connection, cx| {
                        connection.set_account_picture(&form.account, preview, Some(window), cx);
                    });
                    form.clear(window, cx);
                    window.close_dialog(cx);
                }
            });
        });
        self.pending = Some(PendingPictureWork {
            work: PictureWork::Save,
            _task: task,
        });
        cx.notify();
    }

    fn saved_is_known(&self, cx: &App) -> bool {
        matches!(
            self.saved(cx),
            AccountPicturePreview::Unset
                | AccountPicturePreview::Unpreviewable
                | AccountPicturePreview::Image(_)
        )
    }

    fn saving(&self) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|pending| pending.work == PictureWork::Save)
    }

    fn set_change(
        &mut self,
        change: Option<PictureChange>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(PictureChange::Replace { preview, .. }) =
            std::mem::replace(&mut self.change, change)
        {
            cx.drop_image(preview, Some(window));
        }
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.account_updates = None;
        self.pending = None;
        self.set_change(None, window, cx);
    }

    fn preview(&self, saved: &AccountPicturePreview) -> Option<Arc<RenderImage>> {
        match (&self.change, saved) {
            (Some(PictureChange::Replace { preview, .. }), _)
            | (None, AccountPicturePreview::Image(preview)) => Some(preview.clone()),
            _ => None,
        }
    }
}

impl Render for ProfilePictureDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let saved = self.saved(cx);
        let editable = self.saved_is_known(cx) && self.pending.is_none();
        let preview = self.preview(saved);
        let can_remove = !matches!(self.change, Some(PictureChange::Remove))
            && (preview.is_some() || matches!(saved, AccountPicturePreview::Unpreviewable));
        let load_failed = if let AccountPicturePreview::Failed(error) = saved {
            Some(picture_error(
                *error,
                "Couldn’t load your profile picture. Try again.",
            ))
        } else {
            None
        };
        let error = self.error.or(load_failed);
        let status = match (&self.pending, &self.change, saved) {
            (Some(pending), _, _) => Some(match pending.work {
                PictureWork::Choose => "Choosing an image…",
                PictureWork::Save => "Saving your profile picture…",
            }),
            (_, Some(PictureChange::Remove), _) => {
                Some("The picture will be removed when you save.")
            }
            (_, Some(PictureChange::Replace { .. }), _) => Some("New picture selected."),
            (_, _, AccountPicturePreview::Loading) => Some("Loading your profile picture…"),
            (_, _, AccountPicturePreview::Unpreviewable) => {
                Some("Preview unavailable. You can replace or remove the saved picture.")
            }
            (_, _, AccountPicturePreview::Unset) => Some("No profile picture set."),
            _ => None,
        };
        let label = matrix_workspace_core::member_label(self.account.user_id(), None);
        let notice = |id, text, tone| {
            div()
                .id(id)
                .test_support()
                .role(Role::Status)
                .aria_label(text)
                .text_size(px(typography::META))
                .text_color(rgb(tone))
                .child(text)
        };
        let preview_panel = div()
            .flex()
            .items_center()
            .gap(px(space::MD))
            .child(
                div()
                    .id("profile-picture-preview")
                    .test_support()
                    .child(avatar(&label, preview, AvatarStyle::Profile, palette)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(space::XS))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(typography::META))
                            .text_color(rgb(palette.text_muted))
                            .child(self.account.user_id().to_owned()),
                    )
                    .children(
                        status
                            .map(|text| notice("profile-picture-status", text, palette.text_muted)),
                    ),
            );
        let pick_file = self.saved_is_known(cx).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(space::XS))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(space::SM))
                        .child(
                            Button::new("choose-profile-picture")
                                .compact()
                                .label("Choose image…")
                                .disabled(!editable)
                                .on_click(cx.listener(|form, _, window, cx| form.choose(window, cx))),
                        )
                        .when(can_remove, |actions| {
                            actions.child(
                                Button::new("remove-profile-picture")
                                    .compact()
                                    .label("Remove picture")
                                    .disabled(!editable)
                                    .on_click(cx.listener(|form, _, window, cx| form.remove(window, cx))),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(px(typography::SECTION))
                        .text_color(rgb(palette.text_muted))
                        .child(format!("PNG, JPEG or WebP up to 5 MiB and {PREVIEW_DIMENSION_LIMIT} pixels per side.")),
                )
        });
        let footer = div()
            .flex()
            .justify_end()
            .gap(px(space::SM))
            .child(
                Button::new("cancel-profile-picture")
                    .compact()
                    .label("Cancel")
                    .disabled(self.saving())
                    .on_click(cx.listener(|form, _, window, cx| {
                        form.clear(window, cx);
                        window.close_dialog(cx);
                    })),
            )
            .child(
                Button::new("save-profile-picture")
                    .primary()
                    .compact()
                    .label("Save picture")
                    .disabled(!editable || self.change.is_none())
                    .on_click(cx.listener(|form, _, window, cx| form.save(window, cx))),
            );
        div()
            .id("edit-matrix-profile-picture")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(preview_panel)
            .children(error.map(|text| notice("profile-picture-error", text, palette.danger)))
            .when(load_failed.is_some(), |pane| {
                pane.child(
                    Button::new("retry-profile-picture")
                        .compact()
                        .label("Retry")
                        .on_click(cx.listener(|form, _, _, cx| {
                            form.connection
                                .update(cx, |connection, cx| connection.load_account_picture(cx));
                        })),
                )
            })
            .children(pick_file)
            .child(footer)
    }
}

fn prepare_picture(bytes: &[u8]) -> Result<PictureChange, &'static str> {
    let image = decode_raster(bytes).map_err(|error| match error {
        RasterImageError::TooLarge => "This image is too large to use as a profile picture.",
        RasterImageError::Unsupported => "Choose a PNG, JPEG or WebP image.",
        RasterImageError::Unreadable | RasterImageError::Invalid => {
            "This image could not be opened."
        }
    })?;
    let edge = u32::from(PROFILE_PICTURE_EDGE);
    let resized = image.thumbnail(edge, edge);
    let mut buffer = Cursor::new(Vec::new());
    // Re-encode the bounded preview so the upload contains pixels without
    // EXIF metadata from the file the user selected.
    resized
        .write_to(&mut buffer, ImageFormat::Png)
        .map_err(|_| "Couldn’t prepare this picture.")?;
    Ok(PictureChange::Replace {
        png: buffer.into_inner(),
        thumbnail: workspace_thumbnail(&resized),
        preview: render_raster(resized),
    })
}

fn picture_error(error: ProfileError, fallback: &'static str) -> &'static str {
    match error {
        ProfileError::AccountUnavailable => "Sign in again to manage your profile picture.",
        ProfileError::PermissionDenied => "Your homeserver didn’t allow this profile change.",
        _ => fallback,
    }
}
