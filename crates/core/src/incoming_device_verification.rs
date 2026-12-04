use std::time::Duration;

use crate::{AccountDevice, DeviceVerificationAttempt};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IncomingDeviceVerification {
    pub attempt: DeviceVerificationAttempt,
    pub device: AccountDevice,
    pub remaining: Duration,
}
