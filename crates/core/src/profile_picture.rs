pub const PROFILE_PICTURE_FILE_LIMIT: usize = 5 * 1024 * 1024;
pub const PROFILE_PICTURE_EDGE: u16 = 256;

/// A saved profile picture can exist even if its preview could not be read.
pub enum ProfilePicture {
    Unset,
    PreviewUnavailable,
    Thumbnail(Vec<u8>),
}
