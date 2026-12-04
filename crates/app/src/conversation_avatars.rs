use std::{rc::Rc, sync::Arc};

use gpui_kit::{App, RenderImage, SharedString, Task, Window};
use matrix_workspace_core::{AuthenticatedAccount, MemberAvatar, MemberAvatars, ProfilePicture};

use crate::raster_image::decode_avatar;

enum AvatarPhoto {
    Loading { _task: Task<()> },
    Ready(Option<Arc<RenderImage>>),
}

pub(crate) struct ConversationAvatars {
    pub(crate) account: AuthenticatedAccount,
    pub(crate) source: Rc<dyn MemberAvatars>,
}

impl ConversationAvatars {
    pub(crate) fn photo(
        &self,
        room_id: &str,
        avatar: &MemberAvatar,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Arc<RenderImage>> {
        let account = &self.account;
        let key = SharedString::from(format!(
            "conversation-avatar-{:?}-{:?}-{room_id:?}-{:?}",
            account.homeserver(),
            account.user_id(),
            avatar.as_mxc(),
        ));
        // Call only from visible rows. Equal references within the same
        // element scope share a request; leaving view releases any work.
        let state = window.use_keyed_state(key, cx, move |window, cx| {
            cx.on_release_in(window, |avatar, window, cx| {
                if let AvatarPhoto::Ready(Some(image)) = avatar {
                    cx.drop_image(image.clone(), Some(window));
                }
            })
            .detach();
            let request =
                self.source
                    .load_member_avatar(account.clone(), room_id.to_owned(), avatar.clone());
            let background = cx.background_executor().clone();
            let task = cx.spawn_in(window, async move |avatar, cx| {
                let image = match request.await {
                    Ok(ProfilePicture::Thumbnail(bytes)) => decode_avatar(bytes, &background).await,
                    _ => None,
                };
                let _ = avatar.update_in(cx, |avatar, _, cx| {
                    *avatar = AvatarPhoto::Ready(image);
                    cx.notify();
                });
            });
            AvatarPhoto::Loading { _task: task }
        });
        match state.read(cx) {
            AvatarPhoto::Ready(image) => image.clone(),
            AvatarPhoto::Loading { .. } => None,
        }
    }
}
