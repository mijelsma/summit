use std::sync::Arc;

/// A Matrix media reference, not a directly fetchable URL.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct MemberAvatar(Arc<str>);

impl MemberAvatar {
    pub fn from_mxc(value: &str) -> Option<Self> {
        value
            .strip_prefix("mxc://")
            .filter(|reference| !reference.is_empty() && value.len() <= 2048)
            .map(|_| Self(Arc::from(value)))
    }

    pub fn as_mxc(&self) -> &str {
        &self.0
    }
}
