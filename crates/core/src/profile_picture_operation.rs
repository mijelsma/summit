use crate::{LoadProfilePictureFuture, SaveProfilePictureFuture, WorkspaceThumbnail};

pub type WorkspaceThumbnailWriter =
    Box<dyn Fn(Option<WorkspaceThumbnail>) -> SaveProfilePictureFuture>;

/// The Matrix request and local thumbnail writer share the same session scope.
pub struct ProfilePictureOperation {
    pub request: LoadProfilePictureFuture,
    pub thumbnail: Option<WorkspaceThumbnailWriter>,
}

impl ProfilePictureOperation {
    pub fn uncached(request: LoadProfilePictureFuture) -> Self {
        Self {
            request,
            thumbnail: None,
        }
    }
}
