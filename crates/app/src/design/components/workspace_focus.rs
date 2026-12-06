mod custom_duration_dialog;
mod panel_state;

use custom_duration_dialog::open_custom_duration;
use gpui_kit::{
    Anchor, AnimationExt, AnyElement, App, Entity, FocusHandle, FontWeight, IntoElement, Role,
    SpringAnimation, SpringConfig, TestSupportExt as _, Transformation, Window,
    assets::IconName,
    base::Popup,
    component::{
        Icon, Placement, ThemeStyled as _,
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenuItem},
    },
    div, linear_color_stop, linear_gradient,
    prelude::*,
    px, radians, rgb,
};
use panel_state::{HoverArea, PanelState};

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
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let focus = focus.clone();
    let state = window.use_keyed_state("workspace-focus-state", cx, |_, cx| PanelState::new(cx));
    let visible = active && state.read(cx).visible;
    let hovered = state.read(cx).button_hovered;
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
        .child(focus_symbol(active, hovered))
        .accessibility_label("Focus mode")
        .toggled(active)
        .aria_expanded(visible)
        .when(!active, |trigger| {
            trigger
                .tooltip("Turn on Focus mode\nPause notifications and soften unread indicators.")
                .tooltip_placement(placement)
        })
        .track_focus(&focus)
        .on_click(window.listener_for(&state, {
            let focus = focus.clone();
            move |state, event: &gpui_kit::ClickEvent, window, cx| {
                state.toggle_clicked(event.mouse_position().is_some(), cx);
                if FocusMode::is_active(cx) {
                    FocusMode::stop(cx);
                } else {
                    FocusMode::start(cx);
                }
                focus.focus(window, cx);
            }
        }));
    let trigger = div()
        .id("focus-trigger-hover")
        .child(trigger)
        .when(active, |holder| {
            holder.aria_description("Press Down Arrow for Focus options")
        })
        .on_hover(window.listener_for(&state, |state, over, window, cx| {
            state.hover(HoverArea::Button, *over, window, cx)
        }));

    Popup::new("workspace-focus-panel", trigger)
        .anchor(anchor)
        .offset(px(space::SM))
        .when(active, |popup| {
            popup.on_key_down(window.listener_for(&state, {
                let focus = focus.clone();
                move |state, event: &gpui_kit::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "down" && focus.is_focused(window) {
                        state.show_with_keyboard(window, cx);
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                }
            }))
        })
        .when(visible, |popup| {
            popup.content(focus_panel(palette, &focus, &state, window, cx))
        })
        .into_any_element()
}

fn focus_symbol(active: bool, hovered: bool) -> impl IntoElement {
    let target = if hovered {
        2.
    } else if active {
        1.
    } else {
        0.
    };
    div().relative().size(px(19.)).with_spring(
        "focus-symbol-transition",
        SpringAnimation::new(SpringConfig::new(440., 38., 1.)).to(target),
        |symbol, progress: f32| {
            let fill = progress.clamp(0., 1.);
            let hover = (progress - 1.).clamp(0., 1.);
            let tilt = Transformation::rotate(radians(-0.2 * hover));
            symbol
                .child(
                    div()
                        .absolute()
                        .top(px(-space::XS * fill))
                        .left_0()
                        .opacity(1. - fill)
                        .child(Icon::new(IconName::Moon).size(px(19.))),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(space::XS * (1. - fill) - 2. * hover))
                        .left_0()
                        .opacity(fill)
                        .child(
                            Icon::default()
                                .data(FILLED_MOON)
                                .size(px(19.))
                                .transform(tilt),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(-3.))
                        .right(px(-5. + 2. * (1. - hover)))
                        .opacity(hover)
                        .child(Icon::new(IconName::Sparkles).size(px(9.))),
                )
        },
    )
}

fn focus_panel(
    palette: Palette,
    trigger_focus: &FocusHandle,
    state: &Entity<PanelState>,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let duration = FocusMode::duration(cx).unwrap_or_default();
    let duration_state = state.downgrade();
    let duration_focus = trigger_focus.clone();
    let preferences = Button::new("focus-availability-preferences")
        .ghost()
        .compact()
        .icon(IconName::Settings)
        .accessibility_label("Availability preferences")
        .tooltip("Availability preferences")
        .on_click(window.listener_for(state, {
            let focus = trigger_focus.clone();
            move |panel, _, window, cx| {
                panel.dismiss(cx);
                focus.focus(window, cx);
                let focus = focus.clone();
                window.defer(cx, move |window, cx| {
                    focus.dispatch_action(&OpenAvailabilityPreferences, window, cx);
                });
            }
        }));
    let focus = trigger_focus.clone();
    let turn_off = Button::new("focus-turn-off")
        .ghost()
        .compact()
        .label("Turn off Focus mode")
        .on_click(window.listener_for(state, move |panel, _, window, cx| {
            panel.dismiss(cx);
            FocusMode::stop(cx);
            focus.focus(window, cx);
        }));
    div()
        .id("focus-mode-panel")
        .test_support()
        .role(Role::Dialog)
        .aria_label("Focus options")
        .tab_group()
        .track_focus(&state.read(cx).focus)
        .popover_style(cx)
        .bg(rgb(palette.surface))
        .border_color(rgb(palette.border_strong))
        .rounded(px(radius::LG))
        .p(px(space::MD))
        .on_hover(window.listener_for(state, |panel, hovered, window, cx| {
            panel.hover(HoverArea::Panel, *hovered, window, cx)
        }))
        .on_mouse_down_out(window.listener_for(state, |panel, _, _, cx| {
            if !panel.duration_open {
                panel.dismiss(cx);
            }
        }))
        .on_key_down(window.listener_for(state, {
            let focus = trigger_focus.clone();
            move |panel, event: &gpui_kit::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && !panel.duration_open {
                    panel.dismiss(cx);
                    focus.focus(window, cx);
                    window.prevent_default();
                    cx.stop_propagation();
                }
            }
        }))
        .w(px(dimension::FOCUS_PANEL_WIDTH + 2. * space::MD)
            .min(window.viewport_size().width - px(2. * space::XL)))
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
                                .child(duration.label().into_owned())
                                .child(Icon::new(IconName::ChevronDown).size(px(14.))),
                        )
                        .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                            let menu = FocusDuration::PRESETS.into_iter().fold(
                                menu.accessibility_label("Focus duration"),
                                |menu, choice| {
                                    menu.item(
                                        PopupMenuItem::new(choice.label().into_owned())
                                            .checked(choice == duration)
                                            .on_click(move |_, _, cx| {
                                                FocusMode::set_duration(choice, cx);
                                            }),
                                    )
                                },
                            );
                            let focus = duration_focus.clone();
                            let state = duration_state.clone();
                            menu.item(
                                PopupMenuItem::new("Custom…")
                                    .checked(matches!(duration, FocusDuration::Custom(_)))
                                    .on_click(move |_, window, cx| {
                                        let state = state.clone();
                                        let focus = focus.clone();
                                        window.defer(cx, move |window, cx| {
                                            let _ = state.update(cx, |panel, cx| panel.dismiss(cx));
                                            focus.focus(window, cx);
                                            open_custom_duration(window, cx);
                                        });
                                    }),
                            )
                        })
                        .on_open_change(window.listener_for(state, |panel, open, window, cx| {
                            panel.duration_changed(*open, window, cx);
                        })),
                ),
        )
        .child(div().flex().justify_end().child(turn_off))
        .into_any_element()
}
