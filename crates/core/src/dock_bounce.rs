/// How long the app icon asks for attention in the Dock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DockBounce {
    Once,
    UntilActive,
}
