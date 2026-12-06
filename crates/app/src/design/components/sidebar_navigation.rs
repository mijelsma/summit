use std::rc::Rc;

use gpui_kit::{
    App, FontWeight, IntoElement, base::Button, component::Icon, div, prelude::*, px, rgb,
};

use matrix_workspace_core::NavigationPreferences;

use super::{SidebarDestination, destination_label_icon};
use crate::design::tokens::{color::Palette, dimension, radius, space, typography};

type SelectDestination = Rc<dyn Fn(SidebarDestination, &mut App)>;

pub(crate) struct SidebarNavigation {
    pub(crate) destination: SidebarDestination,
    pub(crate) preferences: NavigationPreferences,
    pub(crate) on_select: SelectDestination,
}

impl SidebarNavigation {
    pub(crate) fn render(self, rail: bool, palette: Palette) -> impl IntoElement {
        div()
            .flex()
            .when(rail, |nav| nav.flex_col().gap(px(space::SM)))
            .when(!rail, |nav| nav.mx(px(space::SM)).gap(px(space::XS)))
            .children(
                self.preferences
                    .order()
                    .into_iter()
                    .filter(|destination| self.preferences.shows(*destination))
                    .map(|destination| self.button(destination, rail, palette)),
            )
    }

    fn button(&self, destination: SidebarDestination, rail: bool, palette: Palette) -> Button {
        let id = destination.id();
        let (label, icon) = destination_label_icon(destination);
        let on_select = self.on_select.clone();
        let active = self.destination == destination;
        let icon = Icon::new(icon).size(px(dimension::RAIL_ICON));
        let icon = if rail {
            div()
                .size(px(dimension::RAIL_DESTINATION_MARK))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::MD))
                .when(active, |tile| {
                    tile.bg(rgb(palette.nav_active))
                        .text_color(rgb(palette.nav_active_text))
                })
                .child(icon)
                .into_any_element()
        } else {
            icon.into_any_element()
        };
        Button::new(format!(
            "{}-{id}",
            if rail { "rail" } else { "sidebar-nav" }
        ))
        .accessibility_label(if active {
            format!("{label}, current view")
        } else {
            label.into()
        })
        .flex()
        .items_center()
        .rounded(px(radius::SM))
        .py(px(space::XS))
        .when(rail, |button| button.w(px(52.)).flex_col().gap(px(2.)))
        .when(!rail, |button| {
            button
                .flex_1()
                .h(px(dimension::CONVERSATION_ROW_NARROW))
                .gap(px(space::SM))
        })
        .when(active, |button| button.font_weight(FontWeight::SEMIBOLD))
        .when(active && !rail, |button| button.bg(rgb(palette.nav_active)))
        .text_color(rgb(match (active, rail) {
            (true, false) => palette.nav_active_text,
            (true, true) => palette.nav_text,
            (false, _) => palette.nav_muted,
        }))
        .when(!active, |button| {
            button.hover(|style| style.bg(rgb(palette.nav_hover)))
        })
        .focus_visible(|style| {
            style.border_2().border_color(rgb(if active && !rail {
                palette.nav_active_focus
            } else {
                palette.focus
            }))
        })
        .on_click(move |_, _, cx| on_select(destination, cx))
        .child(icon)
        .children((!self.preferences.icons_only).then(|| {
            div()
                .text_size(px(if rail {
                    typography::SECTION
                } else {
                    typography::META
                }))
                .child(label)
        }))
    }
}
