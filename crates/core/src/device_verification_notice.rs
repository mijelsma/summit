use crate::IncomingDeviceVerification;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DeviceVerificationNotice {
    Requested(Box<IncomingDeviceVerification>),
    Finished(String),
}
