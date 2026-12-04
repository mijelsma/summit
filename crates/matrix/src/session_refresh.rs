use std::{
    error::Error,
    io,
    sync::{Arc, Mutex},
};

use matrix_sdk::{
    Client, HttpError, RefreshTokenError, SessionMeta, authentication::SessionTokens,
};
use sha2::{Digest as _, Sha256};

#[cfg(target_family = "wasm")]
use crate::BrowserSessionPersistence as SessionPersistence;
#[cfg(not(target_family = "wasm"))]
use crate::NativeSessionPersistence as SessionPersistence;
use crate::session_record::SessionRecord;

pub(crate) struct SessionRefresh {
    saved_tokens: Arc<Mutex<TokenFingerprint>>,
}

impl SessionRefresh {
    pub(crate) fn install(
        client: &Client,
        persistence: &SessionPersistence,
        record: &SessionRecord,
    ) -> matrix_sdk::Result<Self> {
        let identity = SessionIdentity::from(record);
        let saved_tokens = Arc::new(Mutex::new(TokenFingerprint::from(&record.session().tokens)));
        let reload_persistence = persistence.clone();
        let reload_identity = identity.clone();
        let save_persistence = persistence.clone();
        let saved_on_refresh = saved_tokens.clone();

        client.set_session_callbacks(
            Box::new(move |_| {
                let record = reload_persistence
                    .load_credentials(&reload_identity.account_id)
                    .map_err(|_| credential_error())?
                    .filter(|record| reload_identity.matches(record))
                    .ok_or_else(credential_error)?;
                Ok(record.session().tokens.clone())
            }),
            Box::new(move |client| {
                let session = client
                    .matrix_auth()
                    .session()
                    .ok_or_else(credential_error)?;
                if session.meta != identity.meta
                    || client.homeserver().as_str() != identity.homeserver
                {
                    return Err(credential_error());
                }
                let refreshed = TokenFingerprint::from(&session.tokens);
                let mut saved = saved_on_refresh.lock().map_err(|_| credential_error())?;
                let updated = save_persistence
                    .update_credentials(&identity.account_id, |current| {
                        // A request from a superseded client must never replace
                        // newer credentials or recreate a signed-out record.
                        if !identity.matches(current)
                            || TokenFingerprint::from(&current.session().tokens) != *saved
                        {
                            return false;
                        }
                        current.replace_tokens(session.tokens);
                        true
                    })
                    .map_err(|_| credential_error())?;
                if !updated {
                    return Err(credential_error());
                }
                *saved = refreshed;
                Ok(())
            }),
        )?;
        Ok(Self { saved_tokens })
    }

    pub(crate) fn is_persisted(&self, client: &Client) -> bool {
        client.matrix_auth().session().is_some_and(|session| {
            self.saved_tokens
                .lock()
                .is_ok_and(|saved| *saved == TokenFingerprint::from(&session.tokens))
        })
    }
}

#[derive(Clone)]
struct SessionIdentity {
    account_id: String,
    homeserver: String,
    store_id: String,
    meta: SessionMeta,
}

impl SessionIdentity {
    fn matches(&self, record: &SessionRecord) -> bool {
        self.homeserver == record.homeserver()
            && self.store_id == record.store_id()
            && self.meta == record.session().meta
    }
}

impl From<&SessionRecord> for SessionIdentity {
    fn from(record: &SessionRecord) -> Self {
        Self {
            account_id: record.account_id().into(),
            homeserver: record.homeserver().into(),
            store_id: record.store_id().into(),
            meta: record.session().meta.clone(),
        }
    }
}

#[derive(Eq, PartialEq)]
struct TokenFingerprint {
    access: [u8; 32],
    refresh: Option<[u8; 32]>,
}

impl From<&SessionTokens> for TokenFingerprint {
    fn from(tokens: &SessionTokens) -> Self {
        Self {
            access: Sha256::digest(&tokens.access_token).into(),
            refresh: tokens
                .refresh_token
                .as_ref()
                .map(|token| Sha256::digest(token).into()),
        }
    }
}

fn credential_error() -> Box<dyn Error + Send + Sync> {
    io::Error::other("Matrix session credentials could not be updated").into()
}

pub(crate) fn session_was_rejected(error: &HttpError) -> bool {
    match error {
        HttpError::RefreshToken(RefreshTokenError::RefreshTokenRequired) => true,
        HttpError::RefreshToken(RefreshTokenError::MatrixAuth(error)) => error
            .as_client_api_error()
            .is_some_and(|error| matches!(error.status_code.as_u16(), 400 | 401 | 403)),
        _ => error
            .as_client_api_error()
            .is_some_and(|error| error.status_code.as_u16() == 401),
    }
}
