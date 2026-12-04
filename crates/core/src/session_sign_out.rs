use std::{future::Future, pin::Pin};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemoteSignOutStatus {
    Confirmed,
    NotConfirmed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SignOutOutcome {
    remote_status: RemoteSignOutStatus,
}

impl SignOutOutcome {
    pub fn new(remote_status: RemoteSignOutStatus) -> Self {
        Self { remote_status }
    }

    pub fn remote_status(self) -> RemoteSignOutStatus {
        self.remote_status
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignOutError {
    NoActiveSession,
    LocalDataRetentionFailed,
    LocalCredentialRemovalFailed,
}

pub type SignOutFuture =
    Pin<Box<dyn Future<Output = Result<SignOutOutcome, SignOutError>> + 'static>>;

/// Application boundary for ending the active session without deleting its SDK store.
pub trait SessionSignOut {
    fn sign_out(&self) -> SignOutFuture;
}
