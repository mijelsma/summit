use std::{collections::VecDeque, sync::Arc};

use gpui_kit::{Context, RenderImage, Task, Window};
use matrix_workspace_core::{AuthenticatedAccount, ProfileError, ProfilePicture};

use super::WorkspaceConnection;
use crate::raster_image::decode_avatar;

const RECENT_WORKSPACE_PICTURES: usize = 16;

#[derive(Default)]
pub(super) struct AccountPictures {
    active: Option<ActiveAccountPicture>,
    recent: VecDeque<(AuthenticatedAccount, Arc<RenderImage>)>,
}

struct ActiveAccountPicture {
    account: AuthenticatedAccount,
    preview: AccountPicturePreview,
    request: Option<Task<()>>,
}

pub(super) enum AccountPicturePreview {
    Loading,
    Failed(ProfileError),
    Unset,
    Unpreviewable,
    Image(Arc<RenderImage>),
}

impl AccountPictures {
    fn remember(
        &mut self,
        account: AuthenticatedAccount,
        image: Arc<RenderImage>,
        cx: &mut Context<WorkspaceConnection>,
    ) {
        self.recent.push_back((account, image));
        if self.recent.len() > RECENT_WORKSPACE_PICTURES
            && let Some((_, image)) = self.recent.pop_front()
        {
            cx.drop_image(image, None);
        }
    }

    fn forget(&mut self, account: &AuthenticatedAccount, cx: &mut Context<WorkspaceConnection>) {
        if let Some(index) = self.recent.iter().position(|(id, _)| id == account)
            && let Some((_, image)) = self.recent.remove(index)
        {
            cx.drop_image(image, None);
        }
    }

    pub(super) fn retain_saved(
        &mut self,
        accounts: &[AuthenticatedAccount],
        cx: &mut Context<WorkspaceConnection>,
    ) {
        self.recent.retain(|(account, image)| {
            let saved = accounts.contains(account);
            if !saved {
                cx.drop_image(image.clone(), None);
            }
            saved
        });
    }
}

impl ActiveAccountPicture {
    fn replace(
        &mut self,
        preview: AccountPicturePreview,
        window: Option<&mut Window>,
        cx: &mut Context<WorkspaceConnection>,
    ) {
        if let AccountPicturePreview::Image(previous) =
            std::mem::replace(&mut self.preview, preview)
        {
            cx.drop_image(previous, window);
        }
    }
}

impl WorkspaceConnection {
    pub(super) fn track_account_picture(&mut self, cx: &mut Context<Self>) {
        let account = self.authenticated_account().cloned();
        if self
            .account_picture
            .active
            .as_ref()
            .map(|picture| &picture.account)
            == account.as_ref()
        {
            return;
        }
        if let Some(previous) = self.account_picture.active.take()
            && let AccountPicturePreview::Image(image) = previous.preview
        {
            // Only a successful switch retains the departed account's thumbnail.
            if account.is_some() {
                self.account_picture.remember(previous.account, image, cx);
            } else {
                cx.drop_image(image, None);
            }
        }
        let Some(account) = account else { return };
        // The active profile always refreshes with its own client.
        self.account_picture.forget(&account, cx);
        self.account_picture.active = Some(ActiveAccountPicture {
            account,
            preview: AccountPicturePreview::Loading,
            request: None,
        });
        self.load_account_picture(cx);
    }

    pub(super) fn load_account_picture(&mut self, cx: &mut Context<Self>) {
        let (Some(service), Some(picture)) = (&self.profile, &mut self.account_picture.active)
        else {
            return;
        };
        if picture.request.is_some() {
            return;
        }
        let account = picture.account.clone();
        picture.replace(AccountPicturePreview::Loading, None, cx);
        let request = service.load_profile_picture(account.clone());
        let background = cx.background_executor().clone();
        picture.request = Some(cx.spawn(async move |connection, cx| {
            let preview = match request.await {
                Ok(ProfilePicture::Unset) => AccountPicturePreview::Unset,
                Ok(ProfilePicture::PreviewUnavailable) => AccountPicturePreview::Unpreviewable,
                Ok(ProfilePicture::Thumbnail(bytes)) => {
                    decode_avatar(bytes, &background).await.map_or(
                        AccountPicturePreview::Unpreviewable,
                        AccountPicturePreview::Image,
                    )
                }
                Err(error) => AccountPicturePreview::Failed(error),
            };
            let _ = connection.update(cx, |connection, cx| {
                connection.set_account_picture(&account, preview, None, cx);
            });
        }));
        cx.notify();
    }

    pub(super) fn account_picture(
        &self,
        account: &AuthenticatedAccount,
    ) -> Option<&AccountPicturePreview> {
        let picture = self.account_picture.active.as_ref()?;
        (self.authenticated_account() == Some(account) && &picture.account == account)
            .then_some(&picture.preview)
    }

    pub(crate) fn account_picture_image(
        &self,
        account: &AuthenticatedAccount,
    ) -> Option<Arc<RenderImage>> {
        match self.account_picture(account)? {
            AccountPicturePreview::Image(image) => Some(image.clone()),
            _ => None,
        }
    }

    pub(super) fn workspace_picture(
        &self,
        account: &AuthenticatedAccount,
    ) -> Option<Arc<RenderImage>> {
        if self.authenticated_account() == Some(account) {
            return self.account_picture_image(account);
        }
        self.account_picture
            .recent
            .iter()
            .find(|(id, _)| id == account)
            .map(|(_, image)| image.clone())
    }

    pub(super) fn set_account_picture(
        &mut self,
        account: &AuthenticatedAccount,
        preview: AccountPicturePreview,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if self.authenticated_account() == Some(account)
            && let Some(picture) = &mut self.account_picture.active
            && &picture.account == account
        {
            picture.request = None;
            picture.replace(preview, window, cx);
            cx.notify();
        } else if let AccountPicturePreview::Image(previous) = preview {
            cx.drop_image(previous, window);
        }
    }
}
