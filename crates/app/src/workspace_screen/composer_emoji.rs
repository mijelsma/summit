use gpui_kit::{
    Anchor, AnyElement, Context, IntoElement, SharedString, component::popover::Popover,
};
use matrix_workspace_core::AuthenticatedAccount;

use super::WorkspaceScreen;
use crate::design::components::{emoji_choices, emoji_trigger};

impl WorkspaceScreen {
    pub(super) fn composer_emoji_picker(
        &self,
        account: &AuthenticatedAccount,
        room_id: &str,
        cx: &Context<Self>,
    ) -> AnyElement {
        // The popover's state is scoped to this conversation. It cannot stay
        // open across a switch and offer to change another conversation's draft.
        let id = SharedString::from(format!(
            "composer-emoji-picker-{}-{}-{room_id}",
            account.homeserver(),
            account.user_id(),
        ));
        let account = account.clone();
        let room_id = room_id.to_owned();
        let screen = cx.weak_entity();
        Popover::new(id)
            .anchor(Anchor::BottomLeft)
            .trigger(emoji_trigger())
            .content(move |_, _, cx| {
                let picker = cx.weak_entity();
                let screen = screen.clone();
                let account = account.clone();
                let room_id = room_id.clone();
                emoji_choices("composer-emoji-choice", move |emoji, window, cx| {
                    let _ = picker.update(cx, |picker, cx| picker.dismiss(window, cx));
                    let _ = screen.update(cx, |screen, cx| {
                        if screen.active_account(cx) != Some(&account)
                            || screen
                                .workspace
                                .selected_room()
                                .is_none_or(|room| room.id != room_id)
                        {
                            return;
                        }
                        screen.focus_composer(window, cx);
                        screen
                            .composer
                            .update(cx, |state, cx| state.replace(emoji, window, cx));
                    });
                })
            })
            .into_any_element()
    }
}
