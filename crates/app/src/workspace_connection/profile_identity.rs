use gpui_kit::{
    Context, Entity, Render, Role, Subscription, Task, TestSupportExt as _, Window,
    component::ActiveTheme as _, div, prelude::*, px,
};
use matrix_workspace_core::{
    AccountPresenceFuture, AuthenticatedAccount, PresenceAvailability, PresenceError,
    PresenceSnapshot,
};

use super::WorkspaceConnection;
use crate::design::tokens::typography;

pub(super) struct ProfileIdentity {
    account: AuthenticatedAccount,
    state: PresenceRead,
    _scope: Subscription,
}

enum PresenceRead {
    Loading { _task: Task<()> },
    Ready(Result<PresenceSnapshot, PresenceError>),
}

impl ProfileIdentity {
    pub(super) fn new(
        connection: &Entity<WorkspaceConnection>,
        account: AuthenticatedAccount,
        load: AccountPresenceFuture,
        cx: &mut Context<Self>,
    ) -> Self {
        let scope = cx.observe(connection, |identity, connection, cx| {
            if connection.read(cx).managed_account() != Some(&identity.account) {
                identity.state = PresenceRead::Ready(Err(PresenceError::AccountUnavailable));
                cx.notify();
            }
        });
        let connection = connection.downgrade();
        let request = cx.spawn(async move |identity, cx| {
            let read = load.await;
            let _ = identity.update(cx, |identity, cx| {
                // The account may have changed before observers run.
                let active = connection.upgrade().is_some_and(|connection| {
                    connection.read(cx).managed_account() == Some(&identity.account)
                });
                identity.state = PresenceRead::Ready(if active {
                    read
                } else {
                    Err(PresenceError::AccountUnavailable)
                });
                cx.notify();
            });
        });
        Self {
            account,
            state: PresenceRead::Loading { _task: request },
            _scope: scope,
        }
    }
}

impl Render for ProfileIdentity {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (availability, status) = match &self.state {
            PresenceRead::Loading { .. } => ("Checking availability…", None),
            PresenceRead::Ready(Ok(presence)) => (
                availability_label(presence.availability()),
                presence.status(),
            ),
            PresenceRead::Ready(Err(PresenceError::Unsupported)) => {
                ("Presence unavailable on this server", None)
            }
            PresenceRead::Ready(Err(_)) => ("Availability unavailable", None),
        };
        let detail = status.map_or_else(
            || availability.to_owned(),
            |status| format!("{availability} · {status}"),
        );
        div()
            .id("profile-presence")
            .test_support()
            .role(Role::Status)
            .aria_label(detail.clone())
            .truncate()
            .text_size(px(typography::SECTION))
            .text_color(cx.theme().muted_foreground)
            .child(detail)
    }
}

pub(super) fn availability_label(availability: PresenceAvailability) -> &'static str {
    match availability {
        PresenceAvailability::Active => "Active",
        PresenceAvailability::Away => "Away",
        PresenceAvailability::Offline => "Offline",
    }
}
