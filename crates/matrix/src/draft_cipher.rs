use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead as _, KeyInit as _, Payload},
};
use hkdf::Hkdf;
use matrix_workspace_core::{ConversationDraft, DraftStorageError as DraftError};
use sha2::{Digest as _, Sha256};
use zeroize::Zeroizing;

const VERSION: u8 = 1;
const NONCE_SIZE: usize = 24;
const DRAFT_BYTES_LIMIT: usize = 64 * 1024;
pub(crate) const SEALED_DRAFT_LIMIT: usize = 1 + NONCE_SIZE + DRAFT_BYTES_LIMIT + 16;

pub(crate) fn draft_room_key(room_id: &str) -> String {
    hex::encode(Sha256::digest(room_id.as_bytes()))
}

pub(crate) fn seal_draft(
    store_key: &str,
    store_id: &str,
    room_id: &str,
    draft: &ConversationDraft,
) -> Result<Vec<u8>, DraftError> {
    if draft.text.len() > DRAFT_BYTES_LIMIT {
        return Err(DraftError::TooLarge);
    }
    let data = Zeroizing::new(
        serde_json::to_vec(&(&draft.text, &draft.reply_to)).map_err(|_| DraftError::Corrupt)?,
    );
    if data.len() > DRAFT_BYTES_LIMIT {
        return Err(DraftError::TooLarge);
    }
    let cipher = draft_cipher(store_key, store_id)?;
    let mut nonce = [0; NONCE_SIZE];
    getrandom::fill(&mut nonce).map_err(|_| DraftError::Unavailable)?;
    let payload = Payload {
        msg: &data,
        aad: room_id.as_bytes(),
    };
    let ciphertext = cipher
        .encrypt(&XNonce::from(nonce), payload)
        .map_err(|_| DraftError::Unavailable)?;
    let mut sealed = Vec::with_capacity(1 + nonce.len() + ciphertext.len());
    sealed.push(VERSION);
    sealed.extend(nonce);
    sealed.extend(ciphertext);
    Ok(sealed)
}

pub(crate) fn open_draft(
    store_key: &str,
    store_id: &str,
    room_id: &str,
    sealed: &[u8],
) -> Result<ConversationDraft, DraftError> {
    if sealed.len() > SEALED_DRAFT_LIMIT {
        return Err(DraftError::Corrupt);
    }
    let Some((&VERSION, data)) = sealed.split_first() else {
        return Err(DraftError::Corrupt);
    };
    let (nonce, ciphertext) = data
        .split_first_chunk::<NONCE_SIZE>()
        .ok_or(DraftError::Corrupt)?;
    let cipher = draft_cipher(store_key, store_id)?;
    let payload = Payload {
        msg: ciphertext,
        aad: room_id.as_bytes(),
    };
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(&XNonce::from(*nonce), payload)
            .map_err(|_| DraftError::Corrupt)?,
    );
    let (text, reply_to) = serde_json::from_slice(&plaintext).map_err(|_| DraftError::Corrupt)?;
    Ok(ConversationDraft::new(text, reply_to))
}

fn draft_cipher(store_key: &str, store_id: &str) -> Result<XChaCha20Poly1305, DraftError> {
    // Domain separation keeps application drafts independent of the SDK's use
    // of the account's high-entropy store passphrase. Each room is bound as AAD.
    let hkdf = Hkdf::<Sha256>::new(Some(store_id.as_bytes()), store_key.as_bytes());
    let mut key = Zeroizing::new([0; 32]);
    hkdf.expand(
        b"matrix-workspace-client/conversation-draft/v1",
        key.as_mut(),
    )
    .map_err(|_| DraftError::Unavailable)?;
    XChaCha20Poly1305::new_from_slice(key.as_ref()).map_err(|_| DraftError::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_drafts_with_their_account_and_room_scope() {
        let draft = ConversationDraft::new(
            "Synthetic unsent draft 🌿\nsecond line".into(),
            Some("$parent".into()),
        );
        let mut bytes = seal_draft("test-key", "test-account-store", "!room", &draft).unwrap();
        assert_eq!(
            open_draft("test-key", "test-account-store", "!room", &bytes),
            Ok(draft.clone())
        );
        assert_ne!(
            bytes,
            seal_draft("test-key", "test-account-store", "!room", &draft).unwrap()
        );
        assert!(
            !bytes
                .windows(draft.text.len())
                .any(|part| part == draft.text.as_bytes())
        );
        assert_eq!(
            open_draft("test-key", "other-account-store", "!room", &bytes),
            Err(DraftError::Corrupt)
        );
        assert_eq!(
            open_draft("test-key", "test-account-store", "!other", &bytes),
            Err(DraftError::Corrupt)
        );
        bytes[NONCE_SIZE + 1] ^= 1;
        assert_eq!(
            open_draft("test-key", "test-account-store", "!room", &bytes),
            Err(DraftError::Corrupt)
        );
    }
}
