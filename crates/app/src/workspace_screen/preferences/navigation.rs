use gpui_kit::{
    App, Context, Div, Entity, FontWeight, IntoElement, Render, Role, TestSupportExt as _, Window,
    assets::IconName,
    base::{Radio, RadioGroup},
    component::{
        Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
    },
    div,
    prelude::*,
    px, rgb,
};
use matrix_workspace_core::{NavigationPreferences, SidebarDestination};

use crate::{
    design::{
        components::{
            destination_label_icon,
            preference_form::{heading, hint, section},
        },
        tokens::{color::Palette, dimension, radius, space, typography},
    },
    navigation_settings::NavigationSettings,
};

pub(super) fn navigation(settings: &Entity<NavigationSettings>, palette: Palette, cx: &App) -> Div {
    let state = settings.read(cx);
    let preferences = state.preferences;
    let editable = !state.is_busy();
    let destinations = preferences.order();
    let retry = settings.clone();
    div()
        .flex()
        .gap(px(space::XXL))
        .flex_col()
        .child(
            section("Tabs in the navigation rail")
                .child(hint(
                    "Choose which tabs to show. Drag or use the arrows to change their order.",
                    palette,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .children(destinations.into_iter().enumerate().map(
                            |(index, destination)| {
                                tab_row(
                                    settings,
                                    destination,
                                    index,
                                    preferences.shows(destination),
                                    editable,
                                    palette,
                                )
                            },
                        ))
                        .children(
                            [
                                ("nav-files", "Files", IconName::Files),
                                ("nav-tools", "Apps and tools", IconName::Settings),
                            ]
                            .map(|(id, label, icon)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .min_h(px(dimension::CONVERSATION_ROW_NARROW))
                                    .pl(px(space::XL))
                                    .child(tab_checkbox(id, label, icon, false).disabled(true))
                            }),
                        ),
                ),
        )
        .child(
            section("Navigation tab appearance")
                .child(appearance_choices(settings, preferences, editable, palette))
                .child(hint(
                    "Icons only hides tab labels and numerical badges.",
                    palette,
                )),
        )
        .children(state.save_failed.then(|| {
            div()
                .id("navigation-save-failed")
                .test_support()
                .role(Role::Status)
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(space::SM))
                .child(hint("Could not save your navigation choices.", palette))
                .child(
                    Button::new("navigation-retry")
                        .outline()
                        .compact()
                        .label("Retry")
                        .on_click(move |_, _, cx| {
                            retry.update(cx, |settings, cx| settings.change(|_| {}, cx))
                        }),
                )
        }))
}

fn appearance_choices(
    settings: &Entity<NavigationSettings>,
    preferences: NavigationPreferences,
    editable: bool,
    palette: Palette,
) -> RadioGroup {
    RadioGroup::new("navigation-appearance")
        .aria_label("Navigation tab appearance")
        .flex()
        .flex_wrap()
        .gap(px(space::SM))
        .children(
            [
                ("nav-icons-text", "Icons & text", false),
                ("nav-icons-only", "Icons only", true),
            ]
            .map(|(id, label, icons_only)| {
                let selected = preferences.icons_only == icons_only;
                let settings = settings.clone();
                Radio::new(id)
                    .accessibility_label(label)
                    .checked(selected)
                    .disabled(!editable)
                    .flex_1()
                    .flex_basis(px(dimension::PREFERENCES_NAV_CHOICE_WIDTH))
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(space::SM))
                    .p(px(space::MD))
                    .rounded(px(radius::MD))
                    .border_1()
                    .border_color(rgb(palette.border_strong))
                    .bg(rgb(palette.surface))
                    .styles(|styles| {
                        styles
                            .checked(|style| {
                                style
                                    .border_color(rgb(palette.accent))
                                    .bg(rgb(palette.accent_soft))
                            })
                            .disabled(|style| style.text_color(rgb(palette.text_muted)))
                    })
                    .when(editable && !selected, |card| {
                        card.cursor_pointer()
                            .hover(|style| style.bg(rgb(palette.surface_hover)))
                    })
                    .focus_visible(|style| style.border_color(rgb(palette.nav_active_focus)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(space::XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label)
                            .children(selected.then(|| {
                                Icon::new(IconName::Check)
                                    .size(px(dimension::PREFERENCES_NAV_ICON))
                                    .flex_shrink_0()
                                    .text_color(rgb(palette.accent))
                            })),
                    )
                    .child(navigation_preview(id, preferences, icons_only, palette))
                    .on_change(move |_, _, _, cx| {
                        settings.update(cx, |settings, cx| {
                            settings.change(|prefs| prefs.icons_only = icons_only, cx)
                        });
                    })
            }),
        )
}

