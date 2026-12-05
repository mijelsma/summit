use std::cell::Cell;

use matrix_workspace_core::{DockBounce, NotificationDock};
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSApplication, NSRequestUserAttentionType, NSWorkspace};
use objc2_foundation::NSString;

pub(crate) struct MacNotificationDock {
    application: Retained<NSApplication>,
    badge_visible: Cell<bool>,
    attention: Cell<Option<isize>>,
}

impl MacNotificationDock {
    pub(crate) fn new() -> Option<Self> {
        let main_thread = MainThreadMarker::new()?;
        Some(Self {
            application: NSApplication::sharedApplication(main_thread),
            badge_visible: Cell::new(false),
            attention: Cell::new(None),
        })
    }
}

impl NotificationDock for MacNotificationDock {
    fn set_unread_badge(&self, visible: bool) {
        if self.badge_visible.replace(visible) != visible {
            let badge = visible.then(|| NSString::from_str("•"));
            self.application.dockTile().setBadgeLabel(badge.as_deref());
        }
    }

    fn bounce(&self, mode: DockBounce) {
        // AppKit cancels attention on activation. Replace any previous request
        // so Summit only has one request to cancel on account changes.
        self.stop_bounce();
        if self.application.isActive()
            || NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
        {
            return;
        }
        let request_type = match mode {
            DockBounce::Once => NSRequestUserAttentionType::InformationalRequest,
            DockBounce::UntilActive => NSRequestUserAttentionType::CriticalRequest,
        };
        self.attention
            .set(Some(self.application.requestUserAttention(request_type)));
    }

    fn stop_bounce(&self) {
        if let Some(request) = self.attention.take() {
            self.application.cancelUserAttentionRequest(request);
        }
    }
}

impl Drop for MacNotificationDock {
    fn drop(&mut self) {
        self.set_unread_badge(false);
        self.stop_bounce();
    }
}
