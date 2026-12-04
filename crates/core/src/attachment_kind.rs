#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AttachmentKind {
    #[default]
    File,
    Image,
}
