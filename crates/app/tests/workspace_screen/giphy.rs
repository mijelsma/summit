use super::*;
use matrix_workspace_core::{
    GifError, GifFuture, GifIntegration, GifPage, GifPreferenceChange, GifPreferences, GifResult,
};

#[derive(Default)]
struct FixtureGiphy {
    state: Cell<GifPreferences>,
    searches: RefCell<Vec<(String, u32)>>,
    downloads: Cell<usize>,
    previews: RefCell<Vec<String>>,
}

impl GifIntegration for FixtureGiphy {
    fn preferences(&self) -> GifFuture<GifPreferences> {
        let state = self.state.get();
        Box::pin(async move { Ok(state) })
    }

    fn update(&self, change: GifPreferenceChange) -> GifFuture<GifPreferences> {
        let mut state = self.state.get();
        match change {
            GifPreferenceChange::Enable(enabled) => state.enabled = enabled,
            GifPreferenceChange::SaveKey(_) => state.has_key = true,
            GifPreferenceChange::RemoveKey => state.has_key = false,
        }
        self.state.set(state);
        Box::pin(async move { Ok(state) })
    }

    fn search(&self, query: String, offset: u32) -> GifFuture<GifPage> {
        assert!(self.state.get().available());
        self.searches.borrow_mut().push((query.clone(), offset));
        if query == "hold" {
            return Box::pin(pending());
        }
        Box::pin(async move {
            if query == "limited" {
                return Err(GifError::RateLimited);
            }
            if query == "invalid" {
                return Err(GifError::InvalidKey);
            }
            if query == "empty" {
                return Ok(GifPage {
                    results: Vec::new(),
                    next_offset: None,
                });
            }
            let (titles, next_offset) = if query == "cat" && offset == 0 {
                ((1..=50).map(|i| format!("Cat {i}")).collect(), Some(50))
            } else if query == "cat" {
                (vec!["Cat 51".to_owned()], None)
            } else if offset == 0 {
                (
                    [
                        "Popcorn reaction",
                        "Wave",
                        "Surprise",
                        "Smile",
                        "Dance",
                        "Cheers",
                        "Laugh",
                        "Hi",
                    ]
                    .map(str::to_owned)
                    .to_vec(),
                    Some(8),
                )
            } else {
                (vec!["Second reaction".to_owned()], None)
            };
            Ok(GifPage {
                results: titles
                    .into_iter()
                    .map(|title| GifResult {
                        title,
                        credit: Some("Fixture artist".into()),
                        previews: vec!["https://i.giphy.com/fixture.gif".parse().unwrap()],
                        original: Some("https://i.giphy.com/fixture.gif".parse().unwrap()),
                    })
                    .collect(),
                next_offset,
            })
        })
    }

    fn preview(&self, result: GifResult) -> GifFuture<Vec<u8>> {
        assert!(self.state.get().available());
        self.previews.borrow_mut().push(result.title);
        Box::pin(async { Ok(animated_gif()) })
    }

    fn download(&self, _: GifResult) -> GifFuture<Vec<u8>> {
        assert!(self.state.get().available());
        let attempt = self.downloads.get();
        self.downloads.set(attempt + 1);
        Box::pin(async move {
            if attempt == 0 {
                Err(GifError::Connection)
            } else {
                Ok(animated_gif())
            }
        })
    }
}

pub(super) fn animated_gif() -> Vec<u8> {
    use image::{Delay, Frame, Rgba, RgbaImage, codecs::gif::GifEncoder};

    let mut bytes = Vec::new();
    let mut encoder = GifEncoder::new(&mut bytes);
    for value in [10, 220] {
        let image = RgbaImage::from_pixel(12, 12, Rgba([value, 25, 45, 255]));
        encoder
            .encode_frame(Frame::from_parts(
                image,
                0,
                0,
                Delay::from_numer_denom_ms(100, 1),
            ))
            .unwrap();
    }
    drop(encoder);
    bytes
}

