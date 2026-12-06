use gpui_kit::assets::IconName;
pub(crate) use matrix_workspace_core::SidebarDestination;

pub(crate) fn destination_label_icon(destination: SidebarDestination) -> (&'static str, IconName) {
    match destination {
        SidebarDestination::Home => ("Home", IconName::House),
        SidebarDestination::DirectMessages => ("DMs", IconName::MessagesSquare),
        SidebarDestination::Activity => ("Activity", IconName::Bell),
    }
}
