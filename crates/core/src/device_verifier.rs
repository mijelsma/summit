use std::{future::Future, pin::Pin};

use crate::{
    AuthenticatedAccount, DeviceVerificationAttempt, DeviceVerificationDecision,
    DeviceVerificationError, DeviceVerificationNotice, DeviceVerificationProgress,
};

pub type StartDeviceVerificationFuture =
    Pin<Box<dyn Future<Output = Result<DeviceVerificationAttempt, DeviceVerificationError>>>>;
pub type DeviceVerificationProgressFuture =
    Pin<Box<dyn Future<Output = Result<DeviceVerificationProgress, DeviceVerificationError>>>>;
pub type DeviceVerificationDecisionFuture =
    Pin<Box<dyn Future<Output = Result<(), DeviceVerificationError>>>>;
pub type DeviceVerificationNoticeFuture =
    Pin<Box<dyn Future<Output = Result<DeviceVerificationNotice, DeviceVerificationError>>>>;

pub trait DeviceVerifier {
    fn wait_for_verification_notice(
        &self,
        account: AuthenticatedAccount,
    ) -> DeviceVerificationNoticeFuture;

    fn start_verification(
        &self,
        account: AuthenticatedAccount,
        device_id: String,
    ) -> StartDeviceVerificationFuture;

    fn accept_verification(
        &self,
        attempt: DeviceVerificationAttempt,
    ) -> StartDeviceVerificationFuture;

    fn verification_progress(
        &self,
        attempt: DeviceVerificationAttempt,
        previous: Option<DeviceVerificationProgress>,
    ) -> DeviceVerificationProgressFuture;

    fn decide_verification(
        &self,
        attempt: DeviceVerificationAttempt,
        decision: DeviceVerificationDecision,
    ) -> DeviceVerificationDecisionFuture;
}
