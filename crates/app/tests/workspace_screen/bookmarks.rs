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