fn navigation_preview(
    choice_id: &'static str,
    preferences: NavigationPreferences,
    icons_only: bool,
    palette: Palette,
) -> impl IntoElement {
    div()
        .id(format!("{choice_id}-preview"))
        .test_support()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(space::SM))
        .min_h(px(dimension::PREFERENCES_NAV_PREVIEW_HEIGHT))
        .px(px(space::XS))
        .rounded(px(radius::SM))
        .border_1()
        .border_color(rgb(palette.border))
        .bg(rgb(palette.surface_subtle))
        .text_color(rgb(palette.text_muted))
        .children(
            preferences
                .order()
                .into_iter()
                .filter(|destination| preferences.shows(*destination))
                .map(|destination| {
                    let (label, icon) = destination_label_icon(destination);
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(space::XS))
                        .child(
                            div()
                                .size(px(dimension::WORKSPACE_TOP_BAR_ACTION))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(radius::SM))
                                .when(destination == SidebarDestination::Home, |mark| {
                                    mark.bg(rgb(palette.accent_soft))
                                        .text_color(rgb(palette.accent))
                                })
                                .child(Icon::new(icon).size(px(dimension::PREFERENCES_NAV_ICON))),
                        )
                        .children(
                            (!icons_only)
                                .then(|| div().text_size(px(typography::SECTION)).child(label)),
                        )
                }),
        )
}

fn tab_row(
    settings: &Entity<NavigationSettings>,
    destination: SidebarDestination,
    index: usize,
    visible: bool,
    editable: bool,
    palette: Palette,
) -> impl IntoElement {
    let id = destination.id();
    let (label, icon) = destination_label_icon(destination);
    let toggle = settings.clone();
    let reorder = settings.clone();
    let row = div()
        .id(format!("navigation-tab-{id}"))
        .test_support()
        .min_h(px(dimension::CONVERSATION_ROW_NARROW))
        .flex()
        .items_center()
        .rounded(px(radius::SM));
    row.when(editable, |row| {
        row.hover(|style| style.bg(rgb(palette.surface_subtle)))
            .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(rgb(palette.surface_subtle)))
            .on_drop(move |drag: &DraggedTab, _, cx| {
                reorder.update(cx, |settings, cx| {
                    settings.change(|prefs| prefs.move_to(drag.0, index), cx)
                });
            })
    })
    .child(
        div()
            .id(format!("navigation-drag-{id}"))
            .test_support()
            .w(px(space::XL))
            .min_h(px(dimension::CONVERSATION_ROW_NARROW))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .text_color(rgb(palette.text_muted))
            .child(Icon::new(IconName::GripVertical).small())
            .when(editable, |handle| {
                handle
                    .cursor_grab()
                    .on_drag(DraggedTab(destination, palette), |drag, _, _, cx| {
                        cx.new(|_| *drag)
                    })
            }),
    )
    .child(
        div().flex_1().min_w_0().child(
            tab_checkbox(format!("navigation-visible-{id}"), label, icon, visible)
                .disabled(!editable || destination != SidebarDestination::DirectMessages)
                .on_change(move |visible, _, cx| {
                    toggle.update(cx, |settings, cx| {
                        settings.change(|prefs| prefs.show_direct_messages = *visible, cx)
                    });
                }),
        ),
    )
    .child(
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .rounded(px(radius::MD))
            .border_1()
            .border_color(rgb(palette.border))
            .children(
                [
                    (
                        "navigation-up",
                        "up",
                        IconName::ArrowUp,
                        index.checked_sub(1),
                    ),
                    (
                        "navigation-down",
                        "down",
                        IconName::ArrowDown,
                        (index + 1 < SidebarDestination::ALL.len()).then_some(index + 1),
                    ),
                ]
                .map(|(move_id, direction, icon, target)| {
                    let settings = settings.clone();
                    let action = format!("Move {label} {direction}");
                    Button::new(format!("{move_id}-{id}"))
                        .ghost()
                        .compact()
                        .icon(icon)
                        .accessibility_label(action.clone())
                        .tooltip(action)
                        .disabled(!editable || target.is_none())
                        .on_click(move |_, _, cx| {
                            if let Some(target) = target {
                                settings.update(cx, |settings, cx| {
                                    settings.change(|prefs| prefs.move_to(destination, target), cx)
                                });
                            }
                        })
                }),
            ),
    )
}

fn tab_checkbox(
    id: impl Into<gpui_kit::ElementId>,
    label: &'static str,
    icon: IconName,
    checked: bool,
) -> Checkbox {
    Checkbox::new(id)
        .small()
        .accessibility_label(label)
        .checked(checked)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(space::XS))
                .child(Icon::new(icon).small().flex_shrink_0())
                .child(label),
        )
}

#[derive(Clone, Copy)]
struct DraggedTab(SidebarDestination, Palette);

impl Render for DraggedTab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (label, icon) = destination_label_icon(self.0);
        div()
            .flex()
            .items_center()
            .gap(px(space::SM))
            .p(px(space::SM))
            .rounded(px(radius::MD))
            .border_1()
            .border_color(rgb(self.1.border))
            .bg(rgb(self.1.surface))
            .text_color(rgb(self.1.text))
            .child(Icon::new(icon).small())
            .child(heading(label))
    }
}
