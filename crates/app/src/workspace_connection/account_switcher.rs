use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    Anchor, AnyElement, App, Context, Entity, FocusHandle, Focusable, IntoElement, RenderImage,
    Task, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, WindowExt as _,
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
        dialog::DialogEntrance,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div,
    prelude::*,
    px,
};
use matrix_workspace_core::{
    AccountDirectory, AuthenticatedAccount, SessionRestoreError, member_label,
};

use super::{AccountSessionState, WorkspaceConnection};
use crate::{
    design::{
        components::{AvatarStyle, avatar},
        tokens::{color, space, typography},
    },
    homeserver_connection_state::HomeserverConnectionState,
};

type OpenAccountSignIn = Rc<dyn Fn(&mut Window, &mut App)>;

pub(super) struct AccountSwitcher {
    directory: Rc<dyn AccountDirectory>,
    focus: FocusHandle,
    choices: Option<Result<Vec<AuthenticatedAccount>, SessionRestoreError>>,
    loading: Option<Task<()>>,
    switching: Option<Task<()>>,
    pub(super) activation_failed: bool,
}

impl AccountSwitcher {
    pub(super) fn new(directory: Rc<dyn AccountDirectory>, focus: FocusHandle) -> Self {
        Self {
            directory,
            focus,
            choices: None,
            loading: None,
            switching: None,
            activation_failed: false,
        }
    }

    pub(super) fn busy(&self) -> bool {
        self.switching.is_some()
    }
}

impl WorkspaceConnection {
    pub(crate) fn sign_in_trigger(&self, connection: Entity<Self>) -> Option<AnyElement> {
        if !matches!(
            self.workspace_session(),
            AccountSessionState::Idle
                | AccountSessionState::SignedOut(_)
                | AccountSessionState::RestoreFailed(_)
        ) {
            return None;
        }
        Some(
            Button::new("workspace-sign-in")
                .primary()
                .label("Sign in")
                .track_focus(&self.sign_in_focus)
                .disabled(!self.adding_account() && self.account_transition_in_progress())
                .on_click(move |_, window, cx| {
                    connection.update(cx, |view, cx| {
                        view.begin_add_account(Some(view.sign_in_focus.clone()), window, cx);
                    });
                })
                .into_any_element(),
        )
    }

    fn account_transition_in_progress(&self) -> bool {
        self.sign_in_request.is_some()
            || self.sign_out_request.is_some()
            || self.account_session_state == AccountSessionState::Restoring
            || self
                .account_switcher
                .as_ref()
                .is_some_and(AccountSwitcher::busy)
    }

