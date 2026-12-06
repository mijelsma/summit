use std::collections::BTreeMap;

use matrix_workspace_core::MessageReferenceError;

use super::*;

const STUDIO: &str = "!studio:example.org";

#[gpui_kit::test]
fn pinned_messages_follow_sync_and_preserve_the_draft_when_revealed(cx: &mut TestAppContext) {
    let source = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel().with_pinned_event_ids(
                ["$recent", "$older", "$locked", "$recent"]
                    .map(str::to_owned)
                    .into(),
            ),
        ])
    }) as FixtureRoomListFuture]);
    source.history.borrow_mut().push_back((
        STUDIO,
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![Message::new(
                        "$recent",
                        "Maya",
                        "09:57",
                        "Recent pinned message",
                    )],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    source.pin_requests.borrow_mut().push_back((
        ["$older", "$locked"].map(str::to_owned).into(),
        Box::pin(async {
            Ok(BTreeMap::from([
                (
                    "$older".into(),
                    Ok(Message::new(
                        "$older",
                        "Sam",
                        "08:42",
                        "Older pinned message",
                    )),
                ),
                ("$locked".into(), Err(MessageReferenceError::MissingKeys)),
            ]))
        }),
    ));
    let link = "https://matrix.to/#/!studio:example.org/$older?via=example.org";
    let stale_link = "https://matrix.to/#/!studio:example.org/$older?via=other.test";
    let copy_waiter = Rc::new(Cell::new(None::<Waker>));
    let release_copy = Rc::new(Cell::new(false));
    source.message_permalink_requests.borrow_mut().extend([
        (
            STUDIO,
            "$older",
            Box::pin(async move { Ok(link.into()) }) as MessagePermalinkFuture,
        ),
        (
            STUDIO,
            "$older",
            Box::pin(poll_fn({
                let copy_waiter = copy_waiter.clone();
                let release_copy = release_copy.clone();
                move |cx| {
                    if release_copy.get() {
                        return Poll::Ready(Ok(stale_link.into()));
                    }
                    copy_waiter.set(Some(cx.waker().clone()));
                    Poll::Pending
                }
            })),
        ),
    ]);
    let release = Rc::new(Cell::new(false));
    let waiter = Rc::new(Cell::new(None::<Waker>));
    source.updates.borrow_mut().push_back(Box::pin(poll_fn({
        let release = release.clone();
        let waiter = waiter.clone();
        move |cx| {
            if !release.get() {
                waiter.set(Some(cx.waker().clone()));
                return Poll::Pending;
            }
            Poll::Ready(Ok(RoomSyncBatch {
                pin_updates: BTreeMap::from([(
                    STUDIO.into(),
                    vec!["$recent".into(), "$older".into()],
                )]),
                timelines: vec![RoomTimelineUpdate {
                    room_id: STUDIO.into(),
                    timeline: RoomTimeline {
                        redactions: vec!["$older".into()],
                        ..RoomTimeline::default()
                    },
                }],
                ..RoomSyncBatch::default()
            }))
        }
    })));
    let window = open_restored_workspace(cx, source.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(source.pin_requests.borrow().len(), 1);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let input = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(input, cx);
        window.input("Saved draft", cx);
        window.click("conversation-pins-tab", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(source.pin_requests.borrow().is_empty());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("pinned-message:$recent");
        window
            .within("pinned-message:$older")
            .find(("message-content", 1usize));
        window.find_by_label("This pin needs encryption keys");
        window.find("retry-pinned-messages");
        assert!(
            window
                .within("pinned-message:$locked")
                .try_find_by_label("Copy message link")
                .is_none()
        );
        let copy = "copy-referenced-message-link:$older";
        for _ in 0..28 {
            if window.find(copy).focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find(copy).focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
            .as_deref(),
        Some(link)
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("copy-referenced-message-link:$older", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(source.message_permalink_requests.borrow().is_empty());
    release.set(true);
    waiter.take().expect("awaiting sync").wake();
    cx.run_until_parked();
    release_copy.set(true);
    copy_waiter.take().expect("awaiting permalink").wake();
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
            .as_deref(),
        Some(link)
    );
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("pinned-message:$locked").is_none());
        window.find_by_label("Pinned message deleted");
        assert!(
            window
                .try_find("copy-referenced-message-link:$older")
                .is_none()
        );
        assert!(
            window
                .within("pinned-message:$older")
                .try_find(("message-content", 1usize))
                .is_none()
        );
        for _ in 0..28 {
            if window.find("reveal-pin:$recent").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find("reveal-pin:$recent").focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-messages-tab").selected(),
            Some(true)
        );
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Saved draft")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn leaving_pins_cancels_the_old_page(cx: &mut TestAppContext) {
    let source = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel().with_pinned_event_ids(vec!["$older".into()]),
        ])
    }) as FixtureRoomListFuture]);
    let cancelled = Rc::new(Cell::new(false));
    let guard = DropSignal(cancelled.clone());
    source.pin_requests.borrow_mut().push_back((
        vec!["$older".into()],
        Box::pin(async move {
            let _guard = guard;
            pending().await
        }),
    ));
    let window = open_restored_workspace(cx, source.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        window.click("conversation-pins-tab", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(source.pin_requests.borrow().is_empty());
    assert!(!cancelled.get());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Loading pinned message…");
        window.click("conversation-messages-tab", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cancelled.get());
}

#[gpui_kit::test]
fn pins_fetch_in_pages_and_retry_only_the_failed_rows(cx: &mut TestAppContext) {
    let ids: Vec<_> = (0..13).map(|id| format!("$pin-{id}")).collect();
    let first_page = ids[..12].to_vec();
    let requested = first_page.clone();
    let source =
        room_requests([Box::pin(
            async move { Ok(vec![joined_channel().with_pinned_event_ids(ids)]) },
        ) as FixtureRoomListFuture]);
    let responses: [(Vec<String>, ReferencedMessagesFuture); 3] = [
        (
            first_page,
            Box::pin(async move {
                Ok(requested
                    .into_iter()
                    .map(|id| {
                        let error = if id == "$pin-0" {
                            MessageReferenceError::RequestFailed
                        } else {
                            MessageReferenceError::Unavailable
                        };
                        (id, Err(error))
                    })
                    .collect())
            }),
        ),
        (
            vec!["$pin-0".into()],
            Box::pin(async {
                Ok(BTreeMap::from([(
                    "$pin-0".into(),
                    Ok(Message::new(
                        "$pin-0",
                        "Maya",
                        "09:57",
                        "Pinned after retry",
                    )),
                )]))
            }),
        ),
        (
            vec!["$pin-12".into()],
            Box::pin(async {
                Ok(BTreeMap::from([(
                    "$pin-12".into(),
                    Err(MessageReferenceError::Unavailable),
                )]))
            }),
        ),
    ];
    source.pin_requests.borrow_mut().extend(responses);
    let window = open_restored_workspace(cx, source.clone());
    cx.simulate_window_resize(window, size(px(1180.), px(1080.)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        window.click("conversation-pins-tab", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(source.pin_requests.borrow().len(), 2);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("retry-pinned-messages", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(source.pin_requests.borrow().len(), 1);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window
            .within("pinned-message:$pin-0")
            .find(("message-content", 0usize));
        assert!(window.try_find("retry-pinned-messages").is_none());
        window.click("load-more-pins", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(source.pin_requests.borrow().is_empty());
}

#[gpui_kit::test]
fn edits_message_pins_and_preserves_a_draft_while_sync_confirms_changes(cx: &mut TestAppContext) {
    use matrix_workspace_core::PinChangeError;

    let source = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel()
                .with_pin_management(true)
                .with_pinned_event_ids(vec!["$locked".into()]),
        ])
    }) as FixtureRoomListFuture]);
    source.history.borrow_mut().push_back((
        STUDIO,
        Box::pin(async {
            let mut history = RoomHistoryPage::default();
            history.timeline.messages.push(Message::new(
                "$peer",
                "@bob:example.org",
                "09:12",
                "Keep this",
            ));
            Ok(history)
        }),
    ));
    source.pin_requests.borrow_mut().push_back((
        vec!["$locked".into()],
        Box::pin(async {
            Ok(BTreeMap::from([(
                "$locked".into(),
                Err(MessageReferenceError::MissingKeys),
            )]))
        }),
    ));
    source.pin_changes.borrow_mut().extend([
        (
            "$peer",
            true,
            Box::pin(async { Err(PinChangeError::RequestFailed) }) as PinChangeFuture,
        ),
        ("$peer", true, Box::pin(async { Ok(()) }) as PinChangeFuture),
        (
            "$locked",
            false,
            Box::pin(async { Ok(()) }) as PinChangeFuture,
        ),
    ]);
    let release = Rc::new(Cell::new(0));
    let waiter = Rc::new(Cell::new(None::<Waker>));
    for (index, pins) in [vec!["$locked", "$peer"], vec!["$peer"]]
        .into_iter()
        .enumerate()
    {
        let release = release.clone();
        let waiter = waiter.clone();
        source
            .updates
            .borrow_mut()
            .push_back(Box::pin(poll_fn(move |cx| {
                if release.get() <= index {
                    waiter.set(Some(cx.waker().clone()));
                    return Poll::Pending;
                }
                Poll::Ready(Ok(RoomSyncBatch {
                    pin_updates: BTreeMap::from([(
                        STUDIO.into(),
                        pins.iter().map(|id| (*id).into()).collect(),
                    )]),
                    ..RoomSyncBatch::default()
                }))
            })));
    }
    let advance_sync = |cx: &mut TestAppContext| {
        release.set(release.get() + 1);
        waiter.take().expect("sync waiting").wake();
        cx.run_until_parked();
    };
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
        window.input("Keep my draft", cx);
        window.click("message-actions-$peer", cx);
        window.render_frame(cx);
        window.within("popup-menu").find_by_label("Pin message");
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Couldn’t update the pinned messages");
        window.click("retry-message-pin", cx);
        window.click("conversation-pins-tab", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("This pin needs encryption keys");
        assert!(window.try_find("pinned-message:$peer").is_none());
    })
    .unwrap();
    advance_sync(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("pinned-message:$peer");
        window.click("unpin-message:$locked", cx);
    })
    .unwrap();
    cx.run_until_parked();
    advance_sync(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("pinned-message:$locked").is_none());
        window.find("pinned-message:$peer");
        window.click("conversation-messages-tab", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep my draft")
        );
        window.click("message-actions-$peer", cx);
        window.render_frame(cx);
        window.within("popup-menu").find_by_label("Unpin message");
    })
    .unwrap();
    assert!(source.pin_changes.borrow().is_empty());
}

