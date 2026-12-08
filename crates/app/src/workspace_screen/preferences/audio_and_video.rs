use gpui_kit::{AnyElement, Div, IntoElement, div, prelude::*, px};

use crate::design::{
    components::preference_form::{
        checks, description, divider, hint, section, unavailable_button, unavailable_select,
    },
    tokens::{color::Palette, space},
};

pub(super) fn audio_and_video(controls: Option<AnyElement>, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(controls.unwrap_or_else(|| {
            section("Camera")
                .child(unavailable_select("av-camera", "Select a camera", palette))
                .child(hint("Device controls are unavailable.", palette))
                .into_any_element()
        }))
        .child(divider(palette))
        .child(section("When media is playing").child(checks(&[(
            "av-dock-media",
            "Keep media in a corner while navigating",
        )])))
        .child(divider(palette))
        .child(section("When joining a call").child(checks(&[
            ("av-join-muted", "Mute my microphone"),
            ("av-captions", "Turn on captions automatically"),
            (
                "av-large-call-warning",
                "Warn before starting a call in a large room",
            ),
            ("av-background-blur", "Blur my video background"),
            (
                "av-preview",
                "Show an audio and video preview before joining",
            ),
        ])))
        .child(section("When Summit is in the background").child(checks(&[(
            "av-global-mute",
            "Allow a keyboard shortcut to mute the microphone",
        )])))
        .child(
            section("Call motion").child(checks(&[("av-effects", "Allow reactions and effects")])),
        )
        .child(
            section("When alone in a call")
                .child(checks(&[("av-waiting-music", "Play waiting music")]))
                .child(unavailable_select(
                    "av-waiting-time",
                    "After 1 minute",
                    palette,
                ))
                .child(checks(&[(
                    "av-call-reminder",
                    "Remind me to leave after 20 minutes",
                )])),
        )
        .child(divider(palette))
        .child(
            section("When this device locks")
                .child(checks(&[("av-leave-on-lock", "Leave calls automatically")])),
        )
        .child(divider(palette))
        .child(
            section("Troubleshooting")
                .child(description(
                    "Test your audio, video and screen sharing.",
                    palette,
                ))
                .child(unavailable_button("av-test-devices", "Run test", palette)),
        )
}
