use std::rc::Rc;

use gpui_kit::component::{
    Disableable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputContentType, InputState},
};
use gpui_kit::{
    App, Entity, FontWeight, IntoElement, Role, TestSupportExt as _, Window, div, prelude::*, px,
    rgb,
};
use matrix_workspace_core::{
    PasswordSignInError, RemoteSignOutStatus, SessionRestoreError, SignInProvider, SignOutError,
    SsoSignInError,
};

use crate::{
    account_session_state::AccountSessionState,
    design::tokens::{color::Palette, space, typography},
};

pub type SubmitPasswordSignIn = Rc<dyn Fn(&mut Window, &mut App)>;
pub type SubmitSignOut = Rc<dyn Fn(&mut Window, &mut App)>;
pub type LocalDataAction = Rc<dyn Fn(&mut Window, &mut App)>;
pub(crate) type SubmitSso = Rc<dyn Fn(Option<String>, &mut Window, &mut App)>;

pub(crate) struct AccountSessionActions {
    pub(crate) submit_password: SubmitPasswordSignIn,
    pub(crate) choose_password: Option<SubmitPasswordSignIn>,
    pub(crate) submit_sso: SubmitSso,
    pub(crate) cancel_sso: LocalDataAction,
    pub(crate) sign_out: SubmitSignOut,
    pub(crate) open_local_data: LocalDataAction,
}

pub(crate) struct AccountSessionPanelConfig {
    pub(crate) state: AccountSessionState,
    pub(crate) password_sign_in_available: bool,
    /// An empty list offers the homeserver's generic SSO redirect.
    pub(crate) sso_providers: Option<Vec<SignInProvider>>,
    pub(crate) narrow: bool,
    pub(crate) palette: Palette,
}

