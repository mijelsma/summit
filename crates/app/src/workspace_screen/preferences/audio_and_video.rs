use gpui_kit::{
    Div, Role, TestSupportExt as _,
    assets::IconName,
    component::{Icon, Sizable as _},
    div,
    prelude::*,
    px, rgb,
};

use crate::design::components::preference_form::{
    check, checks, description, divider, hint, section, unavailable_button, unavailable_select,
};
use crate::design::tokens::{color::Palette, dimension, radius, space};

fn camera_preview(palette: Palette) -> Div {
    div()
        .w_full()
        .max_w(px(dimension::PREFERENCES_CAMERA_PREVIEW_WIDTH))
        .aspect_ratio(16. / 9.)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(space::SM))
        .rounded(px(radius::MD))
        .border_1()
        .border_color(rgb(palette.border))
        .bg(rgb(palette.surface_subtle))
        .text_color(rgb(palette.text_muted))
        .child(Icon::new(IconName::Video).large())
        .child("Camera preview")
}

pub(super) fn audio_and_video(palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(space::XL))
        .child(
            section("Camera")
                .child(camera_preview(palette))
                .child(unavailable_select("av-camera", "Select a camera", palette).max_w_full()),
        )
        .child(divider(palette))
        .child(
            section("Microphone")
                .child(
                    unavailable_select("av-microphone", "Select a microphone", palette)
                        .max_w_full(),
                )
                .child(
                    div()
                        .id("av-input-meter")
                        .test_support()
                        .flex()
                        .items_center()
                        .gap(px(space::MD))
                        .role(Role::Status)
                        .aria_label("Microphone input level")
                        .child(hint("Input level", palette))
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .gap(px(space::XS))
                                .children((0..12).map(|_| {
                                    div()
                                        .flex_1()
                                        .h(px(space::SM))
                                        .rounded_full()
                                        .bg(rgb(palette.border))
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_x(px(space::XL))
                        .gap_y(px(space::SM))
                        .child(check("av-auto-gain", "Automatic gain control", true))
                        .child(check("av-noise", "Noise suppression", true)),
                ),
        )
        .child(
            section("Speaker")
                .child(unavailable_select("av-speaker", "Select a speaker", palette).max_w_full())
                .child(unavailable_button(
                    "av-test-speaker",
                    "Test speaker",
                    palette,
                )),
        )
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
