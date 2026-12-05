use matrix_sdk::{
    Client, Error,
    config::RequestConfig,
    ruma::{api::client::presence::get_presence, presence::PresenceState},
};
use matrix_workspace_core::{
    AccountPresence, AccountPresenceFuture, AuthenticatedAccount, PresenceAvailability,
    PresenceError, PresenceSnapshot,
};

use super::{MatrixAccountSession, active_client};
use crate::sdk_operation::run_sdk_operation;

impl AccountPresence for MatrixAccountSession {
    fn load_presence(&self, account: AuthenticatedAccount) -> AccountPresenceFuture {
        let authenticated_client = self.authenticated_client.clone();
        run_sdk_operation(
            async move {
                let client = active_client(&authenticated_client, &account)
                    .ok_or(PresenceError::AccountUnavailable)?;
                load(client).await
            },
            PresenceError::RequestFailed,
        )
    }
}

async fn load(client: Client) -> Result<PresenceSnapshot, PresenceError> {
    let user_id = client.user_id().ok_or(PresenceError::AccountUnavailable)?;
    let response = client
        .send(get_presence::v3::Request::new(user_id.to_owned()))
        .with_request_config(RequestConfig::short_retry())
        .await
        .map_err(Error::from)
        .map_err(|error| {
            match error
                .as_client_api_error()
                .map(|error| error.status_code.as_u16())
            {
                Some(401) => PresenceError::AccountUnavailable,
                Some(403 | 404 | 405 | 501) => PresenceError::Unsupported,
                _ => PresenceError::RequestFailed,
            }
        })?;
    let availability = match response.presence {
        PresenceState::Online => PresenceAvailability::Active,
        PresenceState::Unavailable => PresenceAvailability::Away,
        PresenceState::Offline => PresenceAvailability::Offline,
        _ => return Err(PresenceError::Unsupported),
    };
    Ok(PresenceSnapshot::new(
        availability,
        response.status_msg.as_deref(),
    ))
}
