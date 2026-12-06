use gpui_kit::{
    Anchor, AnimationExt, AnyElement, Context, FocusHandle, FontWeight, IntoElement,
    SpringAnimation, SpringConfig, TestSupportExt as _, Window,
    assets::IconName,
    component::{
        Icon, Placement,
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenuItem},
        popover::{Popover, PopoverState},
    },
    div, linear_color_stop, linear_gradient,
    prelude::*,
    px, rgb,
};

use crate::{
    design::tokens::{color::Palette, dimension, radius, space, typography},
    focus_mode::{FocusDuration, FocusMode},
    workspace_screen::OpenAvailabilityPreferences,
};

// A filled companion to the shared outline moon icon.
const FILLED_MOON: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12.4 2.5a9.5 9.5 0 1 0 9.1 12.2c.2-.6-.4-1.1-.9-.9-1 .4-1.9.5-2.9.5a7.3 7.3 0 0 1-4.9-10.9c.3-.5.1-.9-.4-.9Z"/></svg>"#;

pub(crate) fn workspace_focus_control(
    focus: &FocusHandle,
    nav_button: ButtonCustomVariant,
    palette: Palette,
    active: bool,
    anchor: Anchor,
) -> AnyElement {
    let focus = focus.clone();
    let placement = if anchor == Anchor::LeftCenter {
        Placement::Right
    } else {
        Placement::Bottom
    };

    let trigger = Button::new("workspace-focus-mode")
        .compact()
        .custom(if active {
            nav_button
                .color(rgb(palette.nav_active).into())
                .foreground(rgb(palette.nav_active_text).into())
                .hover(rgb(palette.nav_active).into())
                .active(rgb(palette.nav_active).into())
        } else {
            nav_button.color(rgb(palette.nav_search).into())
        })
        .size(px(dimension::RAIL_DESTINATION_MARK))
        .flex_shrink_0()
        .rounded_full()
        .child(focus_symbol(active))
        .accessibility_label("Focus mode")
        .toggled(active)
        .tooltip(if active {
            "Focus is on · Manage Focus mode"
        } else {
            "Turn on Focus mode\nPause notifications and soften unread indicators."
        })
        .tooltip_placement(placement)
        .track_focus(&focus);

    Popover::new("workspace-focus-panel")
        .anchor(anchor)
        .offset(px(space::SM))
        .bg(rgb(palette.surface))
        .border_color(rgb(palette.border_strong))
        .rounded(px(radius::LG))
        .trigger(trigger)
        .when(!active, |popover| popover.open(false))
        .on_open_change(|open, _, cx| {
            if *open {
                FocusMode::start(cx);
            }
        })
        .content(move |_, window, cx| focus_panel(palette, &focus, window, cx))
        .into_any_element()
}

fn focus_symbol(active: bool) -> impl IntoElement {
    div().relative().size(px(19.)).with_spring(
        "focus-symbol-transition",
        SpringAnimation::new(SpringConfig::new(440., 38., 1.)).to(if active { 1. } else { 0. }),
        |symbol, progress: f32| {
            let progress = progress.clamp(0., 1.);
            symbol
                .child(
                    div()
                        .absolute()
                        .top(px(-space::XS * progress))
                        .left_0()
                        .opacity(1. - progress)
                        .child(Icon::new(IconName::Moon).size(px(19.))),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(space::XS * (1. - progress)))
                        .left_0()
                        .opacity(progress)
                        .child(Icon::new(IconName::Moon).data(FILLED_MOON).size(px(19.))),
                )
        },
    )
}

fn focus_panel(
    palette: Palette,
    trigger_focus: &FocusHandle,
    window: &Window,
    cx: &Context<PopoverState>,
) -> AnyElement {
    let duration = FocusMode::duration(cx).unwrap_or_default();
    let state = cx.weak_entity();
    let preferences = Button::new("focus-availability-preferences")
        .ghost()
        .compact()
        .icon(IconName::Settings)
        .accessibility_label("Availability preferences")
        .tooltip("Availability preferences")
        .on_click({
            let state = state.clone();
            let focus = trigger_focus.clone();
            move |_, window, cx| {
                let _ = state.update(cx, |state, cx| state.dismiss(window, cx));
                focus.focus(window, cx);
                let focus = focus.clone();
                window.defer(cx, move |window, cx| {
                    focus.dispatch_action(&OpenAvailabilityPreferences, window, cx);
                });
            }
        });
    let focus = trigger_focus.clone();
    let turn_off = Button::new("focus-turn-off")
        .ghost()
        .compact()
        .label("Turn off Focus mode")
        .on_click(move |_, window, cx| {
            let _ = state.update(cx, |state, cx| state.dismiss(window, cx));
            FocusMode::stop(cx);
            focus.focus(window, cx);
        });
    div()
        .id("focus-mode-panel")
        .test_support()
        .w(px(dimension::FOCUS_PANEL_WIDTH).min(window.viewport_size().width - px(2. * space::XL)))
        .flex()
        .flex_col()
        .gap(px(space::MD))
        .text_color(rgb(palette.text))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(space::SM))
                .child(
                    div()
                        .text_size(px(typography::TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Focus mode is on"),
                )
                .child(preferences),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(space::MD))
                .p(px(space::MD))
                .rounded(px(radius::MD))
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(rgb(palette.surface_subtle), 0.),
                    linear_color_stop(rgb(palette.accent_soft), 1.),
                ))
                .child(div().text_size(px(29.)).child("🔭"))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Take a quiet moment"),
                        )
                        .child(
                            div()
                                .text_color(rgb(palette.text_muted))
                                .child("Message notifications paused"),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(space::XS))
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Duration"))
                .child(
                    Button::new("focus-duration")
                        .outline()
                        .accessibility_label(format!("Focus duration, {}", duration.label()))
                        .w_full()
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(duration.label())
                                .child(Icon::new(IconName::ChevronDown).size(px(14.))),
                        )
                        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                            FocusDuration::ALL.into_iter().fold(
                                menu.accessibility_label("Focus duration"),
                                |menu, choice| {
                                    menu.item(
                                        PopupMenuItem::new(choice.label())
                                            .checked(choice == duration)
                                            .on_click(move |_, _, cx| {
                                                FocusMode::set_duration(choice, cx);
                                            }),
                                    )
                                },
                            )
                        }),
                ),
        )
        .child(div().flex().justify_end().child(turn_off))
        .into_any_element()
}
