use crate::{SaveProfilePictureFuture, WorkspaceThumbnail};

pub type WorkspaceThumbnailWriter =
    Box<dyn Fn(Option<WorkspaceThumbnail>) -> SaveProfilePictureFuture>;

/// The Matrix request and local thumbnail writer share the same session scope.
pub struct ProfilePictureOperation<F> {
    pub request: F,
    pub thumbnail: Option<WorkspaceThumbnailWriter>,
}

impl<F> ProfilePictureOperation<F> {
    pub fn uncached(request: F) -> Self {
        Self {
            request,
            thumbnail: None,
        }
    }
}
