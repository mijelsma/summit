#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeviceVerificationDecision {
    Match,
    Mismatch,
    Cancel,
}
