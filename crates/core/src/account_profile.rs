use std::{future::Future, pin::Pin};

use crate::{
    AuthenticatedAccount, DisplayNameEdit, ProfileError, ProfilePicture, ProfilePictureEdit,
    ProfilePictureOperation, WorkspaceThumbnail,
};

pub type LoadDisplayNameFuture =
    Pin<Box<dyn Future<Output = Result<Option<String>, ProfileError>>>>;
pub type SaveDisplayNameFuture = Pin<Box<dyn Future<Output = Result<(), ProfileError>>>>;
pub type LoadProfilePictureFuture =
    Pin<Box<dyn Future<Output = Result<ProfilePicture, ProfileError>>>>;
pub type SaveProfilePictureFuture = Pin<Box<dyn Future<Output = Result<(), ProfileError>>>>;

pub type LoadWorkspaceThumbnailFuture = Pin<Box<dyn Future<Output = Option<WorkspaceThumbnail>>>>;

pub trait AccountProfile {
    fn load_display_name(&self, account: AuthenticatedAccount) -> LoadDisplayNameFuture;

    fn save_display_name(
        &self,
        account: AuthenticatedAccount,
        update: DisplayNameEdit,
    ) -> SaveDisplayNameFuture;

    fn load_profile_picture(
        &self,
        account: AuthenticatedAccount,
    ) -> ProfilePictureOperation<LoadProfilePictureFuture>;

    fn save_profile_picture(
        &self,
        account: AuthenticatedAccount,
        update: ProfilePictureEdit,
    ) -> ProfilePictureOperation<SaveProfilePictureFuture>;

    fn load_workspace_thumbnail(&self, _: AuthenticatedAccount) -> LoadWorkspaceThumbnailFuture {
        Box::pin(async { None })
    }
}
