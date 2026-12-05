// Desktop and browser use the same local GPUI Kit icon bundle.
gpui_kit::assets::icon_assets!(
    pub(crate) WorkspaceAssets,
    [ArrowLeft, Bell, Bold, Bookmark, Check, ChevronDown, ChevronRight, CircleDot, Close, Code, Download, Ellipsis, Eye, EyeOff, Files, FileText, Film, Folder, Hash, House, Italic, Link2, List, ListOrdered, Menu, MessageSquare, MessagesSquare, Palette, Pin, Plus, Quote, Reply, Search, Settings, SquareCode, SquarePen, Strikethrough, User, Users, X]
);

#[cfg(test)]
mod tests {
    use gpui_kit::AssetSource as _;

    use super::WorkspaceAssets;

    #[test]
    fn embeds_workspace_and_component_icons_for_every_platform() {
        for path in [
            "icons/arrow-left.svg",
            "icons/bell.svg",
            "icons/bold.svg",
            "icons/bookmark.svg",
            "icons/check.svg",
            "icons/chevron-down.svg",
            "icons/chevron-right.svg",
            "icons/circle-dot.svg",
            "icons/close.svg",
            "icons/code.svg",
            "icons/download.svg",
            "icons/ellipsis.svg",
            "icons/eye.svg",
            "icons/eye-off.svg",
            "icons/file-text.svg",
            "icons/files.svg",
            "icons/folder.svg",
            "icons/hash.svg",
            "icons/house.svg",
            "icons/italic.svg",
            "icons/link-2.svg",
            "icons/list.svg",
            "icons/list-ordered.svg",
            "icons/menu.svg",
            "icons/message-square.svg",
            "icons/messages-square.svg",
            "icons/palette.svg",
            "icons/pin.svg",
            "icons/plus.svg",
            "icons/quote.svg",
            "icons/reply.svg",
            "icons/search.svg",
            "icons/settings.svg",
            "icons/square-code.svg",
            "icons/square-pen.svg",
            "icons/strikethrough.svg",
            "icons/user.svg",
            "icons/users.svg",
            "icons/x.svg",
        ] {
            let icon = WorkspaceAssets.load(path).unwrap().expect(path);
            assert!(icon.starts_with(b"<svg"), "{path}");
        }
    }
}
