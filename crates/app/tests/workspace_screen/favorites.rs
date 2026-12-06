use std::collections::BTreeMap;

use matrix_workspace_core::{RoomFavorite, RoomFavoriteError, RoomKind};

use super::*;

const STUDIO: &str = "!studio:example.org";

#[gpui_kit::test]
fn channel_favorites_retry_and_follow_sync_without_losing_a_draft(cx: &mut TestAppContext) {
    let source =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let updates = Rc::new(RefCell::new(VecDeque::new()));
    let waiting = Rc::new(Cell::new(None::<Waker>));
    for _ in 0..2 {
        let updates = updates.clone();
        let waiting = waiting.clone();
        source
            .updates
            .borrow_mut()
            .push_back(Box::pin(poll_fn(move |cx| {
                let Some(favorite) = updates.borrow_mut().pop_front() else {
                    waiting.set(Some(cx.waker().clone()));
                    return Poll::Pending;
                };
                Poll::Ready(Ok(RoomSyncBatch {
                    favorite_updates: BTreeMap::from([(STUDIO.into(), favorite)]),
                    ..RoomSyncBatch::default()
                }))
            })));
    }
    let publish_favorite = |favorite| {
        updates.borrow_mut().push_back(favorite);
        waiting.take().expect("awaiting sync").wake();
    };
    let requests: [(bool, RoomFavoriteFuture); 3] = [
        (
            true,
            Box::pin(async { Err(RoomFavoriteError::RequestFailed) }),
        ),
        (true, Box::pin(async { Ok(()) })),
        (false, Box::pin(async { Ok(()) })),
    ];
    source.favorites.borrow_mut().extend(
        requests
            .into_iter()
            .map(|(value, result)| (STUDIO, value, result)),
    );
    let window = open_restored_workspace(cx, source.clone());
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("starred-section").is_none());
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("A draft for later", cx);
        window.click("toggle-room-favorite", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Star channel");
        window.find("room-favorite-save-failed");
        window.click("retry-room-favorite", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Saving starred channel");
        assert!(window.try_find("starred-section").is_none());
    })
    .unwrap();
    publish_favorite(Some(RoomFavorite::new(Some(0.5))));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("starred-section");
        window.find_by_label("Unstar channel");
        window.click(("starred-room", 0usize), cx);
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("A draft for later")
        );
    })
    .unwrap();
    cx.simulate_window_resize(window, size(px(620.), px(780.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Unstar channel");
        for _ in 0..24 {
            if window.find("toggle-room-favorite").focused() == Some(true) {
                break;
            }
            window.press("tab", cx);
            window.render_frame(cx);
        }
        assert_eq!(window.find("toggle-room-favorite").focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(source.favorites.borrow().is_empty());
    publish_favorite(None);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Star channel");
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        assert!(window.try_find("starred-section").is_none());
        window.find(("room", 0usize));
    })
    .unwrap();
}

#[gpui_kit::test]
fn starred_home_uses_server_tag_order_and_excludes_direct_conversations(cx: &mut TestAppContext) {
    let mut studio = joined_channel();
    studio.favorite = Some(RoomFavorite::new(Some(0.9)));
    let mut updates = Room::new("!updates:example.org", "updates", "", 0, Vec::new());
    updates.favorite = Some(RoomFavorite::new(Some(0.2)));
    let mut direct =
        Room::new("!direct:example.org", "Alex", "", 0, Vec::new()).with_kind(RoomKind::Direct);
    direct.favorite = Some(RoomFavorite::default());
    let source = room_requests([
        Box::pin(async move { Ok(vec![studio, updates, direct]) }) as FixtureRoomListFuture
    ]);
    source
        .spaces
        .borrow_mut()
        .extend(["design", "product"].map(|name| MatrixSpace {
            id: format!("!{name}:example.org"),
            name: name.into(),
            child_ids: vec![STUDIO.into()],
        }));
    let window = open_restored_workspace(cx, source);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(("starred-room", 0usize)).label(),
            Some("Open #updates")
        );
        assert_eq!(
            window.find(("starred-room", 1usize)).label(),
            Some("Open #studio")
        );
        assert!(window.try_find(("starred-room", 2usize)).is_none());
        window.click("rail-dms", cx);
        window.render_frame(cx);
        assert!(window.try_find("starred-section").is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn changing_accounts_cancels_the_in_flight_favorite_write(cx: &mut TestAppContext) {
    let first = authenticated_account();
    let second =
        AuthenticatedAccount::new("@alice:second.test".into(), "https://second.test/".into());
    let source = room_requests([
        Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture,
        Box::pin(async {
            let mut other_studio = joined_channel();
            other_studio.favorite = Some(RoomFavorite::default());
            Ok(vec![other_studio])
        }),
    ]);
    source.expected_accounts.borrow_mut().push(second.clone());
    let cancelled = Rc::new(Cell::new(false));
    let guard = DropSignal(cancelled.clone());
    source.favorites.borrow_mut().push_back((
        STUDIO,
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
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        window.click("toggle-room-favorite", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Saving starred channel");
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
        window.find("starred-section");
        window.click(("starred-room", 0usize), cx);
        window.render_frame(cx);
        window.find_by_label("Unstar channel");
        assert!(window.try_find("room-favorite-save-failed").is_none());
    })
    .unwrap();
}
