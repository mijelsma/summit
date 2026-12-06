use matrix_workspace_core::MessagePermalinkError;

use super::*;

const STUDIO: &str = "!studio:example.org";
const ENGINEERING: &str = "!engineering:example.org";
const EVENT: &str = "$peer";
const LINK: &str = "https://matrix.to/#/!studio:example.org/$peer?via=example.org";

fn pending_copy() -> (Rc<Cell<bool>>, MessagePermalinkFuture) {
    struct DropSignal(Rc<Cell<bool>>);
    impl Drop for DropSignal {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }
    let cancelled = Rc::new(Cell::new(false));
    let guard = DropSignal(cancelled.clone());
    (
        cancelled,
        Box::pin(async move {
            let _guard = guard;
            pending().await
        }),
    )
}

fn history_with_peer_message() -> RoomHistoryPage {
    let mut page = RoomHistoryPage::default();
    page.timeline.messages.push(Message::new(
        EVENT,
        "@bob:example.org",
        "09:12",
        "Synthetic peer message",
    ));
    page
}

fn choose_copy(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    window.render_frame(cx);
    window.click("message-actions-$peer", cx);
    window.render_frame(cx);
    let menu = window.within("popup-menu");
    menu.find_by_label("Copy message link");
    assert!(window.try_find_by_label("Edit message").is_none());
    assert!(window.try_find_by_label("Delete message").is_none());
    window.press("down", cx);
    window.press("enter", cx);
}

#[gpui_kit::test]
fn copies_a_peer_message_link_and_replaces_or_cancels_pending_copies(cx: &mut TestAppContext) {
    let source = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel(),
            Room::new(ENGINEERING, "engineering", "", 0, vec![]),
        ])
    }) as FixtureRoomListFuture]);
    source.history.borrow_mut().extend([
        (
            STUDIO,
            Box::pin(async { Ok(history_with_peer_message()) }) as RoomHistoryFuture,
        ),
        (
            ENGINEERING,
            Box::pin(async { Ok(RoomHistoryPage::default()) }) as RoomHistoryFuture,
        ),
        (
            STUDIO,
            Box::pin(async { Ok(history_with_peer_message()) }) as RoomHistoryFuture,
        ),
    ]);
    let (old_cancelled, old_result) = pending_copy();
    let (room_cancelled, room_result) = pending_copy();
    source.message_permalink_requests.borrow_mut().extend([
        (
            STUDIO,
            EVENT,
            Box::pin(async { Err(MessagePermalinkError::Unavailable) }) as MessagePermalinkFuture,
        ),
        (
            STUDIO,
            EVENT,
            Box::pin(async { Ok(LINK.into()) }) as MessagePermalinkFuture,
        ),
        (STUDIO, EVENT, old_result),
        (
            STUDIO,
            EVENT,
            Box::pin(async { Ok(LINK.into()) }) as MessagePermalinkFuture,
        ),
        (STUDIO, EVENT, room_result),
    ]);
    let window = open_restored_workspace(cx, source.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(composer, cx);
        window.input("Keep my draft", cx);
        choose_copy(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Couldn’t copy the message link");
        window.click("retry-message-link", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Message link copied");
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep my draft")
        );
        choose_copy(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Copying message link…");
        choose_copy(window, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(old_cancelled.get());
    assert_eq!(
        cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
            .as_deref(),
        Some(LINK)
    );

    cx.simulate_window_resize(window, size(px(1180.), px(780.)));
    cx.update_window(window, |_, window, cx| choose_copy(window, cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(room_cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find_by_label("Copying message link…").is_none());
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep my draft")
        );
    })
    .unwrap();
    assert!(source.message_permalink_requests.borrow().is_empty());
    assert_eq!(
        cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
            .as_deref(),
        Some(LINK)
    );
}

#[gpui_kit::test]
fn switching_accounts_cancels_a_message_link_copy(cx: &mut TestAppContext) {
    let first = authenticated_account();
    let second = AuthenticatedAccount::new(
        "@reviewer:second.test".into(),
        "https://second.test/".into(),
    );
    let source = room_requests([
        Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture,
        Box::pin(async { Ok(vec![joined_channel()]) }),
    ]);
    source.expected_accounts.borrow_mut().push(second.clone());
    source
        .history
        .borrow_mut()
        .push_back((STUDIO, Box::pin(async { Ok(history_with_peer_message()) })));
    let (cancelled, result) = pending_copy();
    source
        .message_permalink_requests
        .borrow_mut()
        .push_back((STUDIO, EVENT, result));
    let window = open_restored_workspace_with_services(cx, source, |services| {
        services.with_account_directory(Rc::new(FixtureAccountDirectory {
            accounts: vec![first, second],
            fail_next: Cell::new(false),
        }))
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| choose_copy(window, cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Copying message link…");
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find_by_label("Copying message link…").is_none());
    })
    .unwrap();
}
