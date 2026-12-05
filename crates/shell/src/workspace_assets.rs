// Desktop and browser use the same local GPUI Kit icon bundle.
gpui_kit::assets::icon_assets!(
    pub(crate) WorkspaceAssets,
    [Accessibility, ArrowDown, ArrowLeft, ArrowUp, Bell, Bold, Bookmark, Check, ChevronDown, ChevronRight, CircleCheck, CircleDot, Clock, Close, Code, Download, Ellipsis, Eye, EyeOff, FileText, Files, Film, Folder, GripVertical, Hash, House, Italic, Languages, Link2, List, ListOrdered, Lock, Menu, MessageSquare, MessagesSquare, Monitor, Moon, Paintbrush, PanelsTopLeft, Pin, Plus, Quote, Reply, Search, Settings, SquareCode, SquarePen, Strikethrough, Sun, TriangleAlert, User, Users, Video, X]
);

#[cfg(test)]
mod tests {
    use gpui_kit::AssetSource as _;

    use super::WorkspaceAssets;

    #[test]
    fn embeds_workspace_and_component_icons_for_every_platform() {
        for path in [
            "icons/accessibility.svg",
            "icons/arrow-down.svg",
            "icons/arrow-left.svg",
            "icons/arrow-up.svg",
            "icons/bell.svg",
            "icons/bold.svg",
            "icons/bookmark.svg",
            "icons/check.svg",
            "icons/chevron-down.svg",
            "icons/chevron-right.svg",
            "icons/circle-check.svg",
            "icons/circle-dot.svg",
            "icons/clock.svg",
            "icons/close.svg",
            "icons/code.svg",
            "icons/download.svg",
            "icons/ellipsis.svg",
            "icons/eye-off.svg",
            "icons/eye.svg",
            "icons/file-text.svg",
            "icons/files.svg",
            "icons/folder.svg",
            "icons/grip-vertical.svg",
            "icons/hash.svg",
            "icons/house.svg",
            "icons/italic.svg",
            "icons/languages.svg",
            "icons/link-2.svg",
            "icons/list-ordered.svg",
            "icons/list.svg",
            "icons/lock.svg",
            "icons/menu.svg",
            "icons/message-square.svg",
            "icons/messages-square.svg",
            "icons/monitor.svg",
            "icons/moon.svg",
            "icons/paintbrush.svg",
            "icons/panels-top-left.svg",
            "icons/pin.svg",
            "icons/plus.svg",
            "icons/quote.svg",
            "icons/reply.svg",
            "icons/search.svg",
            "icons/settings.svg",
            "icons/square-code.svg",
            "icons/square-pen.svg",
            "icons/strikethrough.svg",
            "icons/sun.svg",
            "icons/triangle-alert.svg",
            "icons/user.svg",
            "icons/users.svg",
            "icons/video.svg",
            "icons/x.svg",
        ] {
            let icon = WorkspaceAssets.load(path).unwrap().expect(path);
            assert!(icon.starts_with(b"<svg"), "{path}");
        }
    }
}
