use std::time::Duration;

use matrix_sdk::Client;
use matrix_workspace_core::{AuthenticatedAccount, SignInAttempt, SsoSignInError};
use url::form_urlencoded;
use zeroize::Zeroizing;

use super::{DEVICE_DISPLAY_NAME, MatrixAccountSession};

pub(super) const CALLBACK_LIFETIME: Duration = Duration::from_secs(300);

pub(super) fn callback_state() -> Result<Zeroizing<String>, SsoSignInError> {
    let mut random = Zeroizing::new([0u8; 32]);
    getrandom::fill(&mut *random).map_err(|_| SsoSignInError::CallbackUnavailable)?;
    Ok(Zeroizing::new(hex::encode(*random)))
}

pub(super) fn callback_token(
    query: &str,
    expected_state: &str,
) -> Result<Zeroizing<String>, SsoSignInError> {
    if query.len() > 8192 {
        return Err(SsoSignInError::InvalidCallback);
    }

    let mut state = None;
    let mut token = None;
    for (name, value) in form_urlencoded::parse(query.as_bytes()) {
        match name.as_ref() {
            "state" if state.is_none() => state = Some(value),
            "loginToken" if token.is_none() => token = Some(Zeroizing::new(value.into_owned())),
            "state" | "loginToken" => return Err(SsoSignInError::InvalidCallback),
            _ => {}
        }
    }
    token
        .filter(|token| !token.is_empty() && state.as_deref() == Some(expected_state))
        .ok_or(SsoSignInError::InvalidCallback)
}

pub(super) async fn exchange_callback(
    session: &MatrixAccountSession,
    client: Client,
    token: Zeroizing<String>,
    attempt: &SignInAttempt,
) -> Result<AuthenticatedAccount, SsoSignInError> {
    client
        .matrix_auth()
        .login_token(&token)
        .initial_device_display_name(DEVICE_DISPLAY_NAME)
        .request_refresh_token()
        .send()
        .await
        .map_err(|_| SsoSignInError::SignInFailed)?;
    session
        .activate_session(client, attempt)
        .await
        .map_err(|_| SsoSignInError::SessionUnavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_one_matching_callback_state_and_token() {
        let token = callback_token("state=expected&loginToken=synthetic%2Btest", "expected")
            .expect("matching callback");
        assert_eq!(token.as_str(), "synthetic+test");
        for invalid in [
            "loginToken=synthetic",
            "state=wrong&loginToken=synthetic",
            "state=expected&loginToken=",
            "state=expected&state=expected&loginToken=synthetic",
            "state=expected&loginToken=synthetic&loginToken=second",
        ] {
            assert_eq!(
                callback_token(invalid, "expected").err(),
                Some(SsoSignInError::InvalidCallback)
            );
        }
    }
}