#[gpui_kit::test]
fn gif_preferences_require_an_opt_in_and_key_and_allow_removing_it(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let provider = Rc::new(FixtureGiphy::default());
    let window = open_restored_workspace_with_screen(cx, adapter, |services| services, {
        let provider = provider.clone();
        move |workspace, window, cx| workspace.with_gif_integration(provider, window, cx)
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        assert!(window.try_find("composer-gif-picker").is_none());
        window.click("workspace-preferences", cx);
        window.render_frame(cx);
        let initial_size = window.find("preferences-content").bounds().size;
        let appearance_label = window
            .within("preferences-category-appearance")
            .find("category-label")
            .bounds();
        let appearance_icon = window
            .within("preferences-category-appearance")
            .find("category-icon")
            .bounds();
        for category in [
            "preferences-category-notifications",
            "preferences-category-messages-and-media",
        ] {
            assert_eq!(
                window
                    .within(category)
                    .find("category-label")
                    .bounds()
                    .left(),
                appearance_label.left()
            );
            assert_eq!(
                window
                    .within(category)
                    .find("category-icon")
                    .bounds()
                    .left(),
                appearance_icon.left()
            );
        }
        window.click("preferences-category-messages-and-media", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("preferences-content").bounds().size,
            initial_size
        );
        window.scroll(
            "preferences-page-scroll",
            gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-1_500.))),
            cx,
        );
        window.render_frame(cx);
        assert!(window.find("enable-online-gifs").visible());
        window.click("enable-online-gifs", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        provider.state.get(),
        GifPreferences {
            enabled: true,
            has_key: false
        }
    );
    assert!(provider.searches.borrow().is_empty());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("composer-gif-picker").is_none());
        let field = window
            .find_by_label("GIPHY API-sleutel")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("gif-preferences").click(field, cx);
        window.input("fixture-key", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(provider.state.get().available());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("remove-giphy-key", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(!provider.state.get().available());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("composer-gif-picker").is_none());
    })
    .unwrap();
    assert!(provider.searches.borrow().is_empty());
    assert!(provider.previews.borrow().is_empty());
    assert_eq!(provider.downloads.get(), 0);
}

