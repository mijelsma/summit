#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SidebarDestination {
    #[default]
    Home,
    DirectMessages,
    Activity,
}
