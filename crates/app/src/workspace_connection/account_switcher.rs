use std::{rc::Rc, sync::Arc};

use gpui_kit::{
    Anchor, AnyElement, App, Context, Div, Entity, FocusHandle, Focusable, FontWeight, IntoElement,
    RenderImage, Task, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Side, WindowExt as _,
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
        dialog::DialogEntrance,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AccountDirectory, AuthenticatedAccount, SessionRestoreError, member_label,
};

use super::{AccountSessionState, WorkspaceConnection, profile_identity::ProfileIdentity};
use crate::{
    design::{
        components::{AvatarStyle, avatar},
        tokens::{breakpoint, color, dimension, radius, space, typography},
    },
    focus_mode::FocusMode,
    homeserver_connection_state::HomeserverConnectionState,
    workspace_screen::OpenPreferences,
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
    pub(crate) fn workspace_name(account: &AuthenticatedAccount) -> &str {
        account
            .homeserver()
            .trim_start_matches("https://")
            .trim_end_matches('/')
    }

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
                .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, window, cx| {
                    // Photo updates only redraw the existing rows, preserving the
                    // menu's selected item and keyboard focus.
                    cx.observe(&connection, |_, _, cx| cx.notify()).detach();
                    let state = connection.read(cx);
                    let active = state.authenticated_account();
                    let choices = state
                        .account_switcher
                        .as_ref()
                        .and_then(|switcher| switcher.choices.as_ref());
                    let width = (window.viewport_size().width - px(space::XL + space::LG))
                        .clamp(px(1.), px(dimension::WORKSPACE_PICKER_WIDTH));
                    let workspace_item = |account: &AuthenticatedAccount| {
                        let connection = connection.clone();
                        let identity = account.clone();
                        account_choice(
                            Self::workspace_name(account),
                            account.user_id(),
                            move |cx| connection.read(cx).workspace_picture(&identity),
                            AvatarStyle::Workspace,
                            || None,
                        )
                        .checked(active == Some(account))
                    };
                    let mut menu = menu
                        .accessibility_label("Workspaces")
                        .action_context(menu_focus.clone())
                        .check_side(Side::Right)
                        .scrollable(true)
                        .min_w(width)
                        .max_w(width);
                    if let Some(account) = active
                        && !matches!(choices, Some(Ok(accounts)) if accounts.contains(account))
                    {
                        menu = menu
                            .item(workspace_item(account).disabled(true))
                            .separator();
                    }
                    match choices {
                        Some(Ok(accounts)) => {
                            for account in accounts {
                                let item = workspace_item(account);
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
                        PopupMenuItem::element(|_, cx| {
                            let palette = color::for_dark_mode(cx.theme().is_dark());
                            let icon = div()
                                .size(px(dimension::WORKSPACE_MARK))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(radius::MD))
                                .bg(rgb(palette.accent_soft))
                                .text_color(rgb(palette.accent))
                                .child(Icon::new(IconName::Plus).size(px(dimension::RAIL_ICON)));
                            account_menu_row(icon, "Add workspace", None, None, cx)
                        })
                        .accessibility_label("Add workspace")
                        .on_click(
                            move |_, window: &mut Window, cx: &mut App| add_account(window, cx),
                        ),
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
        let on_rail = anchor == Anchor::BottomLeft;
        Some(
            Button::new("workspace-account-menu")
                .compact()
                .custom(nav_button)
                .when(on_rail, |trigger| {
                    trigger.size(px(dimension::WORKSPACE_MARK + 4.)).p_0()
                })
                .map(|trigger| {
                    if let Some(account) = &active {
                        trigger.child(avatar(
                            &member_label(account.user_id(), None),
                            picture.clone(),
                            if on_rail {
                                AvatarStyle::Workspace
                            } else {
                                AvatarStyle::Compact
                            },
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
                    let scope = state.managed_account().cloned().zip(state.presence.clone());
                    let identity = scope.map(|(account, presence)| {
                        let load = presence.load_presence(account.clone());
                        cx.new(|cx| ProfileIdentity::new(&connection, account, load, cx))
                    });
                    if let Some((before, refresh)) =
                        connection.read(cx).cached_alert_permission_refresh()
                    {
                        let connection = connection.clone();
                        let menu_focus = menu_focus.clone();
                        let identity = identity.as_ref().map(Entity::downgrade);
                        cx.spawn_in(window, async move |menu, cx| {
                            // Refresh cached permissions while the menu is live. Avoid
                            // resetting keyboard selection when nothing changed.
                            if refresh.await != before {
                                let _ = menu.update_in(cx, |menu, window, cx| {
                                    // Rebuild drops the old row before constructing the new one.
                                    let identity = identity.and_then(|identity| identity.upgrade());
                                    menu.rebuild(window, cx, |menu, window, cx| {
                                        Self::build_account_menu(
                                            menu,
                                            &connection,
                                            title,
                                            &menu_focus,
                                            identity,
                                            window,
                                            cx,
                                        )
                                    });
                                });
                            }
                        })
                        .detach();
                    }
                    Self::build_account_menu(
                        menu,
                        &connection,
                        title,
                        &menu_focus,
                        identity,
                        window,
                        cx,
                    )
                })
                .into_any_element(),
        )
    }

    fn build_account_menu(
        menu: PopupMenu,
        connection: &Entity<Self>,
        title: &'static str,
        menu_focus: &FocusHandle,
        identity: Option<Entity<ProfileIdentity>>,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let state = connection.read(cx);
        let active = state.authenticated_account().cloned();
        let picture = active
            .as_ref()
            .and_then(|account| state.account_picture_image(account));
        let managed = state.managed_account().cloned();
        let notification_summary = state.message_alert_summary();
        let has_profile = state.profile.is_some();
        let has_devices = state.devices.is_some();
        let width = window.viewport_size().width;
        let edge_clearance = px(space::XL + space::LG);
        // Keep both levels inside the viewport when the profile trigger
        // is on the narrow sidebar's trailing edge.
        let nested_width = (managed.is_some() && width < px(breakpoint::NARROW))
            .then(|| (width / 2. - px(space::MD)).max(px(0.)));
        let mut menu = menu
            .accessibility_label(title)
            .scrollable(true)
            .action_context(menu_focus.clone())
            .max_w(nested_width.unwrap_or(width - edge_clearance));
        if let Some(account) = &active {
            menu = menu
                .item(
                    account_choice(
                        account.user_id(),
                        account.homeserver(),
                        move |_| picture.clone(),
                        AvatarStyle::Compact,
                        move || identity.clone().map(IntoElement::into_any_element),
                    )
                    .disabled(true),
                )
                .separator();
        }
        if let Some(account) = managed.as_ref() {
            if state.presence.is_some() {
                menu = menu.item(account_dialog_item(
                    "Edit status…",
                    connection,
                    Some(account),
                    Self::open_profile_status,
                ));
            }
            let alerts = connection.clone();
            let alert_account = account.clone();
            menu = menu
                .submenu(
                    format!("Notifications · {notification_summary}"),
                    window,
                    cx,
                    move |menu, _, cx| {
                        let menu = menu.when_some(nested_width, |menu, width| menu.max_w(width));
                        WorkspaceConnection::notification_menu(
                            menu,
                            &alerts,
                            &alert_account,
                            nested_width,
                            cx,
                        )
                    },
                )
                .separator();
            if has_profile {
                menu = menu
                    .label("Profile")
                    .item(account_dialog_item(
                        "Edit display name",
                        connection,
                        Some(account),
                        Self::open_display_name,
                    ))
                    .item(account_dialog_item(
                        "Edit profile picture",
                        connection,
                        Some(account),
                        Self::open_profile_picture,
                    ));
            }
            menu = menu.item(PopupMenuItem::new("Preferences").action(Box::new(OpenPreferences)));
        }
        let focus_active = FocusMode::is_active(cx);
        menu = menu
            .item(
                PopupMenuItem::new(if focus_active {
                    "Turn off Focus mode"
                } else {
                    "Focus mode"
                })
                .icon(IconName::Moon)
                .checked(focus_active)
                .on_click(|_, _, cx| {
                    if FocusMode::is_active(cx) {
                        FocusMode::stop(cx);
                    } else {
                        FocusMode::start(cx);
                    }
                }),
            )
            .separator();
        if let Some(account) = managed.as_ref() {
            menu = menu.label("Account");
            if has_devices {
                menu = menu.item(account_dialog_item(
                    "Devices",
                    connection,
                    Some(account),
                    Self::open_devices,
                ));
            }
        }
        menu = menu.item(account_dialog_item(
            "Local Matrix data…",
            connection,
            None,
            Self::open_retained_data,
        ));
        if let Some(account) = managed {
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
    }

    pub(super) fn refresh_saved_accounts(&mut self, cx: &mut Context<Self>) {
        let Some(switcher) = &mut self.account_switcher else {
            return;
        };
        let get_accounts = switcher.directory.saved_accounts();
        switcher.loading = Some(cx.spawn(async move |connection, cx| {
            let result = get_accounts.await;
            let _ = connection.update(cx, |connection, cx| {
                if let Ok(accounts) = &result {
                    connection.restore_workspace_pictures(accounts, cx);
                }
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

pub(super) fn account_dialog_item(
    label: &'static str,
    connection: &Entity<WorkspaceConnection>,
    account: Option<&AuthenticatedAccount>,
    open: impl Fn(&WorkspaceConnection, &mut Window, &mut Context<WorkspaceConnection>)
    + Clone
    + 'static,
) -> PopupMenuItem {
    let connection = connection.clone();
    let account = account.cloned();
    PopupMenuItem::new(label).on_click(move |_, window: &mut Window, cx: &mut App| {
        let connection = connection.clone();
        let account = account.clone();
        let open = open.clone();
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
    title: &str,
    subtitle: &str,
    picture: impl Fn(&App) -> Option<Arc<RenderImage>> + 'static,
    style: AvatarStyle<'static>,
    detail: impl Fn() -> Option<AnyElement> + 'static,
) -> PopupMenuItem {
    let title = title.to_owned();
    let subtitle = subtitle.to_owned();
    let label = format!("{title} · {subtitle}");
    PopupMenuItem::element(move |_, cx| {
        account_menu_row(
            avatar(
                &title,
                picture(cx),
                style,
                color::for_dark_mode(cx.theme().is_dark()),
            ),
            &title,
            Some(&subtitle),
            detail(),
            cx,
        )
    })
    .accessibility_label(label)
}

fn account_menu_row(
    mark: Div,
    title: &str,
    subtitle: Option<&str>,
    detail: Option<AnyElement>,
    cx: &App,
) -> Div {
    div()
        .flex_1()
        .min_w(px(0.))
        .flex()
        .items_center()
        .gap(px(space::SM))
        .py(px(space::XS))
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_owned()),
                )
                .when_some(subtitle, |text, subtitle| {
                    text.child(
                        div()
                            .truncate()
                            .text_size(px(typography::SECTION))
                            .text_color(cx.theme().muted_foreground)
                            .child(subtitle.to_owned()),
                    )
                })
                .children(detail),
        )
}
