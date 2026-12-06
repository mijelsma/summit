use matrix_workspace_core::{MessageReferenceError, MessageThreadPage};

use super::*;

const STUDIO: &str = "!studio:example.org";
const ROOT: &str = "$root";
const REPLY: &str = "$reply";

fn message(id: &str, body: &str) -> Message {
    Message::new(id, "@maya:example.org", "09:57", body)
}

fn choose_thread(window: &mut gpui_kit::Window, cx: &mut gpui_kit::App, event_id: &str) {
    window.render_frame(cx);
    window.click(format!("message-actions-{event_id}"), cx);
    window.render_frame(cx);
    let mut menu = window.within("popup-menu");
    let item = menu
        .find_by_label("View thread")
        .path()
        .last()
        .unwrap()
        .clone();
    menu.click(item, cx);
}

#[gpui_kit::test]
fn thread_retry_keeps_room_draft_and_reuses_the_transaction(cx: &mut TestAppContext) {
    let first = authenticated_account();
    let second = AuthenticatedAccount::new("@bob:example.org".into(), first.homeserver().into());
    let directory = Rc::new(FixtureAccountDirectory {
        accounts: vec![first, second.clone()],
        fail_next: Cell::new(false),
    });
    let source = room_requests(
        (0..3).map(|_| Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture),
    );
    source.expected_accounts.borrow_mut().push(second);
    for _ in 0..3 {
        source.history.borrow_mut().push_back((
            STUDIO,
            Box::pin(async {
                let mut page = RoomHistoryPage::default();
                page.timeline
                    .messages
                    .push(message(ROOT, "Original synthetic message"));
                Ok(page)
            }),
        ));
        source.thread_requests.borrow_mut().push_back((
            ROOT,
            None,
            Box::pin(async {
                Ok(MessageThreadPage {
                    root: Some(Ok(message(ROOT, "Original synthetic message"))),
                    replies: vec![message(REPLY, "Recent synthetic reply")],
                    older: None,
                    missing_keys: false,
                })
            }),
        ));
    }
    source.sends.borrow_mut().extend([
        Box::pin(async { Err(SendTextError::RequestFailed) }) as SendTextFuture,
        Box::pin(async {
            Ok(message("$confirmed", "A threaded reply\nwith two lines")
                .in_thread(Some(ROOT.into())))
        }),
    ]);
    let window = open_restored_workspace_with_services(cx, source.clone(), |services| {
        services.with_account_directory(directory)
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let room_editor = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(room_editor, cx);
        window.input("Channel draft", cx);
        choose_thread(window, cx, ROOT);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Reply in thread").focused(),
            Some(true)
        );
        window.input("A threaded reply", cx);
        window.press("shift-enter", cx);
        window.input("with two lines", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let thread = window.within("message-thread");
        thread.find("composer-send-failed");
        assert_eq!(
            thread.find_by_label("Reply in thread").value(),
            Some("A threaded reply\nwith two lines")
        );
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| choose_thread(window, cx, ROOT))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let thread = window.within("message-thread");
        assert_eq!(thread.find_by_label("Reply in thread").value(), Some(""));
        assert!(thread.try_find("composer-send-failed").is_none());
        window.press("escape", cx);
        window.render_frame(cx);
        open_account_picker(window, cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(500.), px(680.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Channel draft")
        );
        choose_thread(window, cx, ROOT);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let mut thread = window.within("message-thread");
        assert_eq!(
            thread.find_by_label("Reply in thread").value(),
            Some("A threaded reply\nwith two lines")
        );
        thread.click("composer-send", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let thread = window.within("message-thread");
        assert_eq!(thread.find_by_label("Reply in thread").value(), Some(""));
        thread.find(("message-content", 2usize));
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Channel draft")
        );
    })
    .unwrap();
    let sent = source.sent.borrow();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].transaction_id(), sent[1].transaction_id());
    for request in sent.iter() {
        let target = request.thread().unwrap();
        assert_eq!(request.room_id(), STUDIO);
        assert_eq!(target.root_id, ROOT);
        assert_eq!(target.latest_id, REPLY);
        assert_eq!(request.draft().reply_to, None);
    }
}

#[gpui_kit::test]
fn thread_opens_from_a_reply_pages_and_restores_the_room_draft(cx: &mut TestAppContext) {
    let source =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    source.history.borrow_mut().push_back((
        STUDIO,
        Box::pin(async {
            let mut page = RoomHistoryPage::default();
            page.timeline.messages = vec![
                message(ROOT, "Original synthetic message"),
                message(REPLY, "Recent synthetic reply").in_thread(Some(ROOT.into())),
            ];
            Ok(page)
        }),
    ));
    source.thread_requests.borrow_mut().extend([
        (
            ROOT,
            None,
            Box::pin(async {
                Ok(MessageThreadPage {
                    root: Some(Ok(message(ROOT, "Original synthetic message"))),
                    replies: vec![message(REPLY, "Recent synthetic reply")],
                    older: Some("older".into()),
                    missing_keys: false,
                })
            }) as MessageThreadFuture,
        ),
        (
            ROOT,
            Some("older"),
            Box::pin(async { Err(MessageReferenceError::RequestFailed) }),
        ),
        (
            ROOT,
            Some("older"),
            Box::pin(async {
                Ok(MessageThreadPage {
                    root: None,
                    replies: vec![],
                    older: None,
                    missing_keys: true,
                })
            }),
        ),
    ]);
    let cancelled = Rc::new(Cell::new(false));
    let guard = DropSignal(cancelled.clone());
    source.thread_requests.borrow_mut().push_back((
        ROOT,
        None,
        Box::pin(async move {
            let _guard = guard;
            pending().await
        }),
    ));
    let window = open_restored_workspace(cx, source.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let input = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(input, cx);
        window.input("Keep this draft", cx);
        choose_thread(window, cx, REPLY);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let mut thread = window.within("message-thread");
        thread.find(("message-content", 0usize));
        thread.find(("message-content", 1usize));
        thread.click("thread-older", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(500.), px(680.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let mut thread = window.within("message-thread");
        thread.find_by_label("The thread could not be loaded.");
        thread.click("thread-retry", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let mut thread = window.within("message-thread");
        thread.find_by_label("Some replies could not be decrypted.");
        thread.find(("message-content", 0usize));
        thread.click("thread-latest", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Loading thread…");
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cancelled.get());
    assert!(source.thread_requests.borrow().is_empty());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("message-thread").is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep this draft")
        );
    })
    .unwrap();
}
