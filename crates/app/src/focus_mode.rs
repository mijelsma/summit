use gpui_kit::{App, Global};

/// Shared by the workspaces in one running app, independently of Matrix accounts.
pub(crate) struct FocusMode(bool);

impl Global for FocusMode {}

impl FocusMode {
    pub(crate) fn is_active(cx: &App) -> bool {
        cx.try_global::<Self>().is_some_and(|focus| focus.0)
    }

    pub(crate) fn toggle(cx: &mut App) {
        cx.set_global(Self(!Self::is_active(cx)));
    }
}
