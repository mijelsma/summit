/// A small, normalized PNG for the saved workspace picker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkspaceThumbnail(Vec<u8>);

impl WorkspaceThumbnail {
    pub const EDGE: u32 = 96;
    pub const BYTE_LIMIT: usize = 64 * 1024;

    pub fn from_png(bytes: Vec<u8>) -> Option<Self> {
        (bytes.len() <= Self::BYTE_LIMIT && bytes.starts_with(b"\x89PNG\r\n\x1a\n"))
            .then_some(Self(bytes))
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}
