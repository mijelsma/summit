use crate::DeviceRevocationChallenge;

pub enum DeviceRevocationProgress {
    Removed,
    Reauthenticate(DeviceRevocationChallenge),
}
