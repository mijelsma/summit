use std::future::IntoFuture;

use matrix_sdk::utils::local_server::{
    LocalServerBuilder, LocalServerIpAddress, LocalServerResponse,
};
use matrix_workspace_core::{
    AuthenticatedAccount, SignInAttempt, SsoAuthenticator, SsoSignInError, SsoSignInFuture,
    SsoSignInOutcome,
};
use zeroize::Zeroizing;

use crate::sdk_operation::run_sdk_operation;

use super::{
    MatrixAccountSession, build_sign_in_client,
    sso_callback::{CALLBACK_LIFETIME, callback_state, callback_token, exchange_callback},
};

const CALLBACK_PAGE: &str = r#"<!doctype html>
<meta charset="utf-8"><meta name="referrer" content="no-referrer">
<title>Summit</title>
<p>Return to Summit to finish signing in.</p>
<script>history.replaceState(null,"","/");</script>"#;

impl SsoAuthenticator for MatrixAccountSession {
    fn authenticate_sso(
        &self,
        homeserver: String,
        provider_id: Option<String>,
        attempt: SignInAttempt,
    ) -> SsoSignInFuture {
        let session = self.clone();
        let operation = async move {
            sign_in(
                &session,
                &homeserver,
                provider_id.as_deref(),
                &attempt,
                |url| open::that_detached(url).map_err(|_| SsoSignInError::BrowserUnavailable),
            )
            .await
        };
        let authenticate = run_sdk_operation(operation, SsoSignInError::SignInFailed);
        Box::pin(async move { authenticate.await.map(SsoSignInOutcome::Authenticated) })
    }
}

pub(super) async fn sign_in(
    session: &MatrixAccountSession,
    homeserver: &str,
    provider_id: Option<&str>,
    attempt: &SignInAttempt,
    open_browser: impl FnOnce(&str) -> Result<(), SsoSignInError>,
) -> Result<AuthenticatedAccount, SsoSignInError> {
    let client = build_sign_in_client(homeserver)
        .await
        .map_err(|_| SsoSignInError::SignInFailed)?;
    let state = callback_state()?;

    let (mut redirect, listener) = LocalServerBuilder::new()
        .ip_address(LocalServerIpAddress::Localhostv4)
        .response(LocalServerResponse::Html(CALLBACK_PAGE.into()))
        .spawn()
        .await
        .map_err(|_| SsoSignInError::CallbackUnavailable)?;
    // The Matrix server preserves redirect query parameters. The nonce binds
    // the callback to this attempt even if another local app knows the port.
    redirect.query_pairs_mut().append_pair("state", &state);
    let url = client
        .matrix_auth()
        .get_sso_login_url(redirect.as_str(), provider_id)
        .await
        .map_err(|_| SsoSignInError::SignInFailed)?;
    open_browser(&url)?;

    let query = tokio::time::timeout(CALLBACK_LIFETIME, listener.into_future())
        .await
        .map_err(|_| SsoSignInError::TimedOut)?
        .ok_or(SsoSignInError::InvalidCallback)?;
    let query = Zeroizing::new(query.0);
    let token = callback_token(&query, &state)?;
    exchange_callback(session, client, token, attempt).await
}
