use std::{future::Future, time::Duration};

use gpui_kit::{
    AnyElement, ClickEvent, Context, IntoElement, Role, Task, TestSupportExt as _,
    component::{Disableable as _, button::Button},
    div,
    prelude::*,
    px,
};

use super::{WorkspaceScreen, attachment_delivery::AttachmentDelivery};
use crate::{
    WorkspaceStatus,
    design::{
        components::status_banner,
        tokens::{color::Palette, space},
    },
};

const UPDATE_INTERVAL: Duration = Duration::from_secs(30);

pub(super) struct WorkspaceReload {
    notice: ReloadNotice,
    reload: Box<dyn Fn() -> bool>,
    _watch: Task<()>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReloadNotice {
    Hidden,
    Available,
    Failed,
}

impl ReloadNotice {
    fn after_check(self, changed: Option<bool>) -> Self {
        match changed {
            Some(false) => Self::Hidden,
            Some(true) if self == Self::Hidden => Self::Available,
            _ => self,
        }
    }
}

impl WorkspaceScreen {
    /// Host supplies discovery and reload; the workspace owns the notice,
    /// task lifetime, and the decision whether local edits are safe to leave.
    /// A check returns whether the deployed build changed, or `None` if it
    /// could not establish the deployment's identity.
    pub fn watch_for_update<F>(
        &mut self,
        check: impl Fn() -> F + 'static,
        reload: impl Fn() -> bool + 'static,
        cx: &mut Context<Self>,
    ) where
        F: Future<Output = Option<bool>> + 'static,
    {
        let watch = cx.spawn(async move |screen, cx| {
            loop {
                let result = check().await;
                let updated = screen.update(cx, |screen, cx| {
                    if let Some(update) = &mut screen.reload {
                        let notice = update.notice.after_check(result);
                        if notice != update.notice {
                            update.notice = notice;
                            cx.notify();
                        }
                    }
                });
                if updated.is_err() {
                    break;
                }
                cx.background_executor().timer(UPDATE_INTERVAL).await;
            }
        });
        self.reload = Some(WorkspaceReload {
            notice: ReloadNotice::Hidden,
            reload: Box::new(reload),
            _watch: watch,
        });
        cx.notify();
    }

    pub(super) fn reload_notice(
        &self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.reload.as_ref()?.notice;
        if state == ReloadNotice::Hidden {
            return None;
        }
        let blocker = self.reload_blocker();
        let label = if state == ReloadNotice::Failed {
            "Retry reload"
        } else {
            "Reload Summit"
        };
        let action = Button::new("reload-summit")
            .compact()
            .label(label)
            .accessibility_label(label)
            .disabled(blocker.is_some())
            .on_click(cx.listener(|screen, _: &ClickEvent, _, cx| {
                // Re-check rather than relying on the render-time state.
                if screen.reload_blocker().is_none()
                    && let Some(update) = &mut screen.reload
                    && update.notice != ReloadNotice::Hidden
                    && !(update.reload)()
                {
                    update.notice = ReloadNotice::Failed;
                    cx.notify();
                }
            }));
        let action = div()
            .id("summit-update-controls")
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(space::SM))
            .child(action)
            .children(blocker.map(|message| {
                div()
                    .id("summit-update-blocker")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(message)
                    .child(message)
            }))
            .into_any_element();
        Some(
            status_banner(WorkspaceStatus::UpdateAvailable, palette, Some(action))
                .into_any_element(),
        )
    }

    fn reload_blocker(&self) -> Option<&'static str> {
        let live = self.live_rooms.as_ref()?;
        if live.delivery.is_sending() || live.attachments.blocks_text() {
            Some("Waiting for the current transfer…")
        } else if matches!(live.attachments, AttachmentDelivery::Staged(..)) {
            Some("Send or remove the attached file before reloading.")
        } else {
            live.persistent_drafts.as_ref()?.reload_blocker()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_valid_different_build_reveals_reload() {
        assert_eq!(ReloadNotice::Hidden.after_check(None), ReloadNotice::Hidden);
        assert_eq!(
            ReloadNotice::Hidden.after_check(Some(false)),
            ReloadNotice::Hidden
        );
        assert_eq!(
            ReloadNotice::Hidden.after_check(Some(true)),
            ReloadNotice::Available
        );
        assert_eq!(
            ReloadNotice::Available.after_check(None),
            ReloadNotice::Available
        );
        assert_eq!(
            ReloadNotice::Available.after_check(Some(false)),
            ReloadNotice::Hidden
        );
        assert_eq!(
            ReloadNotice::Failed.after_check(Some(true)),
            ReloadNotice::Failed
        );
    }
}
