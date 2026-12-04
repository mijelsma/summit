#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DownloadAttachmentError {
    Unavailable,
    MissingKeys,
    TooLarge,
    RequestFailed,
}
