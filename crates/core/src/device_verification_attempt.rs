use crate::AuthenticatedAccount;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceVerificationAttempt {
    pub account: AuthenticatedAccount,
    pub local_device: String,
    pub peer_device: String,
    pub flow_id: String,
}
