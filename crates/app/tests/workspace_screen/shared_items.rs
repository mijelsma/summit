use super::*;

#[gpui_kit::test]
fn returning_to_a_room_restores_older_shared_items_and_preserves_drafts(cx: &mut TestAppContext) {
    let studio = "!studio:example.org";
    let other = "!other:example.org";
    let adapter = room_requests([Box::pin(async move {
        Ok(vec![
            joined_channel(),
            Room::new(other, "other", "", 0, Vec::new()),
        ])
    }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().extend([
        (
            studio,
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: vec![
                            Message::new("$current-file", "Maya", "09:12", "Checklist.pdf")
                                .with_attachment(AttachmentInfo::new("Checklist.pdf", Some(1200))),
                            Message::new("$formatted-link", "Alex", "09:15", "Read the notes")
                                .with_formatted_body(FormattedMessageBody::from_html(
                                    "<p><a href='https://example.test/notes'>notes</a></p>",
                                )),
                        ],
                        ..RoomTimeline::default()
                    },
                    previous: Some("older-items".into()),
                })
            }) as RoomHistoryFuture,
        ),
        (
            studio,
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline::default(),
                    previous: Some("more-items".into()),
                })
            }),
        ),
        (
            studio,
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: vec![
                            Message::new("$older-file", "Sam", "08:50", "Brief.pdf")
                                .with_attachment(AttachmentInfo::new("Brief.pdf", Some(1250))),
                            Message::new(
                                "$older-link",
                                "Sam",
                                "08:52",
                                "https://example.test/brief",
                            ),
                        ],
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }),
        ),
        (
            other,
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline::default(),
                    previous: None,
                })
            }),
        ),
    ]);
    let release = Rc::new(Cell::new(false));
    let waiting = Rc::new(Cell::new(None::<Waker>));
    adapter.updates.borrow_mut().push_back(Box::pin(poll_fn({
        let release = release.clone();
        let waiting = waiting.clone();
        move |cx| {
            if !release.get() {
                waiting.set(Some(cx.waker().clone()));
                return Poll::Pending;
            }
            Poll::Ready(Ok(RoomSyncBatch {
                timelines: vec![RoomTimelineUpdate {
                    room_id: studio.into(),
                    timeline: RoomTimeline {
                        redactions: vec!["$formatted-link".into()],
                        ..RoomTimeline::default()
                    },
                }],
                ..RoomSyncBatch::default()
            }))
        }
    })));
    adapter
        .updates
        .borrow_mut()
        .push_back(Box::pin(async { Err(RoomSyncError::Unavailable) }));
    let window = open_restored_workspace(cx, adapter.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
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
        window.within("message-composer").click(input, cx);
        window.input("Keep my draft", cx);
        window.click("conversation-files-tab", cx);
        window.render_frame(cx);
        window.find_by_label("Checklist.pdf · Maya · 09:12 · Open message");
        window.click("shared-links-filter", cx);
        window.render_frame(cx);
        window.find_by_label("https://example.test/notes · Alex · 09:15 · Open message");
        window.click("load-earlier-history", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        adapter.requested_history.borrow()[1],
        (
            studio.into(),
            RoomHistoryRequest::Before("older-items".into())
        )
    );
    assert_eq!(
        adapter.requested_history.borrow()[2],
        (
            studio.into(),
            RoomHistoryRequest::Before("more-items".into())
        )
    );
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("shared-files-filter", cx);
        window.render_frame(cx);
        window.find_by_label("Brief.pdf · Sam · 08:50 · Open message");
        window.click("shared-links-filter", cx);
        window.render_frame(cx);
        window.find_by_label("https://example.test/brief · Sam · 08:52 · Open message");
        for _ in 0..28 {
            if window.find("shared-item:$older-link:0").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(
            window.find("shared-item:$older-link:0").focused(),
            Some(true)
        );
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-messages-tab").selected(),
            Some(true)
        );
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep my draft")
        );
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click(("room", 1usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    release.set(true);
    waiting.take().expect("waiting for room sync").wake();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("conversation-files-tab", cx);
        window.render_frame(cx);
        window.find("shared-items-empty");
        assert!(window.try_find("shared-item:$older-link:0").is_none());
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep my draft")
        );
        window.find(("status-banner", WorkspaceStatus::Offline as usize));
        window.click("conversation-files-tab", cx);
        window.render_frame(cx);
        window.find_by_label("Checklist.pdf · Maya · 09:12 · Open message");
        window.click("shared-links-filter", cx);
        window.render_frame(cx);
        window.find_by_label("https://example.test/brief · Sam · 08:52 · Open message");
        assert!(window.try_find("shared-item:$formatted-link:0").is_none());
        window.click("room-message-search", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.input("example.test/brief", cx)
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find(("message-search-result", 0usize));
    })
    .unwrap();
    let requests = adapter.requested_history.borrow();
    let recent_rooms: Vec<_> = requests
        .iter()
        .filter(|(_, request)| *request == RoomHistoryRequest::Recent)
        .map(|(room, _)| room.as_str())
        .collect();
    assert_eq!(recent_rooms, [studio, other]);
}

#[gpui_kit::test]
fn shared_item_list_pages_to_the_last_file_with_the_keyboard(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let room_id = "!studio:example.org";
    let messages = (0..40)
        .map(|index| {
            let filename = format!("Report {index}.pdf");
            Message::new(format!("$report-{index}"), "Maya", "09:12", &filename)
                .with_attachment(AttachmentInfo::new(&filename, None))
        })
        .collect();
    let presentation = WorkspacePresentation::new(
        WorkspaceSnapshot::new(
            "Example workspace",
            vec![Room::new(room_id, "studio", "", 0, messages)],
            Some(room_id.into()),
        )
        .unwrap(),
    );
    let window = open_test_workspace(
        cx,
        620.,
        presentation,
        Rc::new(TestAppearanceStore::default()),
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("conversation-files-tab", cx);
        window.render_frame(cx);
        for _ in 0..28 {
            if window.find("shared-item:$report-39:0").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(
            window.find("shared-item:$report-39:0").focused(),
            Some(true)
        );
        window.find("shared-item:$report-39:0");
        assert!(window.try_find("shared-item:$report-0:0").is_none());
        window.press("end", cx);
        window.render_frame(cx);
        window.find("shared-item:$report-0:0");
        assert!(window.try_find("shared-item:$report-39:0").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn plain_message_link_opens_through_the_keyboard_details_menu(cx: &mut TestAppContext) {
    let source =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let url = "https://example.test/guide?x=1&y=2#part";
    source.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async move {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![Message::new(
                        "$plain-link",
                        "Maya",
                        "09:57",
                        format!("Read ({url}), then continue."),
                    )],
                    ..RoomTimeline::default()
                },
                previous: None,
            })
        }),
    ));
    let window = open_restored_workspace(cx, source);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for _ in 0..28 {
            if window.find("message-details").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find("message-details").focused(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        window.within("popup-menu").find_by_label(url);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(), Some(url));
}
