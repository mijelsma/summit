use matrix_workspace_core::{
    AuthenticatedAccount, SignInAttempt, SsoAuthenticator, SsoSignInError, SsoSignInFuture,
    SsoSignInOutcome,
};
use serde::{Deserialize, Serialize};
use url::Url;
use wasm_bindgen::JsValue;
use web_sys::{Storage, Window};
use zeroize::Zeroizing;

use super::{
    MatrixAccountSession, build_sign_in_client,
    sso_callback::{CALLBACK_LIFETIME, callback_state, callback_token, exchange_callback},
};
use crate::sdk_operation::run_sdk_operation;

const PENDING_KEY: &str = "matrix-workspace-client.pending-sso.v1";

#[derive(Deserialize, Serialize)]
struct PendingSignIn {
    homeserver: String,
    state: String,
    expires_at_ms: f64,
}

impl SsoAuthenticator for MatrixAccountSession {
    fn authenticate_sso(
        &self,
        homeserver: String,
        provider_id: Option<String>,
        attempt: SignInAttempt,
    ) -> SsoSignInFuture {
        let operation = async move {
            let window = web_sys::window().ok_or(SsoSignInError::BrowserUnavailable)?;
            let storage = session_storage(&window)?;
            let client = build_sign_in_client(&homeserver)
                .await
                .map_err(|_| SsoSignInError::SignInFailed)?;
            let state = callback_state()?;
            let mut redirect = current_url(&window)?;
            redirect.set_query(None);
            redirect.set_fragment(None);
            redirect
                .query_pairs_mut()
                .append_pair("matrix_sso", "1")
                .append_pair("state", &state);
            let url = client
                .matrix_auth()
                .get_sso_login_url(redirect.as_str(), provider_id.as_deref())
                .await
                .map_err(|_| SsoSignInError::SignInFailed)?;
            let pending = PendingSignIn {
                homeserver: client.homeserver().to_string(),
                state: state.to_string(),
                expires_at_ms: js_sys::Date::now() + CALLBACK_LIFETIME.as_secs_f64() * 1000.,
            };
            let serialized = Zeroizing::new(
                serde_json::to_string(&pending).map_err(|_| SsoSignInError::CallbackUnavailable)?,
            );
            if !attempt.try_commit() {
                return Err(SsoSignInError::SignInFailed);
            }
            storage
                .set_item(PENDING_KEY, &serialized)
                .map_err(|_| SsoSignInError::CallbackUnavailable)?;
            let expires_at_ms = pending.expires_at_ms;
            // A canceled navigation may leave this page active. Revoke only its
            // own handoff so an old page cannot clear a newer sign-in.
            let cancel = move || {
                if handoff_expired(expires_at_ms) {
                    // The callback path rejects this handoff even if storage is unavailable.
                    return Ok(());
                }
                let current = storage
                    .get_item(PENDING_KEY)
                    .map_err(|_| SsoSignInError::CallbackUnavailable)?
                    .map(Zeroizing::new);
                if current.as_deref() == Some(&*serialized) {
                    storage
                        .remove_item(PENDING_KEY)
                        .map_err(|_| SsoSignInError::CallbackUnavailable)?;
                }
                Ok(())
            };
            if window.location().replace(&url).is_err() {
                cancel()?;
                return Err(SsoSignInError::BrowserUnavailable);
            }
            Ok(SsoSignInOutcome::Redirecting(Box::new(cancel)))
        };
        run_sdk_operation(operation, SsoSignInError::BrowserUnavailable)
    }
}

impl MatrixAccountSession {
    pub(super) async fn resume_browser_sso(
        &self,
    ) -> Result<Option<AuthenticatedAccount>, SsoSignInError> {
        let window = web_sys::window().ok_or(SsoSignInError::BrowserUnavailable)?;
        let mut url = current_url(&window)?;
        if !url
            .query_pairs()
            .any(|(name, _)| matches!(name.as_ref(), "loginToken" | "matrix_sso"))
        {
            return Ok(None);
        }

        let query = Zeroizing::new(url.query().unwrap_or_default().to_owned());
        url.set_query(None);
        url.set_fragment(None);
        window
            .history()
            .and_then(|history| {
                history.replace_state_with_url(&JsValue::NULL, "", Some(url.as_str()))
            })
            .map_err(|_| SsoSignInError::CallbackUnavailable)?;

        let storage = session_storage(&window)?;
        let pending = storage
            .get_item(PENDING_KEY)
            .map_err(|_| SsoSignInError::CallbackUnavailable)?;
        let pending = Zeroizing::new(pending.ok_or(SsoSignInError::InvalidCallback)?);
        let pending: PendingSignIn =
            serde_json::from_str(&pending).map_err(|_| SsoSignInError::InvalidCallback)?;
        let token = callback_token(&query, &pending.state)?;
        // Consume the matching handoff before any network request. A late
        // callback from an older attempt must leave the current one intact.
        storage
            .remove_item(PENDING_KEY)
            .map_err(|_| SsoSignInError::CallbackUnavailable)?;
        if handoff_expired(pending.expires_at_ms) {
            return Err(SsoSignInError::TimedOut);
        }
        let client = build_sign_in_client(&pending.homeserver)
            .await
            .map_err(|_| SsoSignInError::SignInFailed)?;
        exchange_callback(self, client, token, &SignInAttempt::default())
            .await
            .map(Some)
    }
}

fn handoff_expired(expires_at_ms: f64) -> bool {
    js_sys::Date::now() >= expires_at_ms
}

fn current_url(window: &Window) -> Result<Url, SsoSignInError> {
    let location = Zeroizing::new(
        window
            .location()
            .href()
            .map_err(|_| SsoSignInError::BrowserUnavailable)?,
    );
    Url::parse(&location).map_err(|_| SsoSignInError::BrowserUnavailable)
}

fn session_storage(window: &Window) -> Result<Storage, SsoSignInError> {
    window
        .session_storage()
        .map_err(|_| SsoSignInError::CallbackUnavailable)?
        .ok_or(SsoSignInError::CallbackUnavailable)
}
