use crate::RemoteSignOutStatus;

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