#[gpui_kit::test]
fn searches_explicitly_and_retries_gif_delivery_with_the_same_matrix_transaction(
    cx: &mut TestAppContext,
) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    adapter.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async { Ok(RoomHistoryPage::default()) }),
    ));
    adapter.uploads.borrow_mut().extend([
        Box::pin(async { Err(SendAttachmentError::RequestFailed) }) as SendAttachmentFuture,
        Box::pin(async {
            Ok(
                Message::new("$gif", "@alice:example.org", "09:12", "Second reaction.gif")
                    .with_attachment(AttachmentInfo::new("Second reaction.gif", None)),
            )
        }),
    ]);
    let provider = Rc::new(FixtureGiphy::default());
    provider.state.set(GifPreferences {
        enabled: true,
        has_key: true,
    });
    let window = open_restored_workspace_with_screen(cx, adapter.clone(), |services| services, {
        let provider = provider.clone();
        move |workspace, window, cx| workspace.with_gif_integration(provider, window, cx)
    });
    cx.run_until_parked();
    cx.simulate_window_resize(window, size(px(620.), px(760.)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-channel-navigation", cx);
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        let composer = window
            .find_by_label("Message #studio")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("message-composer").click(composer, cx);
        window.input("Keep this draft", cx);
        window.click("composer-gif-picker", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Search GIPHY").focused(), Some(true));
        window.input("hold", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(provider.searches.borrow().is_empty());
    cx.update_window(window, |_, window, cx| window.press("enter", cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        provider.searches.borrow().as_slice(),
        [("hold".to_owned(), 0)]
    );
    for (query, expected) in [
        ("limited", "GIPHY is limiting requests. Try again later."),
        (
            "invalid",
            "GIPHY rejected the API key. Check it in Preferences.",
        ),
        ("empty", "No matching GIFs"),
    ] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.press(
                if cfg!(target_os = "macos") {
                    "cmd-a"
                } else {
                    "ctrl-a"
                },
                cx,
            );
            window.input(query, cx);
            window.press("enter", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.find_by_label(expected);
        })
        .unwrap();
    }
    assert_eq!(provider.searches.borrow().len(), 4);
    cx.update_window(window, |_, window, cx| {
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        window.input("popcorn", cx);
        window.click("search-giphy", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let first = window
            .find_by_label("Popcorn reaction by Fixture artist")
            .bounds();
        let second = window.find_by_label("Wave by Fixture artist").bounds();
        assert_eq!(first.top(), second.top());
        assert!(second.left() > first.left());
        assert!(window.try_find("more-giphy-results").is_none());
        window.scroll(
            "gif-results-grid",
            gpui_kit::ScrollDelta::Pixels(point(px(0.), px(-600.))),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Second reaction by Fixture artist");
        assert_eq!(provider.downloads.get(), 0);
        let search = window
            .find_by_label("Search GIPHY")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("gif-picker").click(search, cx);
        window.press("tab", cx);
        window.press("tab", cx);
        window.render_frame(cx);
        assert_eq!(window.find("gif-results-grid").focused(), Some(true));
        window.press("end", cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("GIPHY could not be reached. Check your connection and try again.");
        assert!(adapter.uploaded.borrow().is_empty());
        window.click("gif-picker-attach", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("gif-picker").is_none());
        assert!(adapter.uploaded.borrow().is_empty());
        window.find("composer-remove-attachment");
        window.click("composer-send", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find("composer-send-failed");
        window.click("composer-send", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("composer-send-failed").is_none());
        assert_eq!(
            window.find_by_label("Message #studio").value(),
            Some("Keep this draft")
        );
    })
    .unwrap();

    let requests = adapter.uploaded.borrow();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].transaction_id(), requests[1].transaction_id());
    assert!(
        requests
            .iter()
            .all(|request| request.room_id() == "!studio:example.org"
                && request.info().name() == "Second reaction.gif"
                && request.bytes() == animated_gif())
    );
    assert_eq!(provider.downloads.get(), 2);
    assert_eq!(
        provider.searches.borrow().last(),
        Some(&("popcorn".to_owned(), 8))
    );
}

#[gpui_kit::test]
fn debounces_gif_search_and_reuses_results_and_previews_while_scrolling(cx: &mut TestAppContext) {
    let adapter =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let provider = Rc::new(FixtureGiphy::default());
    provider.state.set(GifPreferences {
        enabled: true,
        has_key: true,
    });
    let window = open_restored_workspace_with_screen(cx, adapter, |services| services, {
        let provider = provider.clone();
        move |workspace, window, cx| workspace.with_gif_integration(provider, window, cx)
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
        window.render_frame(cx);
        window.click("composer-gif-picker", cx);
    })
    .unwrap();
    cx.run_until_parked();
    for (letter, pause) in [("c", 650), ("a", 650), ("t", 999)] {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.input(letter, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.find_by_label("Searching GIPHY…");
        })
        .unwrap();
        cx.executor().advance_clock(Duration::from_millis(pause));
        cx.run_until_parked();
        assert!(provider.searches.borrow().is_empty());
    }
    cx.executor().advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    assert_eq!(
        provider.searches.borrow().as_slice(),
        [("cat".to_owned(), 0)]
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("gif-picker-status").is_none());
        window.find_by_label("Cat 1 by Fixture artist");
    })
    .unwrap();
    cx.run_until_parked();

    for delta in [-620., 620.] {
        cx.update_window(window, |_, window, cx| {
            window.scroll(
                "gif-results-grid",
                gpui_kit::ScrollDelta::Pixels(point(px(0.), px(delta))),
                cx,
            );
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    assert_eq!(provider.searches.borrow().len(), 1);
    assert_eq!(
        provider
            .previews
            .borrow()
            .iter()
            .filter(|title| title.as_str() == "Cat 1")
            .count(),
        1
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Cat 1 by Fixture artist");
        window.scroll(
            "gif-results-grid",
            gpui_kit::ScrollDelta::Pixels(point(px(0.), px(-2400.))),
            cx,
        );
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        provider.searches.borrow().as_slice(),
        [("cat".to_owned(), 0), ("cat".to_owned(), 50)]
    );
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.find_by_label("Cat 50 by Fixture artist");
        window.find_by_label("Cat 51 by Fixture artist");
        let field = window
            .find_by_label("Search GIPHY")
            .path()
            .last()
            .unwrap()
            .clone();
        window.within("gif-picker").click(field, cx);
        // A completed query can be submitted again without using another request.
        window.press("enter", cx);
        window.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        window.press("backspace", cx);
        window.input("dog", cx);
        window.press("escape", cx);
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_millis(1050));
    cx.run_until_parked();
    assert_eq!(
        provider.searches.borrow().as_slice(),
        [("cat".to_owned(), 0), ("cat".to_owned(), 50)]
    );
}

#[gpui_kit::test]
fn ready_matrix_gif_omits_the_filename_card_but_regular_files_keep_it(cx: &mut TestAppContext) {
    let source =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    let bytes = animated_gif();
    let byte_count = bytes.len() as u64;
    source.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async move {
            let mut page = RoomHistoryPage::default();
            page.timeline.messages = vec![
                Message::new("$animated", "Maya", "09:57", "synthetic.gif").with_attachment(
                    AttachmentInfo::new("synthetic.gif", Some(byte_count))
                        .with_kind(AttachmentKind::Image),
                ),
                Message::new("$file", "Maya", "09:58", "notes.txt")
                    .with_attachment(AttachmentInfo::new("notes.txt", Some(42))),
            ];
            Ok(page)
        }),
    ));
    source
        .downloads
        .borrow_mut()
        .push_back(Box::pin(async move { Ok(bytes) }));
    let window = open_restored_workspace(cx, source);
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click(("room", 0usize), cx);
    })
    .unwrap();
    cx.run_until_parked();
    for width in [1180., 360.] {
        cx.simulate_window_resize(window, size(px(width), px(780.)));
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let image = window.within(("message-content", 0usize));
            assert!(image.try_find("attachment-card").is_none());
            assert_eq!(
                image.find("attachment-thumbnail-image").label(),
                Some("synthetic.gif")
            );
            image.find("preview-attachment-$animated");
            image.find("save-attachment-$animated");
            let file = window.within(("message-content", 1usize));
            assert_eq!(
                file.find("attachment-card").label(),
                Some("notes.txt · 42 B")
            );
            file.find("save-attachment-$file");
        })
        .unwrap();
    }
}
