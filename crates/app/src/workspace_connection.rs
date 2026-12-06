mod account_picture;
mod account_switcher;
mod devices_dialog;
mod display_name_dialog;
mod incoming_verifications;
mod message_alerts;
pub(crate) use message_alerts::MessageAlertControls;
mod notification_menu;
mod notification_schedule_dialog;
mod profile_identity;
mod profile_picture_dialog;
mod profile_status_dialog;
mod retained_data_dialog;
mod working_hours_control;

use std::{future::Future, rc::Rc};

use gpui_kit::{
    Context, Entity, FocusHandle, Focusable, IntoElement, Render, Subscription, Task,
    TestSupportExt as _, Window,
    component::{
        ActiveTheme as _, WindowExt as _,
        input::{InputEvent, InputState},
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{
    AccountDevices, AccountPresence, AccountProfile, AuthenticatedAccount, CancelSsoRedirect,
    DeviceVerifier, HomeserverDiscovery, LocalMatrixData, PasswordAuthenticator,
    PasswordSignInError, PasswordSignInRequest, SessionSignOut, SignInAttempt, SignInProvider,
    SsoAuthenticator, SsoSignInOutcome,
};

use crate::{
    AccountSessionServices,
    account_session_state::AccountSessionState,
    design::{
        components::{
            AccountSessionActions, AccountSessionPanelConfig, LocalDataAction,
            SubmitPasswordSignIn, SubmitSignOut, account_session_panel, homeserver_connection,
        },
        tokens::{breakpoint, color, space, typography},
    },
    homeserver_connection_state::HomeserverConnectionState,
};
use account_switcher::AccountSwitcher;
use incoming_verifications::IncomingVerifications;
use message_alerts::MessageAlerts;

enum PendingSignIn {
    Authenticating {
        attempt: SignInAttempt,
        _task: Task<()>,
    },
    BrowserRedirect(CancelSsoRedirect),
}

enum SignInResult {
    Session(AccountSessionState),
    BrowserRedirect(CancelSsoRedirect),
}

pub(crate) struct WorkspaceConnection {
    homeserver_discovery: Rc<dyn HomeserverDiscovery>,
    homeserver_input: Entity<InputState>,
    _homeserver_submit: Subscription,
    homeserver_state: HomeserverConnectionState,
    homeserver_request: Option<Task<()>>,
    homeserver_request_id: u64,
    password_authenticator: Rc<dyn PasswordAuthenticator>,
    sso_authenticator: Option<Rc<dyn SsoAuthenticator>>,
    username_input: Entity<InputState>,
    password_input: Entity<InputState>,
    account_session_state: AccountSessionState,
    // Retaining the task ties restore cancellation to the owning connection.
    _session_restore_request: Option<Task<()>>,
    session_sign_out: Rc<dyn SessionSignOut>,
    sign_out_request: Option<Task<()>>,
    local_matrix_data: Rc<dyn LocalMatrixData>,
    sign_in_request: Option<PendingSignIn>,
    sign_in_request_id: u64,
    account_switcher: Option<AccountSwitcher>,
    account_menu_focus: FocusHandle,
    sign_in_focus: FocusHandle,
    profile: Option<Rc<dyn AccountProfile>>,
    presence: Option<Rc<dyn AccountPresence>>,
    account_picture: account_picture::AccountPictures,
    _account_picture_scope: Option<Subscription>,
    devices: Option<Rc<dyn AccountDevices>>,
    device_verifier: Option<Rc<dyn DeviceVerifier>>,
    incoming_verifications: Option<IncomingVerifications>,
    _verification_scope: Option<Subscription>,
    message_alerts: Option<MessageAlerts>,
    _message_alert_account: Option<Subscription>,
    session_before_add: Option<AccountSessionState>,
}

impl WorkspaceConnection {
    pub(crate) fn new(
        homeserver_discovery: Rc<dyn HomeserverDiscovery>,
        account_session_services: AccountSessionServices,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let AccountSessionServices {
            password_authenticator,
            sso_authenticator,
            session_restorer,
            session_sign_out,
            local_matrix_data,
            account_directory,
            profile,
            presence,
            devices,
            device_verifier,
            message_alerts,
            ..
        } = account_session_services;
        let homeserver_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("matrix.example.com"));
        let homeserver_submit =
            cx.subscribe_in(&homeserver_input, window, |view, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    view.connect_homeserver(window, cx);
                }
            });
        let username_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("@you:example.org or username"));
        let password_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Password")
                .masked(true)
        });
        let verification_scope = device_verifier
            .as_ref()
            .map(|_| cx.observe_self(|connection, cx| connection.track_verification_account(cx)));
        let message_alert_account = message_alerts
            .as_ref()
            .map(|_| cx.observe_self(|connection, cx| connection.track_message_alert_account(cx)));
        let account_picture_scope = profile
            .as_ref()
            .map(|_| cx.observe_self(|connection, cx| connection.track_account_picture(cx)));
        let session_restore_request = Some(cx.spawn(async move |connection, cx| {
            let result = session_restorer.restore().await;
            let _ = connection.update(cx, |connection, cx| {
                connection.account_session_state = match result {
                    Ok(Some(account)) => AccountSessionState::Authenticated(account),
                    Ok(None) => AccountSessionState::Idle,
                    Err(error) => AccountSessionState::RestoreFailed(error),
                };
                connection.refresh_saved_accounts(cx);
                cx.notify();
            });
        }));

        Self {
            homeserver_discovery,
            homeserver_input,
            _homeserver_submit: homeserver_submit,
            homeserver_state: HomeserverConnectionState::Idle,
            homeserver_request: None,
            homeserver_request_id: 0,
            password_authenticator,
            sso_authenticator,
            username_input,
            password_input,
            account_session_state: AccountSessionState::Restoring,
            _session_restore_request: session_restore_request,
            session_sign_out,
            sign_out_request: None,
            local_matrix_data,
            sign_in_request: None,
            sign_in_request_id: 0,
            account_switcher: account_directory
                .map(|directory| AccountSwitcher::new(directory, cx.focus_handle())),
            account_menu_focus: cx.focus_handle(),
            sign_in_focus: cx.focus_handle(),
            profile,
            presence,
            account_picture: account_picture::AccountPictures::default(),
            _account_picture_scope: account_picture_scope,
            devices,
            device_verifier,
            incoming_verifications: None,
            _verification_scope: verification_scope,
            message_alerts: message_alerts.map(MessageAlerts::new),
            _message_alert_account: message_alert_account,
            session_before_add: None,
        }
    }

    pub(crate) fn authenticated_account(&self) -> Option<&AuthenticatedAccount> {
        match self.workspace_session() {
            AccountSessionState::Authenticated(account)
            | AccountSessionState::SignOutFailed(account, _) => Some(account),
            _ => None,
        }
    }

    fn workspace_session(&self) -> &AccountSessionState {
        self.session_before_add
            .as_ref()
            .unwrap_or(&self.account_session_state)
    }

    pub(crate) fn adding_account(&self) -> bool {
        self.session_before_add.is_some()
    }

    fn managed_account(&self) -> Option<&AuthenticatedAccount> {
        if self.adding_account()
            || self.sign_out_request.is_some()
            || self
                .account_switcher
                .as_ref()
                .is_some_and(AccountSwitcher::busy)
        {
            return None;
        }
        self.authenticated_account()
    }

    fn connect_homeserver(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.adding_account() || !self.cancel_sign_in(cx) {
            return;
        }
        self.username_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.password_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        let input = self.homeserver_input.read(cx).value().to_string();
        let discovery = self.homeserver_discovery.clone();
        self.homeserver_request_id = self.homeserver_request_id.wrapping_add(1);
        let request_id = self.homeserver_request_id;
        self.homeserver_state = HomeserverConnectionState::Checking;
        cx.notify();

        // Replacing the owned GPUI task cancels an older request. The request id
        // also rejects a result that completes while cancellation is observed.
        self.homeserver_request = Some(cx.spawn(async move |connection, cx| {
            let result = discovery.discover(input).await;
            let _ = connection.update(cx, |connection, cx| {
                if connection.homeserver_request_id != request_id {
                    return;
                }
                connection.homeserver_state = result.into();
                cx.notify();
            });
        }));
    }

    fn cancel_sign_in(&mut self, cx: &mut Context<Self>) -> bool {
        let cancelled = match &self.sign_in_request {
            Some(PendingSignIn::Authenticating { attempt, .. }) => attempt.try_cancel(),
            Some(PendingSignIn::BrowserRedirect(cancel)) => match cancel() {
                Ok(()) => true,
                Err(_) => {
                    self.account_session_state = AccountSessionState::SsoRedirectCancellationFailed;
                    cx.notify();
                    false
                }
            },
            None => true,
        };
        if !cancelled {
            return false;
        }
        self.sign_in_request_id = self.sign_in_request_id.wrapping_add(1);
        self.sign_in_request = None;
        self.account_session_state = AccountSessionState::Idle;
        true
    }

    fn sign_in_with_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_start_sign_in() {
            return;
        }

        let Some(homeserver) = self.password_homeserver().map(str::to_owned) else {
            self.account_session_state =
                AccountSessionState::PasswordFailed(PasswordSignInError::UnsupportedServer);
            cx.notify();
            return;
        };
        let request = PasswordSignInRequest::new(
            homeserver,
            self.username_input.read(cx).value().to_string(),
            self.password_input.read(cx).value().to_string(),
        );
        let request = match request {
            Ok(request) => request,
            Err(error) => {
                self.account_session_state = AccountSessionState::PasswordFailed(error);
                cx.notify();
                return;
            }
        };

        // The adapter owns the request copy from here; clear the presentation
        // state immediately so a secret is not retained after submission.
        self.password_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        let authenticator = self.password_authenticator.clone();
        let attempt = request.attempt().clone();
        self.start_sign_in(
            AccountSessionState::SigningIn,
            attempt,
            async move {
                SignInResult::Session(match authenticator.authenticate(request).await {
                    Ok(account) => AccountSessionState::Authenticated(account),
                    Err(error) => AccountSessionState::PasswordFailed(error),
                })
            },
            window,
            cx,
        );
    }

    fn sign_in_with_sso(
        &mut self,
        provider_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_start_sign_in() {
            return;
        }
        let Some((homeserver, providers)) = self.sso_methods() else {
            return;
        };
        let advertised = match provider_id.as_deref() {
            Some(id) => providers.iter().any(|provider| provider.id() == id),
            None => providers.is_empty(),
        };
        if !advertised {
            return;
        }
        let Some(authenticator) = self.sso_authenticator.clone() else {
            return;
        };
        let homeserver = homeserver.to_owned();
        self.password_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        let attempt = SignInAttempt::default();
        let browser_attempt = attempt.clone();
        self.start_sign_in(
            AccountSessionState::SigningInWithSso,
            attempt,
            async move {
                let result = match authenticator
                    .authenticate_sso(homeserver, provider_id, browser_attempt)
                    .await
                {
                    Ok(SsoSignInOutcome::Authenticated(account)) => {
                        AccountSessionState::Authenticated(account)
                    }
                    Ok(SsoSignInOutcome::Redirecting(cancel)) => {
                        return SignInResult::BrowserRedirect(cancel);
                    }
                    Err(error) => AccountSessionState::SsoFailed(error),
                };
                SignInResult::Session(result)
            },
            window,
            cx,
        );
    }

    fn start_sign_in(
        &mut self,
        pending: AccountSessionState,
        attempt: SignInAttempt,
        operation: impl Future<Output = SignInResult> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sign_in_request_id = self.sign_in_request_id.wrapping_add(1);
        let request_id = self.sign_in_request_id;
        self.account_session_state = pending;
        cx.notify();
        let task = cx.spawn_in(window, async move |connection, cx| {
            let result = operation.await;
            let _ = connection.update_in(cx, |connection, window, cx| {
                if connection.sign_in_request_id != request_id {
                    return;
                }
                let result = match result {
                    SignInResult::Session(result) => result,
                    SignInResult::BrowserRedirect(cancel) => {
                        connection.sign_in_request = Some(PendingSignIn::BrowserRedirect(cancel));
                        return;
                    }
                };
                connection.sign_in_request = None;
                let close_add_workspace = if matches!(result, AccountSessionState::Authenticated(_))
                {
                    connection.refresh_saved_accounts(cx);
                    connection.session_before_add.take().is_some()
                } else {
                    false
                };
                connection.account_session_state = result;
                if close_add_workspace {
                    window.close_dialog(cx);
                }
                cx.notify();
            });
        });
        self.sign_in_request = Some(PendingSignIn::Authenticating {
            attempt,
            _task: task,
        });
    }

    fn can_start_sign_in(&self) -> bool {
        self.adding_account()
            && matches!(
                self.account_session_state,
                AccountSessionState::Idle
                    | AccountSessionState::PasswordSelected
                    | AccountSessionState::PasswordFailed(_)
                    | AccountSessionState::SsoFailed(_)
            )
    }

    fn sign_out(&mut self, cx: &mut Context<Self>) {
        if self.sign_out_request.is_some()
            || self
                .account_switcher
                .as_ref()
                .is_some_and(AccountSwitcher::busy)
        {
            return;
        }
        let account = match &self.account_session_state {
            AccountSessionState::Authenticated(account)
            | AccountSessionState::SignOutFailed(account, _) => account.clone(),
            _ => return,
        };
        self.account_session_state = AccountSessionState::SigningOut;
        cx.notify();
        let session_sign_out = self.session_sign_out.clone();
        self.sign_out_request = Some(cx.spawn(async move |connection, cx| {
            let result = session_sign_out.sign_out().await;
            let _ = connection.update(cx, |connection, cx| {
                connection.sign_out_request = None;
                connection.account_session_state = match result {
                    Ok(outcome) => {
                        connection.refresh_saved_accounts(cx);
                        AccountSessionState::SignedOut(outcome)
                    }
                    Err(error) => AccountSessionState::SignOutFailed(account, error),
                };
                cx.notify();
            });
        }));
    }

    fn password_homeserver(&self) -> Option<&str> {
        let prefer_sso = self.sso_methods().is_some()
            && !matches!(
                self.account_session_state,
                AccountSessionState::PasswordSelected
                    | AccountSessionState::SsoFailed(_)
                    | AccountSessionState::PasswordFailed(_)
                    | AccountSessionState::SigningIn
            );
        if prefer_sso {
            return None;
        }
        self.discovered_password_homeserver()
    }

    fn discovered_password_homeserver(&self) -> Option<&str> {
        match &self.homeserver_state {
            HomeserverConnectionState::Available(result)
                if result
                    .sign_in_capabilities()
                    .is_some_and(|capabilities| capabilities.password_supported()) =>
            {
                Some(result.resolved_homeserver())
            }
            _ => None,
        }
    }

    fn can_choose_password(&self) -> bool {
        self.adding_account()
            && self.account_session_state == AccountSessionState::Idle
            && self.sso_methods().is_some()
            && self.discovered_password_homeserver().is_some()
    }

    fn sso_methods(&self) -> Option<(&str, &[SignInProvider])> {
        self.sso_authenticator.as_ref()?;
        let HomeserverConnectionState::Available(result) = &self.homeserver_state else {
            return None;
        };
        let capabilities = result.sign_in_capabilities()?;
        capabilities.sso_supported().then(|| {
            (
                result.resolved_homeserver(),
                capabilities.identity_providers(),
            )
        })
    }
}

