use std::rc::Rc;

use gpui_kit::{
    Context, Entity, Focusable, IntoElement, Render, Role, Subscription, Task, TestSupportExt as _,
    Window,
    component::{
        ActiveTheme as _, Disableable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::{Input, InputEvent, InputState},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{AccountProfile, AuthenticatedAccount, DisplayNameEdit, ProfileError};

use super::WorkspaceConnection;
use crate::design::tokens::{color, space, typography};

struct DisplayNameDialog {
    account: AuthenticatedAccount,
    service: Rc<dyn AccountProfile>,
    input: Entity<InputState>,
    original: Option<String>,
    pending: Option<Task<()>>,
    error: Option<ProfileError>,
    account_updates: Option<Subscription>,
    _input_updates: Subscription,
}

impl WorkspaceConnection {
    pub(super) fn open_display_name(&self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(account), Some(service)) =
            (self.managed_account().cloned(), self.profile.clone())
        else {
            return;
        };
        let connection = cx.entity();
        let form = cx.new(|cx| DisplayNameDialog::new(account, service, &connection, window, cx));
        form.update(cx, |form, cx| form.load(window, cx));
        window.open_dialog(cx, move |dialog, window, _| {
            let closing = form.clone();
            let cancelling = form.clone();
            dialog
                .title("Edit display name")
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_cancel(move |_, _, cx| !cancelling.read(cx).saving())
                .on_close(move |_, _, cx| closing.update(cx, |form, _| form.clear()))
                .child(form.clone())
        });
    }
}

impl DisplayNameDialog {
    fn new(
        account: AuthenticatedAccount,
        service: Rc<dyn AccountProfile>,
        connection: &Entity<WorkspaceConnection>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let input_updates =
            cx.subscribe_in(&input, window, |form, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => form.save(window, cx),
                InputEvent::Change => {
                    form.error = None;
                    cx.notify();
                }
                _ => {}
            });
        let account_updates = cx.observe_in(connection, window, |form, connection, window, cx| {
            if form.account_updates.is_some()
                && connection.read(cx).managed_account() != Some(&form.account)
            {
                form.clear();
                window.close_dialog(cx);
            }
        });
        Self {
            account,
            service,
            input,
            original: None,
            pending: None,
            error: None,
            account_updates: Some(account_updates),
            _input_updates: input_updates,
        }
    }

    fn clear(&mut self) {
        self.pending = None;
        // Closing the modal can notify the connection that owns the account.
        self.account_updates = None;
    }

    fn saving(&self) -> bool {
        self.original.is_some() && self.pending.is_some()
    }

    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let result = self.service.load_display_name(self.account.clone());
        self.pending = Some(cx.spawn_in(window, async move |form, cx| {
            let result = result.await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.pending = None;
                match result {
                    Ok(name) => {
                        let name = name.unwrap_or_default();
                        form.input
                            .update(cx, |input, cx| input.set_value(&name, window, cx));
                        form.original = Some(name);
                        form.input.read(cx).focus_handle(cx).focus(window, cx);
                    }
                    Err(error) => form.error = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(original) = &self.original else {
            return;
        };
        let input = self.input.read(cx).value();
        if self.pending.is_some() || input.trim() == original {
            return;
        }
        let update = match DisplayNameEdit::parse(&input) {
            Ok(update) => update,
            Err(error) => {
                self.error = Some(error);
                cx.notify();
                return;
            }
        };
        self.error = None;
        let result = self.service.save_display_name(self.account.clone(), update);
        self.pending = Some(cx.spawn_in(window, async move |form, cx| {
            let result = result.await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.pending = None;
                if let Err(error) = result {
                    form.error = Some(error);
                    form.input.read(cx).focus_handle(cx).focus(window, cx);
                    cx.notify();
                } else {
                    form.clear();
                    window.close_dialog(cx);
                }
            });
        }));
        cx.notify();
    }
}

impl Render for DisplayNameDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let saving = self.saving();
        let input = self.input.read(cx).value();
        let can_save = !saving
            && self
                .original
                .as_ref()
                .is_some_and(|name| input.trim() != name);
        let loading = self.original.is_none() && self.pending.is_some();
        let error = self.error.map(|error| match error {
            ProfileError::AccountUnavailable => {
                "This Matrix account is unavailable. Sign in again to edit your profile."
            }
            ProfileError::InvalidCharacters => {
                "Use a single line without hidden control characters."
            }
            ProfileError::NameTooLong => "Use at most 255 characters.",
            ProfileError::PermissionDenied => "Your homeserver didn’t allow this profile change.",
            ProfileError::RequestFailed if self.original.is_none() => {
                "Couldn’t load your profile. Check your connection and try again."
            }
            ProfileError::RequestFailed | ProfileError::CachedPictureUnavailable => {
                "Couldn’t save your display name. Your edit is still here."
            }
        });
        div()
            .id("edit-matrix-profile")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(
                div()
                    .truncate()
                    .text_size(px(typography::META))
                    .text_color(rgb(palette.text_muted))
                    .child(self.account.user_id().to_owned()),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .child("Display name")
                    .child(
                        Input::new(&self.input)
                            .id("matrix-display-name")
                            .aria_label("Display name")
                            .disabled(self.original.is_none() || saving)
                            .w_full(),
                    )
                    .child(
                        div()
                            .text_size(px(typography::META))
                            .text_color(rgb(palette.text_muted))
                            .child("Leave blank to use your Matrix username."),
                    ),
            )
            .children(loading.then(|| {
                div()
                    .id("matrix-profile-loading")
                    .role(Role::Status)
                    .child("Loading profile…")
            }))
            .children(error.map(|error| {
                div()
                    .id("matrix-profile-error")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(error)
                    .text_size(px(typography::META))
                    .text_color(rgb(palette.danger))
                    .child(error)
            }))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(space::SM))
                    .child(
                        Button::new("cancel-matrix-profile")
                            .label("Cancel")
                            .disabled(saving)
                            .on_click(cx.listener(|form, _, window, cx| {
                                form.clear();
                                window.close_dialog(cx);
                            })),
                    )
                    .child(if self.original.is_none() && error.is_some() {
                        Button::new("retry-matrix-profile")
                            .primary()
                            .label("Retry")
                            .on_click(cx.listener(|form, _, window, cx| form.load(window, cx)))
                    } else {
                        Button::new("save-matrix-profile")
                            .primary()
                            .disabled(!can_save)
                            .label(if saving { "Saving…" } else { "Save changes" })
                            .on_click(cx.listener(|form, _, window, cx| form.save(window, cx)))
                    }),
            )
    }
}