pub fn account_session_panel(
    username: Entity<InputState>,
    password: Entity<InputState>,
    config: AccountSessionPanelConfig,
    actions: AccountSessionActions,
) -> impl IntoElement {
    let AccountSessionPanelConfig {
        state,
        password_sign_in_available,
        sso_providers,
        narrow,
        palette,
    } = config;
    let AccountSessionActions {
        submit_password: on_submit,
        choose_password: on_choose_password,
        submit_sso: on_submit_sso,
        cancel_sso: on_cancel_sso,
        sign_out: on_sign_out,
        open_local_data: on_local_data,
    } = actions;
    let signing_in = state == AccountSessionState::SigningIn;
    let waiting_for_browser = state.has_pending_sso();
    let sign_in_busy = signing_in || waiting_for_browser;
    let restoring = state == AccountSessionState::Restoring;
    let authenticated = matches!(
        state,
        AccountSessionState::Authenticated(_) | AccountSessionState::SignOutFailed(_, _)
    );
    let signing_out = state == AccountSessionState::SigningOut;
    let show_password_form =
        password_sign_in_available && !authenticated && !restoring && !signing_out;
    let (symbol, status, status_color) =
        status_content(&state, password_sign_in_available, palette);

    div()
        .id("account-session")
        .test_support()
        .px(px(if narrow { space::LG } else { space::XXL }))
        .py(px(space::MD))
        .flex()
        .flex_col()
        .gap(px(space::SM))
        .border_b_1()
        .border_color(rgb(palette.border))
        .bg(rgb(palette.surface))
        .child(
            div()
                .text_size(px(typography::META))
                .font_weight(FontWeight::SEMIBOLD)
                .child(if authenticated || signing_out {
                    "Matrix account"
                } else {
                    "Sign in with a Matrix account"
                }),
        )
        .child(
            div()
                .id("account-session-status")
                .test_support()
                .role(Role::Status)
                .aria_label(status.clone())
                .flex()
                .min_w(px(0.))
                .gap(px(space::XS))
                .text_size(px(typography::SECTION))
                .text_color(rgb(status_color))
                .child(div().flex_shrink_0().child(symbol))
                .child(div().min_w(px(0.)).child(status)),
        )
        .when(show_password_form, |panel| {
            panel.child(
                div()
                    .w_full()
                    .flex()
                    .when(narrow, |row| row.flex_col())
                    .items_center()
                    .when(narrow, |row| row.items_stretch())
                    .gap(px(space::SM))
                    .child(
                        Input::new(&username)
                            .id("matrix-username")
                            .aria_label("Matrix username")
                            .content_type(InputContentType::Username)
                            .disabled(sign_in_busy)
                            .w_full(),
                    )
                    .child(
                        Input::new(&password)
                            .id("matrix-password")
                            .aria_label("Matrix password")
                            .content_type(InputContentType::Password)
                            .mask_toggle()
                            .disabled(sign_in_busy)
                            .w_full(),
                    )
                    .child(
                        Button::new("matrix-password-sign-in")
                            .primary()
                            .disabled(sign_in_busy)
                            .label(if signing_in {
                                "Signing in…"
                            } else {
                                "Sign in"
                            })
                            .on_click(move |_, window, cx| on_submit(window, cx)),
                    ),
            )
        })
        .children(
            sso_providers
                .filter(|_| !authenticated && !restoring && !signing_out)
                .map(|providers| {
                    let methods: Vec<_> = if providers.is_empty() {
                        vec![(None, "Continue in browser".to_owned())]
                    } else {
                        providers
                            .into_iter()
                            .map(|provider| {
                                (
                                    Some(provider.id().to_owned()),
                                    format!("Continue with {}", provider.name()),
                                )
                            })
                            .collect()
                    };
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(space::SM))
                        .children(methods.into_iter().enumerate().map(
                            |(index, (provider, label))| {
                                let on_submit = on_submit_sso.clone();
                                Button::new(("matrix-sso-sign-in", index))
                                    .disabled(sign_in_busy)
                                    .label(label)
                                    .on_click(move |_, window, cx| {
                                        on_submit(provider.clone(), window, cx)
                                    })
                            },
                        ))
                        .children(on_choose_password.map(|choose_password| {
                            Button::new("matrix-choose-password")
                                .ghost()
                                .label("Use a Matrix password")
                                .on_click(move |_, window, cx| choose_password(window, cx))
                        }))
                        .when(waiting_for_browser, |row| {
                            row.child(
                                Button::new("matrix-cancel-sso")
                                    .label("Cancel browser sign-in")
                                    .on_click(move |_, window, cx| on_cancel_sso(window, cx)),
                            )
                        })
                }),
        )
        .when(authenticated || signing_out, |panel| {
            panel.child(
                div().flex().flex_shrink_0().child(
                    Button::new("matrix-sign-out")
                        .compact()
                        .disabled(signing_out)
                        .label(if signing_out {
                            "Signing out…"
                        } else {
                            "Sign out"
                        })
                        .on_click(move |_, window, cx| on_sign_out(window, cx)),
                ),
            )
        })
        .when(
            matches!(state, AccountSessionState::SignedOut(_)),
            |panel| {
                panel.child(
                    div().flex().child(
                        Button::new("matrix-request-local-data-removal")
                            .compact()
                            .label("Local Matrix data…")
                            .on_click(move |_, window, cx| on_local_data(window, cx)),
                    ),
                )
            },
        )
}