impl Render for WorkspaceConnection {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let adding_account = self.adding_account();
        let is_narrow = adding_account || window.viewport_size().width < px(breakpoint::NARROW);
        let palette = color::for_dark_mode(cx.theme().is_dark());
        let (password_sign_in_available, sso_methods) = if adding_account {
            (
                self.password_homeserver().is_some(),
                self.sso_methods().map(|(_, providers)| providers.to_vec()),
            )
        } else {
            (false, None)
        };
        let signed_in = matches!(
            self.account_session_state,
            AccountSessionState::Authenticated(_)
        );
        let show_account_session = !signed_in
            && (password_sign_in_available
                || sso_methods.is_some()
                || !matches!(self.account_session_state, AccountSessionState::Idle));
        let entity = cx.entity();
        let on_choose_password: Option<SubmitPasswordSignIn> =
            self.can_choose_password().then(|| {
                Rc::new(move |window: &mut Window, cx: &mut gpui_kit::App| {
                    entity.update(cx, |connection, cx| {
                        if connection.can_choose_password() {
                            connection.account_session_state =
                                AccountSessionState::PasswordSelected;
                            connection
                                .username_input
                                .read(cx)
                                .focus_handle(cx)
                                .focus(window, cx);
                            cx.notify();
                        }
                    });
                }) as SubmitPasswordSignIn
            });
        let entity = cx.entity();
        let on_sso_sign_in = Rc::new(
            move |provider_id, window: &mut Window, cx: &mut gpui_kit::App| {
                entity.update(cx, |connection, cx| {
                    connection.sign_in_with_sso(provider_id, window, cx)
                });
            },
        );
        let entity = cx.entity();
        let on_cancel_sso = Rc::new(move |_: &mut Window, cx: &mut gpui_kit::App| {
            entity.update(cx, |connection, cx| {
                if connection.account_session_state.has_pending_sso()
                    && connection.cancel_sign_in(cx)
                {
                    cx.notify();
                }
            });
        });
        let entity = cx.entity();
        let on_connect = Rc::new(move |window: &mut Window, cx: &mut gpui_kit::App| {
            entity.update(cx, |connection, cx| {
                connection.connect_homeserver(window, cx)
            });
        });
        let entity = cx.entity();
        let on_password_sign_in: SubmitPasswordSignIn =
            Rc::new(move |window: &mut Window, cx: &mut gpui_kit::App| {
                entity.update(cx, |connection, cx| {
                    connection.sign_in_with_password(window, cx)
                });
            });
        let entity = cx.entity();
        let on_sign_out: SubmitSignOut = Rc::new(move |_: &mut Window, cx: &mut gpui_kit::App| {
            entity.update(cx, |connection, cx| connection.sign_out(cx));
        });
        let entity = cx.entity();
        let on_local_matrix_data: LocalDataAction =
            Rc::new(move |window: &mut Window, cx: &mut gpui_kit::App| {
                entity.update(cx, |connection, cx| {
                    connection.open_retained_data(window, cx)
                });
            });

