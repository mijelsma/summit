#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarDestination {
    #[default]
    Home,
    DirectMessages,
    Activity,
}

impl SidebarDestination {
    pub const ALL: [Self; 3] = [Self::Home, Self::DirectMessages, Self::Activity];

    pub fn id(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::DirectMessages => "dms",
            Self::Activity => "activity",
        }
    }
}
