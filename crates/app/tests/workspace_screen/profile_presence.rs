use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    future::{pending, poll_fn},
    rc::Rc,
    task::{Poll, Waker},
};

use gpui_kit::{AppContext as _, TestAppContext, px, size, test::TestWindowExt as _};
use matrix_workspace_core::{
    AccountPresence, AccountPresenceFuture, AuthenticatedAccount, PresenceAvailability,
    PresenceError, PresenceSnapshot,
};

use super::{
    DropSignal, FixtureAccountDirectory, FixtureRoomListFuture, authenticated_account,
    joined_channel, open_account_menu, open_account_picker, open_restored_workspace_with_services,
    room_requests,
};

struct PresenceRequests(RefCell<VecDeque<(AuthenticatedAccount, AccountPresenceFuture)>>);

impl AccountPresence for PresenceRequests {
    fn load_presence(&self, account: AuthenticatedAccount) -> AccountPresenceFuture {
        let (expected, read) = self.0.borrow_mut().pop_front().expect("presence request");
        assert_eq!(account, expected);
        read
    }
}

#[gpui_kit::test]
fn profile_menu_loads_presence_without_resetting_focus_and_cancels_when_closed(
    cx: &mut TestAppContext,
) {
    let first = authenticated_account();
    let second =
        AuthenticatedAccount::new(first.user_id().into(), "https://next.example.org".into());
    let released = Rc::new(Cell::new(false));
    let waiter = Rc::new(Cell::new(None::<Waker>));
    let first_read: AccountPresenceFuture = Box::pin(poll_fn({
        let released = released.clone();
        let waiter = waiter.clone();
        move |cx| {
            if released.get() {
                Poll::Ready(Ok(PresenceSnapshot::new(
                    PresenceAvailability::Away,
                    Some("Sketching"),
                )))
            } else {
                waiter.set(Some(cx.waker().clone()));
                Poll::Pending
            }
        }
    }));
    let dropped = Rc::new(Cell::new(false));
    let pending_read: AccountPresenceFuture = Box::pin({
        let probe = DropSignal(dropped.clone());
        async move {
            let _probe = probe;
            pending().await
        }
    });
    let offline: AccountPresenceFuture =
        Box::pin(async { Ok(PresenceSnapshot::new(PresenceAvailability::Offline, None)) });
    let unsupported: AccountPresenceFuture = Box::pin(async { Err(PresenceError::Unsupported) });
    let requests = Rc::new(PresenceRequests(RefCell::new(VecDeque::from([
        (first.clone(), first_read),
        (first.clone(), pending_read),
        (second.clone(), offline),
        (second.clone(), unsupported),
    ]))));
    let directory = Rc::new(FixtureAccountDirectory {
        accounts: vec![first, second.clone()],
        fail_next: Cell::new(false),
    });
    let room_loads = room_requests(
        (0..2).map(|_| Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture),
    );
    room_loads.expected_accounts.borrow_mut().push(second);
    let window = open_restored_workspace_with_services(cx, room_loads, |services| {
        services
            .with_account_directory(directory)
            .with_presence(requests.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        assert_eq!(
            window.find("profile-presence").label(),
            Some("Checking availability…")
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.press("down", cx);
        window.press("down", cx);
    })
    .unwrap();
    cx.run_until_parked();
    released.set(true);
    waiter.take().expect("presence read was polled").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("profile-presence").label(),
            Some("Away · Sketching")
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("preferences-category-appearance");
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_menu(window, cx);
        assert_eq!(
            window.find("profile-presence").label(),
            Some("Checking availability…")
        );
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        dropped.get(),
        "closing the menu must drop the presence request"
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    for availability in ["Offline", "Presence unavailable on this server"] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            open_account_menu(window, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let presence = window.find("profile-presence");
            assert_eq!(presence.label(), Some(availability));
            assert!(presence.bounds().right() <= px(620.));
            window.press("escape", cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    assert!(requests.0.borrow().is_empty());
}