#[gpui_kit::test]
fn changing_accounts_cancels_the_pending_pin_change_and_applies_room_permissions(
    cx: &mut TestAppContext,
) {
    struct CancellationSignal(Rc<Cell<bool>>);
    impl Drop for CancellationSignal {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    let first = authenticated_account();
    let second = AuthenticatedAccount::new(
        "@reviewer:second.test".into(),
        "https://second.test/".into(),
    );
    let source = room_requests([
        Box::pin(async { Ok(vec![joined_channel().with_pin_management(true)]) })
            as FixtureRoomListFuture,
        Box::pin(async { Ok(vec![joined_channel()]) }),
    ]);
    source.expected_accounts.borrow_mut().push(second.clone());
    for _ in 0..2 {
        source.history.borrow_mut().push_back((
            STUDIO,
            Box::pin(async {
                let mut page = RoomHistoryPage::default();
                page.timeline.messages.push(Message::new(
                    "$peer",
                    "@bob:example.org",
                    "09:12",
                    "A peer message",
                ));
                Ok(page)
            }),
        ));
    }
    let cancelled = Rc::new(Cell::new(false));
    let guard = CancellationSignal(cancelled.clone());
    source.pin_changes.borrow_mut().push_back((
        "$peer",
        true,
        Box::pin(async move {
            let _guard = guard;
            pending().await
        }),
    ));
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
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("message-actions-$peer", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Saving pin change…");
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
        assert!(window.try_find_by_label("Saving pin change…").is_none());
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("message-actions-$peer", cx);
        window.render_frame(cx);
        window
            .within("popup-menu")
            .find_by_label("Copy message link");
        assert!(window.try_find_by_label("Pin message").is_none());
    })
    .unwrap();
}
