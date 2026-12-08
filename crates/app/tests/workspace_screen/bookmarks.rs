use std::collections::BTreeMap;

use matrix_workspace_core::{
    BookmarkStorageError, BookmarkStorageFuture, ConversationBookmarkStore, MessageReferenceError,
};

use super::*;

const ROOM: &str = "!studio:example.org";

#[derive(Default)]
struct FixtureBookmarks {
    ids: RefCell<BTreeMap<(String, String), Vec<String>>>,
    fail_next_write: Cell<bool>,
}

impl ConversationBookmarkStore for FixtureBookmarks {
    fn load_bookmarks(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
    ) -> BookmarkStorageFuture<Vec<String>> {
        let ids = self
            .ids
            .borrow()
            .get(&(account.user_id().into(), room_id))
            .cloned()
            .unwrap_or_default();
        Box::pin(async move { Ok(ids) })
    }

    fn set_bookmark(
        &self,
        account: AuthenticatedAccount,
        room_id: String,
        event_id: String,
        bookmarked: bool,
    ) -> BookmarkStorageFuture<()> {
        if self.fail_next_write.replace(false) {
            return Box::pin(async { Err(BookmarkStorageError) });
        }
        let mut collection = self.ids.borrow_mut();
        let ids = collection
            .entry((account.user_id().into(), room_id))
            .or_default();
        ids.retain(|id| id != &event_id);
        if bookmarked {
            ids.push(event_id);
            ids.sort_unstable();
        }
        Box::pin(async { Ok(()) })
    }
}

#[gpui_kit::test]
fn bookmarks_retry_restore_and_remove_unavailable_messages(cx: &mut TestAppContext) {
    let store = Rc::new(FixtureBookmarks::default());
    let account = authenticated_account();
    let scope = (account.user_id().into(), ROOM.into());
    store
        .ids
        .borrow_mut()
        .insert(scope.clone(), vec!["$locked".into()]);
    store.fail_next_write.set(true);

    let open = |cx: &mut TestAppContext, has_locked: bool| {
        let source =
            room_requests(
                [Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture],
            );
        source.history.borrow_mut().push_back((
            ROOM,
            Box::pin(async {
                Ok(RoomHistoryPage {
                    source: MatrixDataSource::Homeserver,
                    timeline: RoomTimeline {
                        messages: vec![Message::new("$recent", "Maya", "09:57", "Bookmark me")],
                        ..RoomTimeline::default()
                    },
                    previous: None,
                })
            }),
        ));
        if has_locked {
            source.pin_requests.borrow_mut().push_back((
                vec!["$locked".into()],
                Box::pin(async {
                    Ok(BTreeMap::from([(
                        "$locked".into(),
                        Err(MessageReferenceError::MissingKeys),
                    )]))
                }),
            ));
        }
        let window = open_restored_workspace_with_services(cx, source, |services| {
            services.with_bookmark_store(store.clone())
        });
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.click(("room", 0usize), cx))
            .unwrap();
        cx.run_until_parked();
        window
    };

    let window = open(cx, true);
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
        window.click("message-actions-$recent", cx);
        window.render_frame(cx);
        window
            .within("popup-menu")
            .find_by_label("Bookmark message");
        window.press("down", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Couldn’t update the bookmarks");
        window.click("retry-bookmark", cx);
        window.click("conversation-messages-tab", cx);
        window.press("right", cx);
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("conversation-bookmarks-tab").focused(),
            Some(true)
        );
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();

    cx.simulate_window_resize(window, size(px(620.), px(700.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window
            .within("bookmarked-message:$recent")
            .find_by_label("Copy message link");
        window.find_by_label("This bookmark needs encryption keys");
        window.click("remove-bookmark:$locked", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("bookmarked-message:$locked").is_none());
        window.click("reveal-bookmark:$recent", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep my draft")
        );
        assert_eq!(window.find("timeline").focused(), Some(true));
        window.remove_window();
    })
    .unwrap();
    cx.run_until_parked();

    let reopened = open(cx, false);
    cx.update_window(reopened, |_, window, cx| {
        window.render_frame(cx);
        window.click("conversation-bookmarks-tab", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(reopened, |_, window, cx| {
        window.render_frame(cx);
        window.find("bookmarked-message:$recent");
    })
    .unwrap();
    assert_eq!(store.ids.borrow()[&scope], ["$recent"]);
}

#[gpui_kit::test]
fn older_bookmark_and_pin_open_context_without_replacing_the_timeline(cx: &mut TestAppContext) {
    use matrix_workspace_core::MessageContextPage;

    let old = Message::new("$old", "Sam", "08:40", "Archived message");
    let store = Rc::new(FixtureBookmarks::default());
    store.ids.borrow_mut().insert(
        (authenticated_account().user_id().into(), ROOM.into()),
        vec![old.id.clone()],
    );
    let source = room_requests([Box::pin(async {
        Ok(vec![
            joined_channel().with_pinned_event_ids(vec!["$old".into()]),
        ])
    }) as FixtureRoomListFuture]);
    source.history.borrow_mut().push_back((
        ROOM,
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![Message::new("$latest", "Maya", "09:57", "Latest message")],
                    ..RoomTimeline::default()
                },
                previous: Some("older".into()),
            })
        }),
    ));
    for _ in 0..2 {
        let old = old.clone();
        source.pin_requests.borrow_mut().push_back((
            vec![old.id.clone()],
            Box::pin(async move { Ok(BTreeMap::from([(old.id.clone(), Ok(old))])) }),
        ));
    }
    let cancelled = Rc::new(Cell::new(false));
    let signal = DropSignal(cancelled.clone());
    source.context_requests.borrow_mut().extend([
        (
            "$old",
            Box::pin(async { Err(MessageReferenceError::RequestFailed) }) as MessageContextFuture,
        ),
        (
            "$old",
            Box::pin(async move {
                Ok(MessageContextPage {
                    messages: vec![
                        Message::new("$before", "Maya", "08:39", "Preceding message"),
                        old,
                        Message::new("$after", "Sam", "08:41", "Following message"),
                    ],
                    missing_keys: true,
                })
            }),
        ),
        (
            "$old",
            Box::pin(async move {
                let _signal = signal;
                pending().await
            }),
        ),
    ]);
    let window = open_restored_workspace_with_services(cx, source.clone(), |services| {
        services.with_bookmark_store(store)
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.click(composer, cx);
        window.input("Retain this draft", cx);
        window.click("conversation-bookmarks-tab", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("reveal-bookmark:$old", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Could not load message context.");
        window.click("retry-message-context", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(620.), px(700.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let context = window.within("message-context-history");
        context.find(("message-content", 0usize));
        context.find(("message-content", 2usize));
        window
            .within("context-original-message")
            .find(("message-content", 1usize));
        window.find_by_label("Some nearby messages could not be decrypted.");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("context-original-message").is_none());
        window.find("bookmarked-message:$old");
        window.click("conversation-pins-tab", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("reveal-pin:$old", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Loading message context…");
        window.press("escape", cx);
        window.render_frame(cx);
        window.find("pinned-message:$old");
        window.click("conversation-messages-tab", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Retain this draft")
        );
        window.within("timeline").find(("message-content", 0usize));
        assert!(
            window
                .within("timeline")
                .try_find(("message-content", 1usize))
                .is_none()
        );
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cancelled.get());
    assert!(source.context_requests.borrow().is_empty());
}
