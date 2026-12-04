use std::{future::Future, pin::Pin};

use crate::{
    AccountDevice, AuthenticatedAccount, DeviceName, DeviceRequestError, DeviceRevocation,
    DeviceRevocationAuthorization, DeviceRevocationChallenge, DeviceRevocationError,
    DeviceRevocationProgress,
};

pub type DeviceListFuture =
    Pin<Box<dyn Future<Output = Result<Vec<AccountDevice>, DeviceRequestError>>>>;
pub type DeviceChangeFuture = Pin<Box<dyn Future<Output = Result<(), DeviceRequestError>>>>;
pub type DeviceRevocationFuture =
    Pin<Box<dyn Future<Output = Result<DeviceRevocationProgress, DeviceRevocationError>>>>;

pub trait AccountDevices {
    fn list_devices(&self, account: AuthenticatedAccount) -> DeviceListFuture;

    fn rename_current_device(
        &self,
        account: AuthenticatedAccount,
        expected_device_id: String,
        name: DeviceName,
    ) -> DeviceChangeFuture;

    fn begin_device_revocation(&self, request: DeviceRevocation) -> DeviceRevocationFuture;

    fn continue_device_revocation(
        &self,
        challenge: &DeviceRevocationChallenge,
        authorization: DeviceRevocationAuthorization,
    ) -> DeviceRevocationFuture;
}
