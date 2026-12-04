use std::{
    cell::RefCell,
    collections::{HashSet, VecDeque},
    rc::Rc,
    sync::Arc,
};

use gpui_kit::{BackgroundExecutor, Context, RenderImage, Task, Window};
use matrix_workspace_core::{AccountProfile, AuthenticatedAccount, ProfileError, ProfilePicture};

use super::WorkspaceConnection;
use crate::raster_image::{decode_avatar, decode_workspace_picture};

const RECENT_WORKSPACE_PICTURES: usize = 16;

#[derive(Default)]
pub(super) struct AccountPictures {
    active: Option<ActiveAccountPicture>,
    restore: Option<RestoringWorkspacePictures>,
    recent: VecDeque<(AuthenticatedAccount, Arc<RenderImage>)>,
}

struct RestoringWorkspacePictures {
    updated_accounts: Rc<RefCell<HashSet<AuthenticatedAccount>>>,
    _task: Task<()>,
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
        self.forget(&account, cx);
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

    fn recent_image(&self, account: &AuthenticatedAccount) -> Option<Arc<RenderImage>> {
        self.recent
            .iter()
            .find(|(id, _)| id == account)
            .map(|(_, image)| image.clone())
    }

    async fn load_saved(
        service: &dyn AccountProfile,
        candidates: impl Iterator<Item = &AuthenticatedAccount>,
        background: &BackgroundExecutor,
    ) -> Vec<(AuthenticatedAccount, Arc<RenderImage>)> {
        let mut pictures = Vec::new();
        for account in candidates {
            if let Some(thumbnail) = service.load_workspace_thumbnail(account.clone()).await
                && let Some(image) = decode_avatar(thumbnail.into_bytes(), background).await
            {
                pictures.push((account.clone(), image));
                if pictures.len() == RECENT_WORKSPACE_PICTURES {
                    break;
                }
            }
        }
        pictures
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
        let operation = service.load_profile_picture(account.clone());
        let background = cx.background_executor().clone();
        picture.request = Some(cx.spawn(async move |connection, cx| {
            let (preview, cache) = match operation.request.await {
                Ok(ProfilePicture::Unset) => (AccountPicturePreview::Unset, Some(None)),
                Ok(ProfilePicture::PreviewUnavailable) => {
                    (AccountPicturePreview::Unpreviewable, None)
                }
                Ok(ProfilePicture::Thumbnail(bytes)) => {
                    match decode_workspace_picture(bytes, &background).await {
                        Some((image, thumbnail)) => {
                            (AccountPicturePreview::Image(image), Some(thumbnail))
                        }
                        None => (AccountPicturePreview::Unpreviewable, Some(None)),
                    }
                }
                Err(error) => (AccountPicturePreview::Failed(error), None),
            };
            if let (Some(write), Some(cache)) = (operation.thumbnail, cache) {
                let _ = write(cache).await;
            }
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
            AccountPicturePreview::Loading => self.account_picture.recent_image(account),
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
        self.account_picture.recent_image(account)
    }

    pub(super) fn restore_workspace_pictures(
        &mut self,
        accounts: &[AuthenticatedAccount],
        cx: &mut Context<Self>,
    ) {
        self.account_picture.retain_saved(accounts, cx);
        self.account_picture.restore = None;
        let Some(profile) = self.profile.clone() else {
            return;
        };
        let candidates: Vec<_> = accounts
            .iter()
            .filter(|account| self.can_restore_workspace_picture(account))
            .cloned()
            .collect();
        if candidates.is_empty() {
            return;
        }
        let background = cx.background_executor().clone();
        let updated_accounts = Rc::new(RefCell::new(HashSet::new()));
        let ignored = updated_accounts.clone();
        let task = cx.spawn(async move |connection, cx| {
            let pictures =
                AccountPictures::load_saved(profile.as_ref(), candidates.iter(), &background).await;
            let _ = connection.update(cx, |connection, cx| {
                connection.account_picture.restore = None;
                for (account, image) in pictures {
                    if !ignored.borrow().contains(&account)
                        && connection.can_restore_workspace_picture(&account)
                    {
                        connection.account_picture.remember(account, image, cx);
                    }
                }
                cx.notify();
            });
        });
        self.account_picture.restore = Some(RestoringWorkspacePictures {
            updated_accounts,
            _task: task,
        });
    }

    fn can_restore_workspace_picture(&self, account: &AuthenticatedAccount) -> bool {
        self.account_picture.recent_image(account).is_none()
            && matches!(
                self.account_picture(account),
                None | Some(AccountPicturePreview::Loading)
            )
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
            if let Some(restoring) = &self.account_picture.restore {
                // A stored photo read earlier in this task may still be decoding.
                restoring
                    .updated_accounts
                    .borrow_mut()
                    .insert(account.clone());
            }
            self.account_picture.forget(account, cx);
            cx.notify();
        } else if let AccountPicturePreview::Image(previous) = preview {
            cx.drop_image(previous, window);
        }
    }
}