        div()
            .w_full()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .when(
                self.account_switcher
                    .as_ref()
                    .is_some_and(|switcher| switcher.activation_failed),
                |pane| {
                    pane.child(
                        div()
                            .id("account-activation-failed")
                            .test_support()
                            .aria_label("Could not open that Matrix account")
                            .px(px(space::LG))
                            .py(px(space::SM))
                            .bg(rgb(palette.danger_soft))
                            .text_color(rgb(palette.danger))
                            .text_size(px(typography::META))
                            .child("Could not open that Matrix account"),
                    )
                },
            )
            .when(adding_account, |pane| {
                pane.child(homeserver_connection(
                    self.homeserver_input.clone(),
                    self.homeserver_state.clone(),
                    is_narrow,
                    on_connect,
                    palette,
                ))
            })
            .when(
                password_sign_in_available && sso_methods.is_none(),
                |pane| {
                    pane.child(
                        div()
                            .px(px(space::LG))
                            .pt(px(space::SM))
                            .text_size(px(typography::SECTION))
                            .text_color(rgb(palette.text_muted))
                            .child(
                                "Browser sign-in isn’t available here. Use your Matrix password.",
                            ),
                    )
                },
            )
            .children(show_account_session.then(|| {
                account_session_panel(
                    self.username_input.clone(),
                    self.password_input.clone(),
                    AccountSessionPanelConfig {
                        state: self.account_session_state.clone(),
                        password_sign_in_available,
                        sso_providers: sso_methods,
                        narrow: is_narrow,
                        palette,
                    },
                    AccountSessionActions {
                        submit_password: on_password_sign_in,
                        choose_password: on_choose_password,
                        submit_sso: on_sso_sign_in,
                        cancel_sso: on_cancel_sso,
                        sign_out: on_sign_out,
                        open_local_data: on_local_matrix_data,
                    },
                )
            }))
            .children(self.verification_notice(palette, cx))
    }
}
