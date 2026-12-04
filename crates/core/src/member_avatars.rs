use crate::{AuthenticatedAccount, LoadProfilePictureFuture, MemberAvatar};

/// Serves authenticated Matrix thumbnails within a joined conversation.
pub trait MemberAvatars {
    fn load_member_avatar(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        source: MemberAvatar,
    ) -> LoadProfilePictureFuture;
}
