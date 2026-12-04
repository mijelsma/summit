use std::rc::Rc;

use gpui_kit::component::{
    button::{Button, ButtonVariants as _},
    input::{Input, InputState},
};
use gpui_kit::{
    App, Entity, IntoElement, Role, TestSupportExt as _, Window, div, prelude::*, px, rgb,
};
use matrix_workspace_core::{HomeserverDiscoveryError, HomeserverDiscoveryResult};

use crate::{
    design::tokens::{color::Palette, space, typography},
    homeserver_connection_state::HomeserverConnectionState,
};

type ConnectHomeserver = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn homeserver_connection(
    input: Entity<InputState>,
    state: HomeserverConnectionState,
    narrow: bool,
    on_connect: ConnectHomeserver,
    palette: Palette,
) -> impl IntoElement {
    let checking = state == HomeserverConnectionState::Checking;

    div()
        .id("homeserver-connection")
        .test_support()
        .px(px(if narrow { space::LG } else { space::XXL }))
        .py(px(space::MD))
        .flex()
        .flex_col()
        .gap(px(space::MD))
        .border_b_1()
        .border_color(rgb(palette.border))
        .bg(rgb(palette.surface_subtle))
        .child(
            div()
                .id("homeserver-controls")
                .test_support()
                .w_full()
                .flex()
                .items_center()
                .gap(px(space::SM))
                .child(
                    Input::new(&input)
                        .id("homeserver-input")
                        .aria_label("Matrix homeserver")
                        .w_full(),
                )
                .child(
                    Button::new("homeserver-check")
                        .primary()
                        .label(if checking {
                            "Check again"
                        } else {
                            "Check server"
                        })
                        .on_click(move |_, window, cx| on_connect(window, cx)),
                ),
        )
        .children(
            status_content(&state, palette).map(|(symbol, status, status_color)| {
                div()
                    .id("homeserver-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(status.clone())
                    .flex()
                    .gap(px(space::XS))
                    .text_size(px(typography::SECTION))
                    .text_color(rgb(status_color))
                    .child(div().flex_shrink_0().child(symbol))
                    .child(
                        div()
                            .min_w(px(0.))
                            .flex_1()
                            .whitespace_normal()
                            .child(status),
                    )
            }),
        )
}

fn status_content(
    state: &HomeserverConnectionState,
    palette: Palette,
) -> Option<(&'static str, String, u32)> {
    Some(match state {
        HomeserverConnectionState::Idle => return None,
        HomeserverConnectionState::Checking => (
            "↻",
            "Discovering and checking the server…".into(),
            palette.accent,
        ),
        HomeserverConnectionState::Available(result) => {
            ("✓", available_status(result), palette.success)
        }
        HomeserverConnectionState::Failed(error) => {
            ("!", error_message(*error).into(), palette.danger)
        }
    })
}

fn available_status(result: &HomeserverDiscoveryResult) -> String {
    let server = format!("Server available at {}", result.resolved_homeserver());
    match result.sign_in_capabilities() {
        Some(capabilities) if capabilities.has_supported_method() => server,
        Some(_) => format!("{server} · No supported sign-in method advertised"),
        None => format!("{server} · Sign-in methods unavailable; check again"),
    }
}

fn error_message(error: HomeserverDiscoveryError) -> &'static str {
    match error {
        HomeserverDiscoveryError::InvalidInput => {
            "Enter a server name or secure Matrix homeserver URL"
        }
        HomeserverDiscoveryError::DiscoveryFailed => {
            "The homeserver could not be discovered from that server name"
        }
        HomeserverDiscoveryError::ConnectionFailed => "The homeserver could not be reached",
        HomeserverDiscoveryError::UnsupportedServer => {
            "The server did not return supported Matrix versions"
        }
    }
}
