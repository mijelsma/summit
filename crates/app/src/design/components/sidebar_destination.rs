#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SidebarDestination {
    #[default]
    Home,
    DirectMessages,
    Activity,
}

impl SidebarDestination {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::DirectMessages => "DMs",
            Self::Activity => "Activity",
        }
    }
}
