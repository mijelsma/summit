mod custom_duration_dialog;
mod panel_state;

use custom_duration_dialog::open_custom_duration;
use gpui_kit::{
    Anchor, AnimationExt, AnyElement, App, Entity, FocusHandle, FontWeight, IntoElement, Role,
    SpringAnimation, SpringConfig, TestSupportExt as _, Transformation, Window,
    assets::IconName,
    base::{FocusableExt as _, Popup},
    component::{
        Icon, Placement, Selectable as _, ThemeStyled as _,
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

const MOON_OUTLINE: &[u8] = include_bytes!("workspace_focus/moon-outline.svg");
const MOON_FILL: &[u8] = include_bytes!("workspace_focus/moon-fill.svg");
const FOCUS_STARS: &[u8] = include_bytes!("workspace_focus/stars.svg");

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
                .foreground(rgb(palette.nav_active_text).into())
                .active(rgb(palette.nav_active).into())
        } else {
            nav_button.color(rgb(palette.nav_search).into())
        })
        .size(px(dimension::RAIL_DESTINATION_MARK))
        .flex_shrink_0()
        .rounded_full()
        .child(focus_symbol(active, hovered))
        .accessibility_label("Focus mode")
        .selected(active)
        .toggled(active)
        .aria_expanded(visible)
        .when(!active, |trigger| {
            trigger
                .tooltip("Turn on Focus mode\nPause notifications and soften unread indicators.")
                .tooltip_placement(placement)
        })
        .track_focus(&focus)
        .focus_ring(window.last_input_was_keyboard())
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
    let spring = SpringAnimation::new(SpringConfig::new(440., 38., 1.));
    let hover_spring = spring.clone().to(if hovered { 1. } else { 0. });
    div().with_spring(
        "focus-moon-fill",
        spring.to(if active { 1. } else { 0. }),
        move |symbol, fill: f32| {
            symbol.child(div().relative().size(px(19.)).with_spring(
                "focus-moon-hover",
                hover_spring,
                move |glyph, hover: f32| {
                    let fill = fill.clamp(0., 1.);
                    let hover = hover.clamp(0., 1.);
                    // Both moon layers share the circle's pivot. The stars stay
                    // at their own positions and appear as the moon turns.
                    let rotation = Transformation::rotate(radians(-0.42 * hover));
                    let stars = ((hover - 0.2) / 0.8).clamp(0., 1.).max(fill);
                    glyph.children(
                        [
                            (MOON_FILL, rotation.with_alpha(fill)),
                            (MOON_OUTLINE, rotation),
                            (FOCUS_STARS, Transformation::alpha(stars)),
                        ]
                        .into_iter()
                        .map(|(data, transform)| {
                            Icon::default()
                                .data(data)
                                .absolute()
                                .top_0()
                                .left_0()
                                .size(px(19.))
                                .transform(transform)
                        }),
                    )
                },
            ))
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
