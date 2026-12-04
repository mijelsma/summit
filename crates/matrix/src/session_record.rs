use matrix_sdk::authentication::{SessionTokens, matrix::MatrixSession};
use matrix_workspace_core::AuthenticatedAccount;
use serde::{Deserialize, Serialize};
use zeroize::Zeroize as _;

use crate::session_store_identity::{
    account_id, generate_store_material, is_sha256_id, is_store_id,
};

const RECORD_VERSION: u8 = 1;

#[derive(Deserialize, Serialize)]
pub(crate) struct SessionRecord {
    version: u8,
    account_id: String,
    homeserver: String,
    store_id: String,
    store_passphrase: String,
    session: MatrixSession,
}

impl SessionRecord {
    pub(crate) fn for_account(
        homeserver: String,
        session: MatrixSession,
        existing: Option<Self>,
    ) -> Result<Self, getrandom::Error> {
        let account_id = account_id(&homeserver, session.meta.user_id.as_str());
        // Matrix SDK crypto stores are bound to both the user and device.
        if let Some(mut existing) = existing
            .filter(|record| record.account_id == account_id && record.session.meta == session.meta)
        {
            existing.replace_session(session);
            return Ok(existing);
        }

        let (store_suffix, store_passphrase) = generate_store_material()?;
        Ok(Self {
            version: RECORD_VERSION,
            store_id: format!("{account_id}-{store_suffix}"),
            account_id,
            homeserver,
            store_passphrase,
            session,
        })
    }

    pub(crate) fn homeserver(&self) -> &str {
        &self.homeserver
    }

    pub(crate) fn store_id(&self) -> &str {
        &self.store_id
    }

    pub(crate) fn account_id(&self) -> &str {
        &self.account_id
    }

    pub(crate) fn store_passphrase(&self) -> &str {
        &self.store_passphrase
    }

    pub(crate) fn session(&self) -> &MatrixSession {
        &self.session
    }

    pub(crate) fn account(&self) -> AuthenticatedAccount {
        AuthenticatedAccount::new(
            self.session.meta.user_id.to_string(),
            self.homeserver.clone(),
        )
    }

    pub(crate) fn is_valid(&self) -> bool {
        let expected_account = account_id(&self.homeserver, self.session.meta.user_id.as_str());
        self.version == RECORD_VERSION
            && is_sha256_id(&self.account_id)
            && self.account_id == expected_account
            && is_store_id(&self.store_id, &self.account_id)
            && self.store_passphrase.len() == 64
            && self
                .store_passphrase
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
            && !self.homeserver.trim().is_empty()
    }

    pub(crate) fn replace_session(&mut self, session: MatrixSession) {
        self.clear_session_tokens();
        self.session = session;
    }

    pub(crate) fn replace_tokens(&mut self, tokens: SessionTokens) {
        self.clear_session_tokens();
        self.session.tokens = tokens;
    }

    fn clear_session_tokens(&mut self) {
        self.session.tokens.access_token.zeroize();
        if let Some(refresh_token) = &mut self.session.tokens.refresh_token {
            refresh_token.zeroize();
        }
    }
}

impl Drop for SessionRecord {
    fn drop(&mut self) {
        self.store_passphrase.zeroize();
        self.clear_session_tokens();
    }
}