    pub(crate) fn workspace_switcher(
        &self,
        connection: Entity<Self>,
        trigger: Button,
        add_account: OpenAccountSignIn,
    ) -> Option<AnyElement> {
        let switcher = self.account_switcher.as_ref()?;
        let active = self.authenticated_account().cloned();
        let picture = active
            .as_ref()
            .and_then(|account| self.account_picture_image(account));
        let choices = switcher.choices.clone();
        let menu_focus = switcher.focus.clone();
        let busy = self.account_transition_in_progress() || self.adding_account();
        Some(
            trigger
                .track_focus(&switcher.focus)
                .accessibility_label(if switcher.busy() {
                    "Switching workspace…"
                } else {
                    "Switch workspace"
                })
                .tooltip("Switch workspace")
                .disabled(busy)
                .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, window, _| {
                    let mut menu = menu
                        .accessibility_label("Workspaces")
                        .action_context(menu_focus.clone())
                        .max_w(window.viewport_size().width - px(space::XL + space::LG));
                    if let Some(account) = &active
                        && !matches!(&choices, Some(Ok(accounts)) if accounts.contains(account))
                    {
                        menu = menu
                            .item(account_choice(account, picture.clone()).checked(true))
                            .separator();
                    }
                    match &choices {
                        Some(Ok(accounts)) => {
                            for account in accounts {
                                let selected = active.as_ref() == Some(account);
                                let item =
                                    account_choice(account, picture.clone().filter(|_| selected))
                                        .checked(selected);
                                let account = account.clone();
                                let connection = connection.clone();
                                menu = menu.item(item.on_click(move |_, _, cx| {
                                    connection.update(cx, |view, cx| {
                                        view.activate_saved_account(account.clone(), cx)
                                    });
                                }));
                            }
                            if !accounts.is_empty() {
                                menu = menu.separator();
                            }
                        }
                        Some(Err(_)) => {
                            let connection = connection.clone();
                            menu = menu.item(
                                PopupMenuItem::new("Retry loading saved accounts").on_click(
                                    move |_, _, cx| {
                                        connection
                                            .update(cx, |view, cx| view.refresh_saved_accounts(cx));
                                    },
                                ),
                            );
                        }
                        None => {
                            menu = menu
                                .item(PopupMenuItem::new("Loading saved accounts").disabled(true));
                        }
                    }
                    let add_account = add_account.clone();
                    menu.item(
                        PopupMenuItem::new("Add workspace")
                            .icon(IconName::Plus)
                            .on_click(move |_, window: &mut Window, cx: &mut App| {
                                add_account(window, cx)
                            }),
                    )
                })
                .into_any_element(),
        )
    }

    pub(crate) fn account_menu(
        &self,
        connection: Entity<Self>,
        nav_button: ButtonCustomVariant,
        palette: color::Palette,
        anchor: Anchor,
    ) -> Option<AnyElement> {
        let active = self.authenticated_account().cloned();
        if active.is_none() && self.account_switcher.is_none() {
            return None;
        }
        let title = if active.is_some() {
            "Profile and account"
        } else {
            "Matrix account settings"
        };
        let trigger_label = active.as_ref().map_or_else(
            || title.to_owned(),
            |account| format!("{title} for {}", account.user_id()),
        );
        let menu_focus = self.account_menu_focus.clone();
        let picture = active
            .as_ref()
            .and_then(|account| self.account_picture_image(account));
        Some(
            Button::new("workspace-account-menu")
                .compact()
                .custom(nav_button)
                .map(|trigger| {
                    if let Some(account) = &active {
                        trigger.child(avatar(
                            &member_label(account.user_id(), None),
                            picture.clone(),
                            AvatarStyle::Compact,
                            palette,
                        ))
                    } else {
                        trigger.icon(IconName::User)
                    }
                })
                .track_focus(&self.account_menu_focus)
                .accessibility_label(trigger_label)
                .tooltip(title)
                .disabled(self.account_transition_in_progress())
                .dropdown_menu_with_anchor(anchor, move |menu, window, cx| {
                    let state = connection.read(cx);
                    let active = state.authenticated_account().cloned();
                    let picture = active
                        .as_ref()
                        .and_then(|account| state.account_picture_image(account));
                    let managed = state.managed_account();
                    let mut menu = menu
                        .accessibility_label(title)
                        .scrollable(true)
                        .action_context(menu_focus.clone())
                        .max_w(window.viewport_size().width - px(space::XL + space::LG));
                    if let Some(account) = &active {
                        menu = menu
                            .item(account_choice(account, picture.clone()).disabled(true))
                            .separator();
                    }
                    if let Some(account) = managed {
                        if state.profile.is_some() {
                            menu = menu
                                .label("Profile")
                                .item(account_dialog_item(
                                    "Edit display name",
                                    &connection,
                                    Some(account),
                                    Self::open_display_name,
                                ))
                                .item(account_dialog_item(
                                    "Edit profile picture",
                                    &connection,
                                    Some(account),
                                    Self::open_profile_picture,
                                ))
                                .separator();
                        }
                        menu = menu.label("Account");
                        if state.devices.is_some() {
                            menu = menu.item(account_dialog_item(
                                "Devices",
                                &connection,
                                Some(account),
                                Self::open_devices,
                            ));
                        }
                    }
                    menu = menu.item(account_dialog_item(
                        "Local Matrix data…",
                        &connection,
                        None,
                        Self::open_retained_data,
                    ));
                    if let Some(account) = managed.cloned() {
                        let connection = connection.clone();
                        menu = menu
                            .separator()
                            .item(PopupMenuItem::new("Sign out").on_click(move |_, _, cx| {
                                connection.update(cx, |view, cx| {
                                    if view.managed_account() == Some(&account) {
                                        view.sign_out(cx);
                                    }
                                });
                            }));
                    }
                    menu
                })
                .into_any_element(),
        )
    }

    pub(super) fn refresh_saved_accounts(&mut self, cx: &mut Context<Self>) {
        let Some(switcher) = &mut self.account_switcher else {
            return;
        };
        let get_accounts = switcher.directory.saved_accounts();
        switcher.loading = Some(cx.spawn(async move |connection, cx| {
            let result = get_accounts.await;
            let _ = connection.update(cx, |connection, cx| {
                if let Some(switcher) = &mut connection.account_switcher {
                    switcher.choices = Some(result);
                    switcher.loading = None;
                    cx.notify();
                }
            });
        }));
    }

    fn activate_saved_account(&mut self, account: AuthenticatedAccount, cx: &mut Context<Self>) {
        if self.authenticated_account() == Some(&account)
            || self.adding_account()
            || self.account_transition_in_progress()
        {
            return;
        }
        let Some(switcher) = &mut self.account_switcher else {
            return;
        };
        switcher.activation_failed = false;
        let activate = switcher.directory.activate_account(account);
        switcher.switching = Some(cx.spawn(async move |connection, cx| {
            let result = activate.await;
            let _ = connection.update(cx, |connection, cx| {
                if let Some(switcher) = &mut connection.account_switcher {
                    switcher.switching = None;
                    switcher.activation_failed = result.is_err();
                }
                if let Ok(account) = result {
                    connection.account_session_state = AccountSessionState::Authenticated(account);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(crate) fn begin_add_account(
        &mut self,
        return_focus: Option<FocusHandle>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.adding_account()
            || self.account_transition_in_progress()
            || window.has_active_dialog(cx)
        {
            return;
        }
        let return_focus = return_focus
            .or_else(|| {
                self.account_switcher
                    .as_ref()
                    .map(|switcher| switcher.focus.clone())
            })
            .unwrap_or_else(|| self.sign_in_focus.clone());
        if let Some(switcher) = &mut self.account_switcher {
            switcher.activation_failed = false;
        }
        // Keep the current workspace visible beneath the form until sign-in succeeds.
        self.session_before_add = Some(self.account_session_state.clone());
        self.account_session_state = AccountSessionState::Idle;
        self.reset_add_workspace_form(window, cx);
        return_focus.focus(window, cx);
        self.open_add_workspace_dialog(window, cx);
        let input_focus = self.homeserver_input.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| input_focus.focus(window, cx));
        cx.notify();
    }

    fn open_add_workspace_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
        let form = cx.entity();
        let title = if self.authenticated_account().is_some() {
            "Add a workspace"
        } else {
            "Sign in to Summit"
        };
        window.open_dialog(cx, move |dialog, _, _| {
            let closing = form.clone();
            let cancelling = form.clone();
            dialog
                .title(title)
                .centered()
                // This form moves back to the workspace on close. Do not
                // leave an animated copy of the same GPUI entity in the dialog.
                .entrance(DialogEntrance::None)
                .overlay_closable(false)
                .on_ok(|_, _, _| false)
                .on_cancel(move |_, window, cx| {
                    closing.update(cx, |form, cx| form.cancel_add_account(window, cx))
                })
                .child(form.clone())
                .footer(div().flex().justify_end().child(
                    Button::new("cancel-add-account").label("Cancel").on_click(
                        move |_, window, cx| {
                            if cancelling.update(cx, |form, cx| form.cancel_add_account(window, cx))
                            {
                                window.close_dialog(cx);
                            }
                        },
                    ),
                ))
        });
    }

    fn cancel_add_account(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(previous_session) = self.session_before_add.clone() else {
            return false;
        };
        if !self.cancel_sign_in(cx) {
            return false;
        }
        self.session_before_add = None;
        self.reset_add_workspace_form(window, cx);
        self.account_session_state = previous_session;
        cx.notify();
        true
    }

    fn reset_add_workspace_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.homeserver_request = None;
        self.homeserver_request_id = self.homeserver_request_id.wrapping_add(1);
        self.homeserver_state = HomeserverConnectionState::Idle;
        self.homeserver_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.username_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.password_input
            .update(cx, |input, cx| input.set_value("", window, cx));
    }
}

fn account_dialog_item(
    label: &'static str,
    connection: &Entity<WorkspaceConnection>,
    account: Option<&AuthenticatedAccount>,
    open: fn(&WorkspaceConnection, &mut Window, &mut Context<WorkspaceConnection>),
) -> PopupMenuItem {
    let connection = connection.clone();
    let account = account.cloned();
    PopupMenuItem::new(label).on_click(move |_, window: &mut Window, cx: &mut App| {
        let connection = connection.clone();
        let account = account.clone();
        // The menu restores its own focus on dismissal before the dialog takes focus.
        window.defer(cx, move |window, cx| {
            connection.update(cx, |view, cx| {
                // A deferred account action must still belong to the menu's account.
                if account
                    .as_ref()
                    .is_none_or(|account| view.managed_account() == Some(account))
                {
                    open(view, window, cx);
                }
            });
        });
    })
}

fn account_choice(
    account: &AuthenticatedAccount,
    picture: Option<Arc<RenderImage>>,
) -> PopupMenuItem {
    let user_id = account.user_id().to_owned();
    let homeserver = account.homeserver().to_owned();
    let label = format!("{user_id} · {homeserver}");
    let name = member_label(&user_id, None);
    PopupMenuItem::element(move |_, cx| {
        div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .items_center()
            .gap(px(space::SM))
            .py(px(space::XS))
            .child(avatar(
                &name,
                picture.clone(),
                AvatarStyle::Compact,
                color::for_dark_mode(cx.theme().is_dark()),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .flex()
                    .flex_col()
                    .child(div().truncate().child(user_id.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(typography::SECTION))
                            .text_color(cx.theme().muted_foreground)
                            .child(homeserver.clone()),
                    ),
            )
    })
    .accessibility_label(label)
}
