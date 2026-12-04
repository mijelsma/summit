use zeroize::Zeroizing;

pub enum DeviceRevocationAuthorization {
    Password(Zeroizing<String>),
    Browser,
}

impl DeviceRevocationAuthorization {
    pub fn password(value: String) -> Self {
        Self::Password(Zeroizing::new(value))
    }
}
