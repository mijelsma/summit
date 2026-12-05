use matrix_sdk::{
    Client, Error,
    config::RequestConfig,
    ruma::{
        api::client::presence::{get_presence, set_presence},
        presence::PresenceState,
    },
};
use matrix_workspace_core::{
    AccountPresence, AccountPresenceFuture, AuthenticatedAccount, PresenceAvailability,
    PresenceError, PresenceSnapshot, PresenceUpdate, SavePresenceFuture,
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
                let response = read(&client).await?;
                Ok(PresenceSnapshot::new(
                    availability(&response.presence)?,
                    response.status_msg.as_deref(),
                ))
            },
            PresenceError::RequestFailed,
        )
    }

    fn save_presence(
        &self,
        account: AuthenticatedAccount,
        update: PresenceUpdate,
    ) -> SavePresenceFuture {
        let authenticated_client = self.authenticated_client.clone();
        run_sdk_operation(
            async move {
                let client = active_client(&authenticated_client, &account)
                    .ok_or(PresenceError::AccountUnavailable)?;
                let (new_availability, new_status) = update.into_parts();
                // Matrix writes a complete presence record. Read it again so a
                // change to one field retains the other field as the server last reported it.
                let current = read(&client).await?;
                let availability = new_availability.unwrap_or(availability(&current.presence)?);
                let user = client.user_id().ok_or(PresenceError::AccountUnavailable)?;
                if active_client(&authenticated_client, &account).is_none() {
                    return Err(PresenceError::AccountUnavailable);
                }
                let state = match availability {
                    PresenceAvailability::Active => PresenceState::Online,
                    PresenceAvailability::Away => PresenceState::Unavailable,
                    PresenceAvailability::Offline => PresenceState::Offline,
                };
                let mut request = set_presence::v3::Request::new(user.to_owned(), state.clone());
                request.status_msg = new_status.clone().or(current.status_msg);
                // Retrying the complete record could overwrite newer edits.
                let result = client
                    .send(request)
                    .with_request_config(RequestConfig::new().disable_retry())
                    .await
                    .map_err(Error::from)
                    .map_err(presence_error);
                // An invalid or lost reply can follow an applied PUT. Read
                // back the requested fields before asking the user to retry.
                match result {
                    Ok(_) => {}
                    Err(PresenceError::RequestFailed)
                        if read(&client).await.is_ok_and(|confirmed| {
                            (new_availability.is_none() || confirmed.presence == state)
                                && new_status.as_deref().is_none_or(|status| {
                                    confirmed.status_msg.as_deref().unwrap_or_default() == status
                                })
                        }) => {}
                    Err(PresenceError::RequestFailed) => {
                        return Err(PresenceError::UnconfirmedWrite);
                    }
                    Err(error) => return Err(error),
                }
                if active_client(&authenticated_client, &account).is_none() {
                    return Err(PresenceError::AccountUnavailable);
                }
                // A status edit leaves this client's sync default alone. An
                // explicit availability edit updates it only after confirmation.
                if new_availability.is_some() {
                    client
                        .set_presence(state, None, false)
                        .await
                        .map_err(presence_error)?;
                }
                Ok(())
            },
            PresenceError::RequestFailed,
        )
    }
}

async fn read(client: &Client) -> Result<get_presence::v3::Response, PresenceError> {
    let user_id = client.user_id().ok_or(PresenceError::AccountUnavailable)?;
    client
        .send(get_presence::v3::Request::new(user_id.to_owned()))
        .with_request_config(RequestConfig::short_retry())
        .await
        .map_err(Error::from)
        .map_err(presence_error)
}

fn availability(state: &PresenceState) -> Result<PresenceAvailability, PresenceError> {
    match state {
        PresenceState::Online => Ok(PresenceAvailability::Active),
        PresenceState::Unavailable => Ok(PresenceAvailability::Away),
        PresenceState::Offline => Ok(PresenceAvailability::Offline),
        _ => Err(PresenceError::Unsupported),
    }
}

fn presence_error(error: Error) -> PresenceError {
    match error
        .as_client_api_error()
        .map(|error| error.status_code.as_u16())
    {
        Some(401) => PresenceError::AccountUnavailable,
        Some(429) => PresenceError::RateLimited,
        Some(403 | 404 | 405 | 501) => PresenceError::Unsupported,
        _ => PresenceError::RequestFailed,
    }
}
