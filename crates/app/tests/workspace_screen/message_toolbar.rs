use gpui_kit::{
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Role, TouchEvent, TouchId,
    TouchPhase, Window,
};

use super::*;

#[gpui_kit::test]
fn message_action_bars_follow_mouse_keyboard_and_touch_independently(cx: &mut TestAppContext) {
    let source =
        room_requests([Box::pin(async { Ok(vec![joined_channel()]) }) as FixtureRoomListFuture]);
    source.history.borrow_mut().push_back((
        "!studio:example.org",
        Box::pin(async {
            Ok(RoomHistoryPage {
                source: MatrixDataSource::Homeserver,
                timeline: RoomTimeline {
                    messages: vec![
                        Message::new("$first", "Maya", "09:57", "Select this synthetic message"),
                        Message::new("$second", "Jordan", "09:58", "Another synthetic message"),
                    ],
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

    for width in [1180., 620.] {
        cx.simulate_window_resize(window, size(px(width), px(780.)));
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let visible = |window: &Window| {
                let quads = window.painted_quads();
                let scale = window.scale_factor();
                window
                    .find_all_by_label("Message actions")
                    .iter()
                    .filter(|action| action.role() == Some(Role::Group))
                    .filter(|action| {
                        quads.iter().any(|quad| {
                            quad.border_color.a > 0.9
                                && quad.bounds.map(|value| px(value.0 / scale)) == action.bounds()
                        })
                    })
                    .map(|action| {
                        if action.path().contains(&gpui_kit::ElementId::from("$first")) {
                            "$first"
                        } else {
                            assert!(
                                action
                                    .path()
                                    .contains(&gpui_kit::ElementId::from("$second"))
                            );
                            "$second"
                        }
                    })
                    .collect::<Vec<_>>()
            };
            let first = window.find(("message-content", 0usize)).bounds();
            let second = window.find(("message-content", 1usize)).bounds();
            let first_text = point(first.left() + px(8.), first.bottom() - px(8.));
            let second_text = point(second.left() + px(8.), second.bottom() - px(8.));
            let away = point(px(width - 100.), px(180.));
            window.simulate_mouse_move(away, cx);
            window.render_frame(cx);
            assert!(visible(window).is_empty());
            window.simulate_mouse_move(first_text, cx);
            window.render_frame(cx);
            assert_eq!(visible(window), ["$first"]);

            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: first_text,
                    click_count: 1,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: first_text,
                    click_count: 1,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.simulate_mouse_move(away, cx);
            window.render_frame(cx);
            assert!(visible(window).is_empty());

            window.simulate_mouse_move(first_text, cx);
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: first_text,
                    click_count: 1,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            let drag = first_text + point(px(135.), px(0.));
            window.dispatch_event(
                MouseMoveEvent {
                    position: drag,
                    pressed_button: Some(MouseButton::Left),
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: drag,
                    click_count: 1,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.simulate_mouse_move(away, cx);
            window.render_frame(cx);
            assert!(visible(window).is_empty());

            for _ in 0..40 {
                if window.find("message-react-$first").focused() == Some(true) {
                    break;
                }
                window.press("tab", cx);
                window.render_frame(cx);
            }
            assert_eq!(window.find("message-react-$first").focused(), Some(true));
            assert_eq!(visible(window), ["$first"]);

            for (id, position, message) in [(1, second_text, "$second"), (2, first_text, "$first")]
            {
                let tap = TouchEvent {
                    id: TouchId(id),
                    phase: TouchPhase::Started,
                    position,
                    force: None,
                    predicted_position: None,
                };
                window.dispatch_event(tap.clone().to_platform_input(), cx);
                window.dispatch_event(
                    TouchEvent {
                        phase: TouchPhase::Ended,
                        ..tap
                    }
                    .to_platform_input(),
                    cx,
                );
                window.render_frame(cx);
                assert_eq!(visible(window), [message]);
            }
        })
        .unwrap();
    }
}