fn status_content(
    state: &AccountSessionState,
    password_available: bool,
    palette: Palette,
) -> (&'static str, String, u32) {
    match state {
        AccountSessionState::Idle | AccountSessionState::PasswordSelected => (
            "◇",
            if password_available {
                "Use your Matrix ID or username. The password is sent only to this homeserver."
            } else {
                "Choose a sign-in method supported by this homeserver."
            }.into(),
            palette.text_muted,
        ),
        AccountSessionState::Restoring => (
            "↻",
            "Restoring your signed-in Matrix session…".into(),
            palette.accent,
        ),
        AccountSessionState::SigningIn => {
            ("↻", "Signing in securely…".into(), palette.accent)
        }
        AccountSessionState::SigningInWithSso => (
            "↻", "Complete sign-in in your browser…".into(), palette.accent,
        ),
        AccountSessionState::SsoRedirectCancellationFailed => (
            "!", "Browser sign-in is still active. You can cancel when it expires.".into(), palette.danger,
        ),
        AccountSessionState::SigningOut => (
            "↻",
            "Signing out while keeping local encrypted data…".into(),
            palette.accent,
        ),
        AccountSessionState::Authenticated(account) => (
            "✓",
            format!("Signed in as {}", account.user_id()),
            palette.success,
        ),
        AccountSessionState::SignedOut(outcome) => match outcome.remote_status() {
            RemoteSignOutStatus::Confirmed => (
                "✓",
                "Signed out. Local encrypted Matrix data was kept on this device".into(),
                palette.success,
            ),
            RemoteSignOutStatus::NotConfirmed => (
                "!",
                "Signed out on this device, but the server could not confirm remote logout. Local encrypted data was kept".into(),
                palette.danger,
            ),
        },
        AccountSessionState::SignOutFailed(_, error) => (
            "!",
            match error {
                SignOutError::NoActiveSession => "There is no active Matrix session to sign out",
                SignOutError::LocalDataRetentionFailed => {
                    "Local Matrix data could not be preserved safely. Nothing was removed; try signing out again"
                }
                SignOutError::LocalCredentialRemovalFailed => {
                    "Local session credentials could not be removed. Try signing out again"
                }
            }
            .into(),
            palette.danger,
        ),
        AccountSessionState::PasswordFailed(error) => {
            ("!", password_error_message(*error).into(), palette.danger)
        }
        AccountSessionState::SsoFailed(error) => {
            ("!", sso_error_message(*error).into(), palette.danger)
        }
        AccountSessionState::RestoreFailed(error) => {
            ("!", restore_error_message(*error).into(), palette.danger)
        }
    }
}

fn sso_error_message(error: SsoSignInError) -> &'static str {
    match error {
        SsoSignInError::BrowserUnavailable => {
            "The sign-in page could not open. Check your default browser and try again"
        }
        SsoSignInError::CallbackUnavailable => {
            "The app could not prepare browser sign-in. Try again"
        }
        SsoSignInError::InvalidCallback => {
            "The browser response did not match this sign-in attempt. Try again"
        }
        SsoSignInError::TimedOut => "Browser sign-in expired. Start a new attempt",
        SsoSignInError::SignInFailed => {
            "The homeserver could not sign you in through this provider. Try again"
        }
        SsoSignInError::SessionUnavailable => {
            "The Matrix session could not be saved securely. Try again"
        }
    }
}

fn password_error_message(error: PasswordSignInError) -> &'static str {
    match error {
        PasswordSignInError::MissingCredentials => "Enter a username and password",
        PasswordSignInError::InvalidCredentials => "The username or password is incorrect",
        PasswordSignInError::ConnectionFailed => {
            "The homeserver could not be reached. Check the connection and try again"
        }
        PasswordSignInError::UnsupportedServer => "This homeserver did not accept password sign-in",
        PasswordSignInError::Unexpected => "Sign-in failed safely. Try again",
    }
}

fn restore_error_message(error: SessionRestoreError) -> &'static str {
    match error {
        SessionRestoreError::CredentialStoreUnavailable => {
            "Secure session storage is unavailable. Check storage access, then restart or sign in again"
        }
        SessionRestoreError::CorruptSession => {
            "The saved session is unreadable. Sign in again; local encrypted data was preserved"
        }
        SessionRestoreError::MatrixStoreUnavailable => {
            "The local Matrix store could not be opened. No local data was removed"
        }
        SessionRestoreError::RestoreFailed => "The saved session is no longer valid. Sign in again",
        SessionRestoreError::BrowserSignInFailed(error) => sso_error_message(error),
    }
}
