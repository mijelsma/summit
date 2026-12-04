#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignOutError {
    NoActiveSession,
    LocalDataRetentionFailed,
    LocalCredentialRemovalFailed,
}
