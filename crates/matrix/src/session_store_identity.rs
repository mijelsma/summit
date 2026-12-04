use sha2::{Digest as _, Sha256};
use zeroize::Zeroizing;

/// Stable storage scope for a Matrix account on its resolved homeserver.
pub fn account_id(homeserver: &str, user_id: &str) -> String {
    let mut digest = Sha256::new();
    digest.update(homeserver.as_bytes());
    digest.update([0]);
    digest.update(user_id.as_bytes());
    hex::encode(digest.finalize())
}

pub(crate) fn generate_store_material() -> Result<(String, String), getrandom::Error> {
    let mut suffix = Zeroizing::new([0_u8; 8]);
    let mut passphrase = Zeroizing::new([0_u8; 32]);
    getrandom::fill(&mut *suffix)?;
    getrandom::fill(&mut *passphrase)?;
    Ok((hex::encode(*suffix), hex::encode(*passphrase)))
}

pub(crate) fn is_sha256_id(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(crate) fn is_store_id(value: &str, account_id: &str) -> bool {
    value.len() == 81
        && value.starts_with(account_id)
        && value.as_bytes().get(64) == Some(&b'-')
        && value[65..].bytes().all(|byte| byte.is_ascii_hexdigit())
}
