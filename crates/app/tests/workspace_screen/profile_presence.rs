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
    PresenceError, PresenceSnapshot, PresenceUpdate, SavePresenceFuture,
};

use super::{
    DropSignal, FixtureAccountDirectory, FixtureRoomListFuture, authenticated_account,
    choose_account_action, joined_channel, open_account_menu, open_account_picker,
    open_restored_workspace_with_services, room_requests,
};

#[derive(Default)]
struct PresenceRequests {
    reads: RefCell<VecDeque<(AuthenticatedAccount, AccountPresenceFuture)>>,
    writes: RefCell<VecDeque<ExpectedPresenceWrite>>,
}

struct ExpectedPresenceWrite {
    account: AuthenticatedAccount,
    update: PresenceUpdate,
    result: Result<(), PresenceError>,
}

impl AccountPresence for PresenceRequests {
    fn load_presence(&self, account: AuthenticatedAccount) -> AccountPresenceFuture {
        let (expected, read) = self
            .reads
            .borrow_mut()
            .pop_front()
            .expect("presence request");
        assert_eq!(account, expected);
        read
    }

    fn save_presence(
        &self,
        account: AuthenticatedAccount,
        update: PresenceUpdate,
    ) -> SavePresenceFuture {
        let expected = self
            .writes
            .borrow_mut()
            .pop_front()
            .expect("presence update");
        assert_eq!(account, expected.account);
        assert_eq!(update, expected.update);
        Box::pin(async move { expected.result })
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
    let requests = Rc::new(PresenceRequests {
        reads: RefCell::new(VecDeque::from([
            (first.clone(), first_read),
            (first.clone(), pending_read),
            (second.clone(), offline),
            (second.clone(), unsupported),
        ])),
        ..Default::default()
    });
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
    assert!(requests.reads.borrow().is_empty());
}

#[gpui_kit::test]
fn closing_the_status_editor_cancels_the_pending_read(cx: &mut TestAppContext) {
    let account = authenticated_account();
    let dropped = Rc::new(Cell::new(false));
    let request: AccountPresenceFuture = Box::pin({
        let probe = DropSignal(dropped.clone());
        async move {
            let _probe = probe;
            pending().await
        }
    });
    let mut reads = VecDeque::new();
    let snapshot: AccountPresenceFuture =
        Box::pin(async { Ok(PresenceSnapshot::new(PresenceAvailability::Active, None)) });
    reads.push_back((account.clone(), snapshot));
    reads.push_back((account, request));
    let requests = Rc::new(PresenceRequests {
        reads: RefCell::new(reads),
        ..Default::default()
    });
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_presence(requests)
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_account_action("Edit status…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("profile-status-dialog");
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(dropped.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("profile-status-dialog").is_none());
        assert_eq!(window.find("workspace-account-menu").focused(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn saves_and_clears_status_and_preserves_a_rejected_edit(cx: &mut TestAppContext) {
    let account = authenticated_account();
    let requests = Rc::new(PresenceRequests::default());
    for (state, status) in [
        (PresenceAvailability::Active, None),
        (PresenceAvailability::Active, None),
        (PresenceAvailability::Away, Some("Reading")),
        (PresenceAvailability::Away, Some("Reading")),
        (PresenceAvailability::Away, Some("Reading")),
        (PresenceAvailability::Away, Some("Reading")),
    ] {
        let read: AccountPresenceFuture =
            Box::pin(async move { Ok(PresenceSnapshot::new(state, status)) });
        requests
            .reads
            .borrow_mut()
            .push_back((account.clone(), read));
    }
    for outcome in [
        Err(PresenceError::RequestFailed),
        Err(PresenceError::RateLimited),
        Ok(()),
    ] {
        let update =
            PresenceUpdate::parse(Some(PresenceAvailability::Away), Some("Reading")).unwrap();
        requests
            .writes
            .borrow_mut()
            .push_back(ExpectedPresenceWrite {
                account: account.clone(),
                update,
                result: outcome,
            });
    }
    requests
        .writes
        .borrow_mut()
        .push_back(ExpectedPresenceWrite {
            account: account.clone(),
            update: PresenceUpdate::parse(Some(PresenceAvailability::Away), None).unwrap(),
            result: Ok(()),
        });
    requests
        .writes
        .borrow_mut()
        .push_back(ExpectedPresenceWrite {
            account: account.clone(),
            update: PresenceUpdate::parse(None, Some("")).unwrap(),
            result: Ok(()),
        });
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_presence(requests.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_account_action("Edit status…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("profile-status-input").focused(), Some(true));
        window.input("Reading", cx);
        window.click("profile-status-away", cx);
        window.click("save-profile-status", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("profile-status-error").label(),
            Some("Couldn’t save your changes. Your edit is still here.")
        );
        window.click("save-profile-status", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("profile-status-error").label(),
            Some("Your homeserver is limiting status changes. Wait a moment and try again.")
        );
        window.click("save-profile-status", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("profile-status-dialog").is_none());
        choose_account_action("Edit status…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("profile-status-dialog").bounds().right() <= px(620.));
        // Re-selecting the displayed availability is an explicit choice for
        // this client, even when Matrix already reports the same value.
        window.click("profile-status-away", cx);
        window.click("save-profile-status", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("profile-status-dialog").is_none());
        choose_account_action("Edit status…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("end", cx);
        for _ in "Reading".chars() {
            window.press("backspace", cx);
        }
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(requests.reads.borrow().is_empty());
    assert!(requests.writes.borrow().is_empty());
}

#[gpui_kit::test]
fn clears_a_status_after_its_write_could_not_be_confirmed(cx: &mut TestAppContext) {
    let account = authenticated_account();
    let requests = Rc::new(PresenceRequests::default());
    for _ in 0..2 {
        let read: AccountPresenceFuture =
            Box::pin(async { Ok(PresenceSnapshot::new(PresenceAvailability::Active, None)) });
        requests
            .reads
            .borrow_mut()
            .push_back((account.clone(), read));
    }
    for (status, result) in [
        ("Draft status", Err(PresenceError::UnconfirmedWrite)),
        ("", Ok(())),
    ] {
        requests
            .writes
            .borrow_mut()
            .push_back(ExpectedPresenceWrite {
                account: account.clone(),
                update: PresenceUpdate::parse(None, Some(status)).unwrap(),
                result,
            });
    }
    let rooms =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let window = open_restored_workspace_with_services(cx, rooms, |services| {
        services.with_presence(requests.clone())
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        choose_account_action("Edit status…", window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.input("Draft status", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("profile-status-error").label(),
            Some("Couldn’t confirm the save. Your edit is still here.")
        );
        for _ in "Draft status".chars() {
            window.press("backspace", cx);
        }
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(
        requests.writes.borrow().is_empty(),
        "the editor must send an explicit clear"
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("profile-status-dialog").is_none());
    })
    .unwrap();
}
