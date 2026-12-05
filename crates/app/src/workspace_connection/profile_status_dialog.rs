use std::rc::Rc;

use gpui_kit::{
    App, Context, Entity, Focusable as _, IntoElement, Render, Role, Subscription, Task,
    TestSupportExt as _, WeakEntity, Window,
    component::{
        ActiveTheme as _, Disableable as _, Selectable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        input::{Input, InputEvent, InputState},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AccountPresence, AuthenticatedAccount, PresenceAvailability, PresenceError, PresenceUpdate,
};

use super::{WorkspaceConnection, profile_identity::availability_label};
use crate::design::tokens::{color, space, typography};

struct ProfileStatusDialog {
    account: AuthenticatedAccount,
    connection: WeakEntity<WorkspaceConnection>,
    service: Rc<dyn AccountPresence>,
    input: Entity<InputState>,
    baseline: Option<EditorBaseline>,
    selected: Option<PresenceAvailability>,
    request: Option<Task<()>>,
    error: Option<PresenceError>,
    _input_changes: Subscription,
    account_changes: Option<Subscription>,
}

struct EditorBaseline {
    availability: PresenceAvailability,
    known_status: Option<String>,
}

impl WorkspaceConnection {
    pub(super) fn open_profile_status(&self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let (Some(account), Some(service)) =
            (self.managed_account().cloned(), self.presence.clone())
        else {
            return;
        };
        let connection = cx.entity();
        let form = cx.new(|cx| ProfileStatusDialog::new(account, &connection, service, window, cx));
        let loading = form.clone();
        window.defer(cx, move |window, cx| {
            loading.update(cx, |form, cx| form.load(window, cx))
        });
        window.open_dialog(cx, move |dialog, window, _| {
            let cancelling = form.clone();
            let closing = form.clone();
            dialog
                .title("Status and availability")
                .max_w(window.viewport_size().width - px(space::XL))
                .on_ok(|_, _, _| false)
                .on_cancel(move |_, _, cx| !cancelling.read(cx).saving())
                .on_close(move |_, _, cx| closing.update(cx, |form, _| form.stop()))
                .child(form.clone())
        });
    }
}

impl ProfileStatusDialog {
    fn new(
        account: AuthenticatedAccount,
        connection: &Entity<WorkspaceConnection>,
        service: Rc<dyn AccountPresence>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder("What are you working on?"));
        let input_changes =
            cx.subscribe_in(&input, window, |form, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => form.save(window, cx),
                InputEvent::Change => {
                    form.error = None;
                    cx.notify();
                }
                _ => {}
            });
        let account_changes = cx.observe_in(connection, window, |form, _, window, cx| {
            if form.account_changes.is_some() && !form.account_is_active(cx) {
                form.stop();
                window.close_dialog(cx);
            }
        });
        Self {
            account,
            connection: connection.downgrade(),
            service,
            input,
            baseline: None,
            selected: None,
            request: None,
            error: None,
            _input_changes: input_changes,
            account_changes: Some(account_changes),
        }
    }

    fn account_is_active(&self, cx: &App) -> bool {
        self.connection
            .upgrade()
            .is_some_and(|connection| connection.read(cx).managed_account() == Some(&self.account))
    }

    fn stop(&mut self) {
        self.request = None;
        self.account_changes = None;
    }

    fn saving(&self) -> bool {
        self.baseline.is_some() && self.request.is_some()
    }

    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.request.is_some() || !self.account_is_active(cx) {
            return;
        }
        self.error = None;
        let read = self.service.load_presence(self.account.clone());
        self.request = Some(cx.spawn_in(window, async move |form, cx| {
            let result = read.await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.request = None;
                if !form.account_is_active(cx) {
                    return;
                }
                match result {
                    Ok(snapshot) => {
                        form.input.update(cx, |input, cx| {
                            input.set_value(snapshot.status().unwrap_or_default(), window, cx)
                        });
                        form.baseline = Some(EditorBaseline {
                            availability: snapshot.availability(),
                            known_status: Some(snapshot.status().unwrap_or_default().into()),
                        });
                        form.input.read(cx).focus_handle(cx).focus(window, cx);
                    }
                    Err(error) => form.error = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn changes<'a>(&self, text: &'a str) -> (Option<PresenceAvailability>, Option<&'a str>) {
        let Some(baseline) = &self.baseline else {
            return (None, None);
        };
        (
            // The currently displayed server value may differ from this
            // client's sync default. Only a user selection confirms intent.
            self.selected,
            (baseline.known_status.as_deref() != Some(text.trim())).then_some(text),
        )
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.request.is_some() || !self.account_is_active(cx) {
            return;
        }
        let text = self.input.read(cx).value();
        let (availability, status) = self.changes(&text);
        if availability.is_none() && status.is_none() {
            return;
        }
        let update = match PresenceUpdate::parse(availability, status) {
            Ok(update) => update,
            Err(error) => {
                self.error = Some(error);
                self.input.read(cx).focus_handle(cx).focus(window, cx);
                cx.notify();
                return;
            }
        };
        self.error = None;
        let editing_status = status.is_some();
        let write = self.service.save_presence(self.account.clone(), update);
        self.request = Some(cx.spawn_in(window, async move |form, cx| {
            let result = write.await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.request = None;
                if !form.account_is_active(cx) {
                    return;
                }
                match result {
                    Ok(()) => {
                        form.stop();
                        window.close_dialog(cx);
                    }
                    Err(error) => {
                        if error == PresenceError::UnconfirmedWrite
                            && editing_status
                            && let Some(baseline) = &mut form.baseline
                        {
                            // The old text is no longer a safe baseline. A
                            // deliberate blank must still send an explicit clear.
                            baseline.known_status = None;
                        }
                        form.error = Some(error);
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }
}

impl Render for ProfileStatusDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let saving = self.saving();
        let busy = self.request.is_some();
        let can_edit = self.baseline.is_some() && !busy;
        let text = self.input.read(cx).value();
        let (availability, status) = self.changes(&text);
        let selected = self
            .selected
            .or_else(|| self.baseline.as_ref().map(|baseline| baseline.availability));
        let error = self.error.map(|error| match error {
            PresenceError::AccountUnavailable => "Sign in again to change your availability.",
            PresenceError::Unsupported => "This homeserver doesn’t allow this presence change.",
            PresenceError::InvalidStatus => "Use a single line without hidden control characters.",
            PresenceError::StatusTooLong => "Use at most 80 characters.",
            PresenceError::RateLimited => {
                "Your homeserver is limiting status changes. Wait a moment and try again."
            }
            PresenceError::RequestFailed if self.baseline.is_none() => {
                "Couldn’t load your status. Try again."
            }
            PresenceError::RequestFailed => "Couldn’t save your changes. Your edit is still here.",
            PresenceError::UnconfirmedWrite => {
                "Couldn’t confirm the save. Your edit is still here."
            }
        });
        div()
            .id("profile-status-dialog")
            .test_support()
            .flex()
            .flex_col()
            .gap(px(space::MD))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .child("Status message")
                    .child(
                        Input::new(&self.input)
                            .id("profile-status-input")
                            .aria_label("Status message")
                            .disabled(!can_edit)
                            .w_full(),
                    )
                    .child(
                        div()
                            .text_size(px(typography::META))
                            .text_color(rgb(palette.text_muted))
                            .child("Leave blank to clear your status."),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::XS))
                    .child("Availability")
                    .child(
                        div().flex().flex_wrap().gap(px(space::SM)).children(
                            [
                                ("profile-status-active", PresenceAvailability::Active),
                                ("profile-status-away", PresenceAvailability::Away),
                            ]
                            .map(|(id, choice)| {
                                Button::new(id)
                                    .outline()
                                    .label(availability_label(choice))
                                    .selected(selected == Some(choice))
                                    .disabled(!can_edit)
                                    .on_click(cx.listener(move |form, _, _, cx| {
                                        form.selected = Some(choice);
                                        form.error = None;
                                        cx.notify();
                                    }))
                            }),
                        ),
                    ),
            )
            .children((busy && !saving).then(|| {
                div()
                    .id("profile-status-loading")
                    .role(Role::Status)
                    .child("Loading status…")
            }))
            .children(error.map(|message| {
                div()
                    .id("profile-status-error")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(message)
                    .text_size(px(typography::META))
                    .text_color(rgb(palette.danger))
                    .child(message)
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(space::SM))
                    .child(
                        Button::new("cancel-profile-status")
                            .label("Cancel")
                            .disabled(saving)
                            .on_click(cx.listener(|form, _, window, cx| {
                                form.stop();
                                window.close_dialog(cx);
                            })),
                    )
                    .child(
                        if self.baseline.is_none()
                            && matches!(
                                self.error,
                                Some(PresenceError::RequestFailed | PresenceError::RateLimited)
                            )
                        {
                            Button::new("retry-profile-status")
                                .primary()
                                .label("Retry")
                                .on_click(cx.listener(|form, _, window, cx| form.load(window, cx)))
                        } else {
                            Button::new("save-profile-status")
                                .primary()
                                .label(if saving { "Saving…" } else { "Save changes" })
                                .disabled(!can_edit || (availability.is_none() && status.is_none()))
                                .on_click(cx.listener(|form, _, window, cx| form.save(window, cx)))
                        },
                    ),
            )
    }
}
