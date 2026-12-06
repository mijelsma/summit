use std::collections::BTreeMap;

use matrix_workspace_core::PinnedMessageError;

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
                ("$locked".into(), Err(PinnedMessageError::MissingKeys)),
            ]))
        }),
    ));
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
    })
    .unwrap();
    release.set(true);
    waiter.take().expect("awaiting sync").wake();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("pinned-message:$locked").is_none());
        window.find_by_label("Pinned message deleted");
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
    let responses: [(Vec<String>, PinnedMessagesFuture); 3] = [
        (
            first_page,
            Box::pin(async move {
                Ok(requested
                    .into_iter()
                    .map(|id| {
                        let error = if id == "$pin-0" {
                            PinnedMessageError::RequestFailed
                        } else {
                            PinnedMessageError::Unavailable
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
                    Err(PinnedMessageError::Unavailable),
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
