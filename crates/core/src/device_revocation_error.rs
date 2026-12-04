use crate::DeviceRequestError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeviceRevocationError {
    Request(DeviceRequestError),
    UnsupportedAuthentication,
    RestartAuthentication,
}
