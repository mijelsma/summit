use matrix_sdk::{
    Client,
    ruma::{
        OwnedDeviceId,
        api::client::uiaa::{
            AuthData, AuthType, MatrixUserIdentifier, Password, UiaaInfo, UserIdentifier,
        },
    },
};
use matrix_workspace_core::{
    DeviceRequestError, DeviceRevocation, DeviceRevocationAuthorization, DeviceRevocationChallenge,
    DeviceRevocationError, DeviceRevocationProgress,
};

use super::request_error;

pub(crate) async fn revoke_device(
    client: Client,
    request: DeviceRevocation,
    continuation: Option<(DeviceRevocationChallenge, DeviceRevocationAuthorization)>,
) -> Result<DeviceRevocationProgress, DeviceRevocationError> {
    let user = client.user_id().ok_or(DeviceRevocationError::Request(
        DeviceRequestError::AccountUnavailable,
    ))?;
    if !client
        .device_id()
        .is_some_and(|id| id.as_str() == request.current())
        || request.current() == request.target()
    {
        return Err(DeviceRevocationError::Request(
            DeviceRequestError::DeviceUnavailable,
        ));
    }

    let continuing = continuation.is_some();
    let auth = match continuation {
        None => None,
        Some((challenge, authorization)) if challenge.revocation() == &request => {
            Some(match authorization {
                DeviceRevocationAuthorization::Browser if challenge.browser_url().is_some() => {
                    AuthData::fallback_acknowledgement(challenge.session().into())
                }
                DeviceRevocationAuthorization::Password(password)
                    if challenge.password_supported() && !password.is_empty() =>
                {
                    let identifier =
                        UserIdentifier::Matrix(MatrixUserIdentifier::new(user.to_string()));
                    let mut auth = Password::new(identifier, password.to_string());
                    auth.session = Some(challenge.session().into());
                    AuthData::Password(auth)
                }
                _ => return Err(DeviceRevocationError::RestartAuthentication),
            })
        }
        Some(_) => return Err(DeviceRevocationError::RestartAuthentication),
    };

    let target: OwnedDeviceId = request.target().into();
    match client.delete_devices(&[target], auth).await {
        Ok(_) => Ok(DeviceRevocationProgress::Removed),
        Err(error) => {
            if let Some(challenge) = error.as_uiaa_response() {
                return revocation_challenge(client.homeserver(), request, challenge)
                    .map(DeviceRevocationProgress::Reauthenticate);
            }
            // Some homeservers return a plain 400 when a pending UIAA session expires.
            if continuing
                && error
                    .as_client_api_error()
                    .is_some_and(|error| error.status_code.as_u16() == 400)
            {
                return Err(DeviceRevocationError::RestartAuthentication);
            }
            Err(DeviceRevocationError::Request(request_error(error)))
        }
    }
}

fn revocation_challenge(
    mut homeserver: url::Url,
    request: DeviceRevocation,
    challenge: &UiaaInfo,
) -> Result<DeviceRevocationChallenge, DeviceRevocationError> {
    let session = challenge
        .session
        .as_ref()
        .filter(|session| !session.is_empty())
        .ok_or(DeviceRevocationError::UnsupportedAuthentication)?;
    let mut password = false;
    let mut sso = false;
    for flow in &challenge.flows {
        let mut remaining = flow
            .stages
            .iter()
            .filter(|stage| !challenge.completed.contains(stage));
        match (remaining.next(), remaining.next()) {
            (Some(AuthType::Password), None) => password = true,
            (Some(AuthType::Sso), None) => sso = true,
            _ => {}
        }
    }
    let browser = if sso {
        // Build the fallback at the authenticated homeserver, without trusting arbitrary
        // destinations supplied as challenge parameters or forwarding an access token.
        homeserver.set_query(None);
        homeserver.set_fragment(None);
        homeserver
            .path_segments_mut()
            .map_err(|_| DeviceRevocationError::UnsupportedAuthentication)?
            .pop_if_empty()
            .extend([
                "_matrix",
                "client",
                "v3",
                "auth",
                "m.login.sso",
                "fallback",
                "web",
            ]);
        homeserver.query_pairs_mut().append_pair("session", session);
        Some(homeserver.into())
    } else {
        None
    };
    if !password && browser.is_none() {
        return Err(DeviceRevocationError::UnsupportedAuthentication);
    }
    Ok(DeviceRevocationChallenge::new(
        request,
        session.clone(),
        browser,
        password,
    ))
}
