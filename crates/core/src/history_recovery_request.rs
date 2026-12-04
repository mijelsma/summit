use zeroize::Zeroizing;

use crate::HistoryRecoveryError;

/// Recovery material is consumed by the Matrix adapter and never persisted by the app.
pub struct HistoryRecoveryRequest(Zeroizing<String>);

impl HistoryRecoveryRequest {
    pub fn new(recovery_key: String) -> Result<Self, HistoryRecoveryError> {
        let recovery_key = Zeroizing::new(recovery_key);
        if recovery_key.trim().is_empty() {
            return Err(HistoryRecoveryError::MissingKey);
        }
        Ok(Self(recovery_key))
    }

    pub fn into_key(self) -> Zeroizing<String> {
        self.0
    }
}
